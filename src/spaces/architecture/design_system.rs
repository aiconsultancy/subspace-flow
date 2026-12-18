use super::*;
use gpui_flow::{DesignSystemPreset, RoleToken, SemanticRole, TextFont};
use gpui_kit::component::{Icon, tooltip::Tooltip};

const FILL_SWATCHES: [u32; 8] = [
    0x1e3a5f, 0x115e59, 0x6d28d9, 0xd97706, 0xbe123c, 0xdceaff, 0xcaf1df, 0xf8fafc,
];
const STROKE_SWATCHES: [u32; 6] = [0x0f172a, 0x1e3a5f, 0x115e59, 0x7c3aed, 0x9f1239, 0x60a5fa];
const FONT_CHOICES: [(TextFont, &str, &str); 4] = [
    (TextFont::Auto, "Auto", "auto"),
    (TextFont::Sans, "Sans", "sans"),
    (TextFont::Hand, "Hand", "hand"),
    (TextFont::Mono, "Mono", "mono"),
];
const RADIUS_CHOICES: [u8; 4] = [0, 4, 8, 12];

fn refit_notes_after_font_change(state: &mut FlowState, previous: &gpui_flow::DesignSystem) {
    let fonts_changed = SemanticRole::ALL
        .iter()
        .any(|role| previous.token(*role).font != state.design_system.token(*role).font);
    if !fonts_changed {
        return;
    }
    let doc_style = state.active_visual_style();
    for node in state.nodes.iter_mut().filter(|node| kind(node) == "text") {
        notes::fit_for(node, doc_style);
    }
}

fn truncate_status(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= 96 {
        trimmed.to_owned()
    } else {
        let mut out: String = trimmed.chars().take(95).collect();
        out.push('…');
        out
    }
}

impl Architecture {
    pub(super) fn toggle_design_system(&mut self, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.design_system_open {
            self.design_system_open = false;
            self.ds_status = None;
            cx.notify();
            return;
        }
        if self.layout_open || self.layout_preview.is_some() {
            self.discard_layout_preview(cx);
        }
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.present_open = false;
        self.editing_slide_id = None;
        self.layers_open = false;
        self.layers_needs_focus = false;
        self.components_open = false;
        self.component_renaming = None;
        self.slash = None;
        self.branch = None;
        self.design_system_open = true;
        self.ds_status = None;
        cx.notify();
    }

    pub(super) fn set_design_system_preset(
        &mut self,
        preset: DesignSystemPreset,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;
        self.edit(cx, |state| {
            let previous = state.design_system.clone();
            if state.set_design_system_preset(preset) {
                changed = true;
                refit_notes_after_font_change(state, &previous);
            }
        });
        if changed {
            self.ds_status = None;
        }
    }

    pub(super) fn set_design_system_role_token(
        &mut self,
        role: SemanticRole,
        token: RoleToken,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;
        self.edit(cx, |state| {
            let previous = state.design_system.clone();
            if state.set_design_system_role_token(role, token) {
                changed = true;
                refit_notes_after_font_change(state, &previous);
            }
        });
        if changed {
            self.ds_status = None;
        }
    }

    pub(super) fn reset_design_system_overrides(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        self.edit(cx, |state| {
            changed = state.reset_design_system_overrides();
        });
        if changed {
            self.ds_status = Some("Reset role overrides".into());
        }
    }

    pub(super) fn copy_design_system_json(&mut self, cx: &mut Context<Self>) {
        let json = self.core.state.read(cx).design_system.to_json();
        match json {
            Ok(json) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(json));
                self.ds_status = Some("Copied tokens JSON".into());
            }
            Err(error) => {
                self.ds_status = Some(format!("Copy failed: {}", truncate_status(&error)));
            }
        }
        cx.notify();
    }

    pub(super) fn paste_design_system_json(&mut self, cx: &mut Context<Self>) {
        let raw = cx.read_from_clipboard().and_then(|item| item.text());
        let Some(raw) = raw else {
            self.ds_status = Some("Clipboard is empty".into());
            cx.notify();
            return;
        };
        let next = match gpui_flow::DesignSystem::from_json(&raw) {
            Ok(next) => next,
            Err(error) => {
                self.ds_status = Some(format!("Import failed: {}", truncate_status(&error)));
                cx.notify();
                return;
            }
        };
        if !self.core.state.read(cx).interactive {
            self.ds_status = Some("Unlock the drawing to import tokens".into());
            cx.notify();
            return;
        }
        let unchanged = self.core.state.read(cx).design_system == next;
        let mut changed = false;
        self.edit(cx, |state| {
            let previous = state.design_system.clone();
            if state.set_design_system(next.clone()) {
                changed = true;
                refit_notes_after_font_change(state, &previous);
            }
        });
        self.ds_status = Some(if changed {
            "Imported design system".into()
        } else if unchanged {
            "Design system already active".into()
        } else {
            "Could not import design system".into()
        });
        cx.notify();
    }

    pub(super) fn set_selected_semantic_role(
        &mut self,
        role: Option<SemanticRole>,
        cx: &mut Context<Self>,
    ) {
        let ids: Vec<gpui_flow::NodeId> = self
            .core
            .state
            .read(cx)
            .nodes
            .iter()
            .filter(|node| node.selected && !node.locked && node.stroke_points.is_empty())
            .map(|node| node.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.edit(cx, |state| {
            state.set_nodes_semantic_role(&ids, role);
        });
    }

    pub(super) fn design_system_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.design_system_open {
            return div().into_any_element();
        }
        let t = flow_tokens(cx);
        let state = self.core.state.read(cx);
        let design_system = state.design_system.clone();
        let interactive = state.interactive;
        let selected_role = self.ds_selected_role;
        let active_token = design_system.token(selected_role);
        let overrides = design_system.overrides.len();
        let active_label = if overrides == 0 {
            design_system.display_name().to_owned()
        } else {
            format!("{} · {overrides} custom", design_system.preset.label())
        };

        let close_button = div()
            .id("ds-close")
            .role(Role::Button)
            .aria_label("Close design system")
            .flex()
            .items_center()
            .justify_center()
            .size(px(22.))
            .flex_shrink_0()
            .rounded_md()
            .cursor_pointer()
            .hover({
                let hover = t.button_hover;
                move |el| el.bg(hover)
            })
            .child(Icon::new(IconName::X).size(px(12.)).text_color(t.muted))
            .on_click(cx.listener(|s, _, _, cx| {
                s.design_system_open = false;
                s.ds_status = None;
                cx.notify();
            }));

        let mut popover = v_flex()
            .id("design-system-popover")
            .absolute()
            .top(px(64.))
            .right(px(16.))
            .w(px(316.))
            .max_h(px(600.))
            .overflow_y_scroll()
            .occlude()
            .p_2()
            .gap_2()
            .rounded_xl()
            .border_1()
            .border_color(t.line)
            .bg(t.surface)
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.fg_strong)
                                    .child("Design System"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(t.line)
                                    .px(px(5.))
                                    .py(px(1.))
                                    .text_size(px(10.))
                                    .text_color(t.muted)
                                    .child(active_label),
                            ),
                    )
                    .child(close_button),
            );

        let mut presets = v_flex().gap(px(3.));
        for preset in DesignSystemPreset::ALL {
            let active = design_system.preset == preset;
            let hover = t.button_hover;
            let mut dots = h_flex().items_center().gap(px(3.)).flex_shrink_0();
            for role in [
                SemanticRole::Service,
                SemanticRole::Store,
                SemanticRole::External,
                SemanticRole::Decision,
                SemanticRole::Risk,
            ] {
                let token = preset.token(role);
                dots = dots.child(
                    div()
                        .size(px(8.))
                        .rounded_full()
                        .bg(rgb(token.fill))
                        .border_1()
                        .border_color(rgb(token.stroke)),
                );
            }
            let row = h_flex()
                .id(format!("ds-preset-{}", preset.id()))
                .role(Role::Button)
                .aria_label(preset.label())
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .items_center()
                .gap_2()
                .w_full()
                .px_2()
                .py(px(4.))
                .rounded_md()
                .border_1()
                .border_color(if active { t.accent } else { t.line })
                .bg(if active { t.button_on } else { t.surface })
                .hover(move |el| el.bg(hover))
                .child(dots)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_xs()
                        .text_color(if active { t.fg_strong } else { t.fg })
                        .child(preset.label()),
                )
                .tooltip(move |w, cx| Tooltip::new(preset.summary()).build(w, cx))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.set_design_system_preset(preset, cx);
                }));
            presets = presets.child(row);
        }
        popover = popover.child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.muted)
                        .child("PRESETS"),
                )
                .child(presets),
        );

        let mut role_tabs = h_flex().gap_1().flex_wrap();
        for role in SemanticRole::ALL {
            let token = design_system.token(role);
            let active = selected_role == role;
            let hover = t.button_hover;
            role_tabs = role_tabs.child(
                h_flex()
                    .id(format!("ds-role-{}", role.id()))
                    .role(Role::Button)
                    .aria_label(format!("Edit {} role token", role.label()))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .items_center()
                    .gap(px(4.))
                    .px(px(6.))
                    .py(px(3.))
                    .rounded_md()
                    .border_1()
                    .border_color(if active { t.accent } else { t.line })
                    .bg(if active { t.button_on } else { t.surface })
                    .hover(move |el| el.bg(hover))
                    .child(
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(token.fill))
                            .border_1()
                            .border_color(rgb(token.stroke)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(if active { t.fg_strong } else { t.fg })
                            .child(role.label()),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.ds_selected_role = role;
                        cx.notify();
                    })),
            );
        }

        let mut token_panel = v_flex()
            .gap_1()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .bg(t.pane)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.fg_strong)
                            .child(selected_role.label()),
                    )
                    .child(
                        div()
                            .size(px(10.))
                            .rounded_full()
                            .bg(rgb(active_token.fill))
                            .border_1()
                            .border_color(rgb(active_token.stroke)),
                    ),
            );

        let mut fill_row = h_flex().items_center().gap(px(5.)).flex_wrap();
        for (index, &fill) in FILL_SWATCHES.iter().enumerate() {
            let active = active_token.fill == fill;
            let role = selected_role;
            fill_row = fill_row.child(
                div()
                    .id(format!("ds-fill-{index}"))
                    .role(Role::Button)
                    .aria_label(format!("Fill #{fill:06x}"))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded_full()
                    .bg(rgb(fill))
                    .border_1()
                    .border_color(if active { t.fg_strong } else { t.line })
                    .text_size(px(10.))
                    .text_color(rgb(gpui_flow::readable_ink(fill)))
                    .when(active, |el| el.child("✓"))
                    .hover(|el| el.border_color(t.fg_strong))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let mut next = s.core.state.read(cx).design_system.token(role);
                        next.fill = fill;
                        s.set_design_system_role_token(role, next, cx);
                    })),
            );
        }
        token_panel = token_panel.child(
            v_flex()
                .gap_1()
                .child(div().text_size(px(10.)).text_color(t.muted).child("Fill"))
                .child(fill_row),
        );

        let mut stroke_row = h_flex().items_center().gap(px(5.)).flex_wrap();
        for (index, &stroke) in STROKE_SWATCHES.iter().enumerate() {
            let active = active_token.stroke == stroke;
            let role = selected_role;
            stroke_row = stroke_row.child(
                div()
                    .id(format!("ds-stroke-{index}"))
                    .role(Role::Button)
                    .aria_label(format!("Stroke #{stroke:06x}"))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded_full()
                    .bg(rgb(stroke))
                    .border_1()
                    .border_color(if active { t.fg_strong } else { t.line })
                    .text_size(px(10.))
                    .text_color(rgb(gpui_flow::readable_ink(stroke)))
                    .when(active, |el| el.child("✓"))
                    .hover(|el| el.border_color(t.fg_strong))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let mut next = s.core.state.read(cx).design_system.token(role);
                        next.stroke = stroke;
                        s.set_design_system_role_token(role, next, cx);
                    })),
            );
        }
        token_panel = token_panel.child(
            v_flex()
                .gap_1()
                .child(div().text_size(px(10.)).text_color(t.muted).child("Stroke"))
                .child(stroke_row),
        );

        let mut font_row = h_flex().items_center().gap_1().flex_wrap();
        for (font, label, id) in FONT_CHOICES {
            let role = selected_role;
            font_row = font_row.child(Self::chip(
                format!("ds-font-{id}"),
                label,
                46.,
                active_token.font == font,
                cx,
                move |s, _, cx| {
                    let mut next = s.core.state.read(cx).design_system.token(role);
                    next.font = font;
                    s.set_design_system_role_token(role, next, cx);
                },
            ));
        }
        let mut radius_row = h_flex().items_center().gap_1().flex_wrap();
        for value in RADIUS_CHOICES {
            let role = selected_role;
            radius_row = radius_row.child(Self::chip(
                format!("ds-radius-{value}"),
                value.to_string(),
                30.,
                active_token.radius == Some(value),
                cx,
                move |s, _, cx| {
                    let mut next = s.core.state.read(cx).design_system.token(role);
                    next.radius = Some(value);
                    s.set_design_system_role_token(role, next, cx);
                },
            ));
        }
        token_panel = token_panel
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(36.))
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child("Font"),
                    )
                    .child(font_row),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(36.))
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child("Radius"),
                    )
                    .child(radius_row),
            );

        popover = popover.child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.muted)
                        .child("ROLE TOKENS"),
                )
                .child(role_tabs)
                .child(token_panel),
        );

        let mut footer = h_flex().items_center().gap_1().flex_wrap();
        footer = footer
            .child(Self::button(
                "ds-copy-json",
                "Copy JSON",
                false,
                cx,
                |s, _, cx| s.copy_design_system_json(cx),
            ))
            .child(Self::button(
                "ds-paste-json",
                "Paste JSON",
                false,
                cx,
                |s, _, cx| s.paste_design_system_json(cx),
            ));
        if !design_system.overrides.is_empty() {
            footer = footer.child(Self::button("ds-reset", "Reset", false, cx, |s, _, cx| {
                s.reset_design_system_overrides(cx)
            }));
        }
        popover = popover.child(footer);
        if !interactive {
            popover = popover.child(
                div()
                    .text_size(px(10.))
                    .text_color(t.muted)
                    .child("Unlock the drawing to edit tokens."),
            );
        }
        if let Some(status) = &self.ds_status {
            popover = popover.child(
                div()
                    .text_size(px(10.))
                    .text_color(t.muted)
                    .child(status.clone()),
            );
        }
        popover.into_any_element()
    }
}
