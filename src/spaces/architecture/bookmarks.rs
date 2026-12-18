use super::*;
use gpui_kit::component::{Colorize as _, Icon, tooltip::Tooltip};

fn bookmark_icon_button(
    id: (&'static str, usize),
    icon: IconName,
    label: &'static str,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let t = flow_tokens(cx);
    let hover = t.button_hover;
    let muted = t.muted;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .flex_shrink_0()
        .rounded_md()
        .cursor_pointer()
        .hover(move |el| el.bg(hover))
        .tooltip(move |w, cx| Tooltip::new(label).build(w, cx))
        .child(Icon::new(icon).size(px(13.)).text_color(muted))
        .on_click(cx.listener(move |this, _, w, cx| on_click(this, w, cx)))
        .into_any_element()
}

impl Architecture {
    pub(super) fn views_hud(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.presenting || (self.focus && !self.views_open && !self.components_open) {
            return None;
        }
        let t = flow_tokens(cx);
        let state = self.core.state.read(cx);
        let interactive = state.interactive;
        let bookmarks = state.bookmarks.clone();
        let presentation_count = state.presentation_frames.len();
        let mode = state.semantic_zoom;
        let zoom = state.viewport.zoom;
        let isolated = state.isolated_layer.is_some();
        let open = self.views_open;
        let count = bookmarks.len();
        let mut hud = div().absolute().inset_0();

        if !self.focus {
            let page_count = self.doc_pages.len();
            let pages_open = self.pages_open;
            let pages_hover = if pages_open {
                t.button_on
            } else {
                t.button_hover
            };
            let pages_icon = if pages_open { t.fg_strong } else { t.muted };
            let pages_label = if page_count > 1 {
                format!("Pages · {page_count}")
            } else {
                "Pages".to_owned()
            };
            let pages_pill = h_flex()
                .id("draw-pages")
                .role(Role::Button)
                .aria_label("Pages · link boards together")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(t.line)
                .bg(if pages_open { t.button_on } else { t.surface })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(pages_hover))
                .tooltip(move |w, cx| Tooltip::new("Pages · link boards together").build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_pages(w, cx)))
                .child(
                    Icon::new(IconName::FileText)
                        .size(px(13.))
                        .text_color(pages_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child(pages_label),
                );
            let label = if count > 0 {
                format!("Views · {count}")
            } else {
                "Views".to_owned()
            };
            let hover = if open { t.button_on } else { t.button_hover };
            let icon_color = if open { t.fg_strong } else { t.muted };
            let views = h_flex()
                .id("draw-views")
                .role(Role::Button)
                .aria_label("Saved camera views · B · 1–9 jump")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(t.line)
                .bg(if open { t.button_on } else { t.surface })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(hover))
                .tooltip(move |w, cx| {
                    Tooltip::new("Saved camera views · B · 1–9 jump").build(w, cx)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_views(w, cx)))
                .child(
                    Icon::new(IconName::BookMarked)
                        .size(px(13.))
                        .text_color(icon_color),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child(label),
                );

            let present_open = self.present_open;
            let present_label = if presentation_count > 0 {
                format!("Present · {presentation_count}")
            } else {
                "Present".to_owned()
            };
            let present_hover = if present_open {
                t.button_on
            } else {
                t.button_hover
            };
            let present_border = if present_open { t.accent } else { t.line };
            let present_icon = if present_open {
                t.accent.mix_oklab(t.fg_strong, 0.5)
            } else {
                t.muted
            };
            let present = h_flex()
                .id("draw-present")
                .role(Role::Button)
                .aria_label("Presentation slides · ⇧S")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(present_border)
                .bg(if present_open { t.button_on } else { t.surface })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(present_hover))
                .tooltip(move |w, cx| Tooltip::new("Presentation slides · ⇧S").build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_present_popover(w, cx)))
                .child(
                    Icon::new(IconName::Play)
                        .size(px(13.))
                        .text_color(present_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child(present_label),
                );

            let pinned = mode.is_pinned();
            let detail_label = mode.pill_label(zoom);
            let resolved = mode.resolve(zoom).label();
            let detail_tip: SharedString = if pinned {
                format!("Semantic zoom: {resolved} (pinned) · Z").into()
            } else {
                format!("Semantic zoom: Auto ({resolved}) · Z").into()
            };
            let detail_aria: SharedString = if pinned {
                format!("Semantic zoom: {resolved} (pinned) · Z to cycle").into()
            } else {
                format!("Semantic zoom: Auto ({resolved}) · Z to cycle").into()
            };
            let detail_ink = if pinned {
                t.accent.mix_oklab(t.fg_strong, 0.5)
            } else {
                t.fg
            };
            let detail_icon = if pinned {
                t.accent.mix_oklab(t.fg_strong, 0.5)
            } else {
                t.muted
            };
            let detail_bg = if pinned { t.button_on } else { t.surface };
            let detail_border = if pinned { t.accent } else { t.line };
            let detail_hover = if pinned { t.button_on } else { t.button_hover };
            let tip = detail_tip.clone();
            let detail = h_flex()
                .id("draw-detail-tier")
                .role(Role::Button)
                .aria_label(detail_aria)
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(detail_border)
                .bg(detail_bg)
                .shadow_sm()
                .cursor_pointer()
                .hover(move |el| el.bg(detail_hover))
                .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.core.state.update(cx, |state, cx| {
                        state.cycle_semantic_zoom();
                        cx.notify();
                    });
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                    cx.notify();
                }))
                .child(
                    Icon::new(IconName::Layers)
                        .size(px(13.))
                        .text_color(detail_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(detail_ink)
                        .whitespace_nowrap()
                        .child(detail_label),
                );

            let layers_open = self.layers_open;
            let layers_hover = if layers_open {
                t.button_on
            } else {
                t.button_hover
            };
            let layers_icon = if isolated {
                t.accent.mix_oklab(t.fg_strong, 0.5)
            } else if layers_open {
                t.fg_strong
            } else {
                t.muted
            };
            let layers_border = if isolated { t.accent } else { t.line };
            let layers = h_flex()
                .id("draw-layers")
                .role(Role::Button)
                .aria_label("Layers · ⇧L")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(layers_border)
                .bg(if layers_open { t.button_on } else { t.surface })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(layers_hover))
                .tooltip(move |w, cx| Tooltip::new("Layers · ⇧L").build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_layers(Some(w), cx)))
                .child(
                    Icon::new(IconName::Layers)
                        .size(px(13.))
                        .text_color(layers_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child("Layers"),
                )
                .when(isolated, |el| {
                    el.child(div().size(px(5.)).rounded_full().bg(t.accent))
                });

            let layout_active = self.layout_open || self.layout_preview.is_some();
            let layout_hover = if layout_active {
                t.button_on
            } else {
                t.button_hover
            };
            let layout_ink = if layout_active {
                t.accent.mix_oklab(t.fg_strong, 0.5)
            } else {
                t.fg_strong
            };
            let layout_icon = if layout_active { layout_ink } else { t.muted };
            let layout_border = if layout_active { t.accent } else { t.line };
            let layout = h_flex()
                .id("draw-layout")
                .role(Role::Button)
                .aria_label("Preview and apply layouts · ⇧A")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(layout_border)
                .bg(if layout_active {
                    t.button_on
                } else {
                    t.surface
                })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(layout_hover))
                .tooltip(move |w, cx| Tooltip::new("Preview and apply layouts · ⇧A").build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_layout_menu(w, cx)))
                .child(
                    Icon::new(IconName::LayoutGrid)
                        .size(px(13.))
                        .text_color(layout_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(layout_ink)
                        .child("Layout"),
                );

            let components_open = self.components_open;
            let component_count = state.components.len();
            let components_label = if component_count > 0 {
                format!("Components · {component_count}")
            } else {
                "Components".to_owned()
            };
            let components_hover = if components_open {
                t.button_on
            } else {
                t.button_hover
            };
            let components_border = if components_open { t.accent } else { t.line };
            let components_icon = if components_open {
                rgb(0x7c3aed)
            } else {
                rgb(0x8b5cf6)
            };
            let components = h_flex()
                .id("draw-components")
                .role(Role::Button)
                .aria_label("Reusable components · ⇧K")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(components_border)
                .bg(if components_open {
                    t.button_on
                } else {
                    t.surface
                })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(components_hover))
                .tooltip(move |w, cx| Tooltip::new("Reusable components · ⇧K").build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_components(w, cx)))
                .child(
                    Icon::new(IconName::Diamond)
                        .size(px(13.))
                        .text_color(components_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child(components_label),
                );

            let history_open = self.history_open || self.history_scrub.is_some();
            let history_count = self.core.state.read(cx).version_snapshots.len();
            let history_label = if history_count > 0 {
                format!("History · {history_count}")
            } else {
                "History".to_owned()
            };
            let history_hover = if history_open {
                t.button_on
            } else {
                t.button_hover
            };
            let history_border = if history_open { t.accent } else { t.line };
            let history_icon = if history_open { t.accent } else { t.muted };
            let history = h_flex()
                .id("draw-history")
                .role(Role::Button)
                .aria_label("Version history and object recovery · ⇧V")
                .occlude()
                .h(px(32.))
                .px(px(10.))
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(history_border)
                .bg(if history_open { t.button_on } else { t.surface })
                .shadow_md()
                .cursor_pointer()
                .hover(move |el| el.bg(history_hover))
                .tooltip(move |w, cx| Tooltip::new("Version history · ⇧V").build(w, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_history(w, cx)))
                .child(
                    Icon::new(IconName::RotateCcw)
                        .size(px(13.))
                        .text_color(history_icon),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child(history_label),
                );

            hud = hud.child(
                h_flex()
                    .gap_2()
                    .absolute()
                    .bottom(px(16.))
                    .left(px(154.))
                    .child(pages_pill)
                    .child(views)
                    .child(present)
                    .child(layers)
                    .child(layout)
                    .child(components)
                    .child(history)
                    .child(detail),
            );
        }

        if open {
            let renaming = self.renaming_bookmark.is_some();
            let mut popover = v_flex()
                .id("views-popover")
                .absolute()
                .bottom(px(56.))
                .left(px(16.))
                .w(px(284.))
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
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.fg_strong)
                                .child("Saved views"),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(t.line)
                                        .px(px(5.))
                                        .py(px(1.))
                                        .text_size(px(10.))
                                        .text_color(t.muted)
                                        .child("B"),
                                )
                                .child(
                                    div()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(t.line)
                                        .px(px(5.))
                                        .py(px(1.))
                                        .text_size(px(10.))
                                        .text_color(t.muted)
                                        .child("Esc"),
                                ),
                        ),
                );

            if interactive {
                let at_limit = !renaming && count >= gpui_flow::MAX_BOOKMARKS;
                let submit_label = if renaming { "Rename" } else { "Save" };
                let mut submit = div()
                    .id("bookmark-submit")
                    .role(Role::Button)
                    .aria_label(submit_label)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(28.))
                    .px(px(10.))
                    .flex_shrink_0()
                    .rounded_md()
                    .border_1()
                    .border_color(if at_limit { t.line } else { t.accent })
                    .bg(if at_limit { t.pane } else { t.button_on })
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if at_limit { t.muted } else { t.fg_strong })
                    .child(submit_label);
                if !at_limit {
                    let hover = t.button_hover;
                    submit = submit
                        .cursor_pointer()
                        .hover(move |el| el.bg(hover))
                        .on_click(cx.listener(|s, _, w, cx| s.save_or_rename_bookmark(w, cx)));
                }
                let mut row = h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.bookmark_input).small()),
                    )
                    .child(submit);
                if renaming {
                    let hover = t.button_hover;
                    let muted = t.muted;
                    let line = t.line;
                    row = row.child(
                        div()
                            .id("bookmark-cancel")
                            .role(Role::Button)
                            .aria_label("Cancel rename")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .flex_shrink_0()
                            .rounded_md()
                            .border_1()
                            .border_color(line)
                            .cursor_pointer()
                            .hover(move |el| el.bg(hover))
                            .tooltip(move |w, cx| Tooltip::new("Cancel rename").build(w, cx))
                            .child(Icon::new(IconName::X).size(px(13.)).text_color(muted))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.renaming_bookmark = None;
                                s.bookmark_input
                                    .update(cx, |input, cx| input.set_value("", w, cx));
                                w.focus(&s.bookmark_input.focus_handle(cx), cx);
                                cx.notify();
                            })),
                    );
                }
                popover = popover.child(row);
            }

            let mut list = v_flex()
                .id("views-list")
                .gap(px(2.))
                .max_h(px(220.))
                .overflow_y_scroll();
            if bookmarks.is_empty() {
                list = list.child(div().px_1().py_2().text_xs().text_color(t.muted).child(
                    "No saved views yet. Pan or zoom and save a view to jump back with 1–9.",
                ));
            } else {
                let hover = t.button_hover;
                for (index, bookmark) in bookmarks.iter().enumerate() {
                    let shortcut = if index < 9 {
                        format!("{}", index + 1)
                    } else {
                        "•".to_owned()
                    };
                    let zoom = format!("{}%", (bookmark.viewport.zoom * 100.0).round() as i32);
                    let main = h_flex()
                        .id(("view-jump", index))
                        .role(Role::Button)
                        .aria_label(format!("Jump to {}", bookmark.name))
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .px_1()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(move |el| el.bg(hover))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(20.))
                                .flex_shrink_0()
                                .rounded_md()
                                .bg(t.button_on)
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.fg_strong)
                                .child(shortcut),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(t.fg_strong)
                                .child(bookmark.name.clone()),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(10.))
                                .text_color(t.muted)
                                .child(zoom),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.jump_bookmark(index, w, cx);
                        }));
                    let mut row = h_flex().items_center().gap_1().rounded_md().child(main);
                    if interactive {
                        let rename_id = bookmark.id.clone();
                        let rename_name = bookmark.name.clone();
                        let delete_id = bookmark.id.clone();
                        row = row
                            .child(bookmark_icon_button(
                                ("view-rename", index),
                                IconName::Pencil,
                                "Rename view",
                                cx,
                                move |this, w, cx| {
                                    this.renaming_bookmark = Some(rename_id.clone());
                                    this.bookmark_input.update(cx, |input, cx| {
                                        input.set_value(rename_name.clone(), w, cx);
                                    });
                                    w.focus(&this.bookmark_input.focus_handle(cx), cx);
                                    cx.notify();
                                },
                            ))
                            .child(bookmark_icon_button(
                                ("view-delete", index),
                                IconName::Trash,
                                "Delete view",
                                cx,
                                move |this, _, cx| this.delete_bookmark(delete_id.clone(), cx),
                            ));
                    }
                    list = list.child(row);
                }
            }
            popover = popover.child(list).child(
                div()
                    .text_size(px(10.))
                    .text_color(t.muted)
                    .child("1–9 jump · ⇧M reduced motion"),
            );
            hud = hud.child(popover);
        }
        if let Some(layout) = self.layout_popover(cx) {
            hud = hud.child(layout);
        }
        if let Some(pages) = self.pages_popover(cx) {
            hud = hud.child(pages);
        }
        if let Some(present) = self.present_popover(cx) {
            hud = hud.child(present);
        }
        if let Some(components) = self.components_popover(cx) {
            hud = hud.child(components);
        }
        Some(hud.into_any_element())
    }

    pub(super) fn toggle_views(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.views_open {
            self.close_views(w, cx);
            return;
        }
        if self.layout_open || self.layout_preview.is_some() {
            self.discard_layout_preview(cx);
        }
        self.views_open = true;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.present_open = false;
        self.editing_slide_id = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.slash = None;
        self.bookmark_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.bookmark_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn close_views(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.views_open = false;
        self.renaming_bookmark = None;
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn save_or_rename_bookmark(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            return;
        }
        let raw = self.bookmark_input.read(cx).value().to_string();
        let name = raw.trim().to_string();
        if let Some(id) = self.renaming_bookmark.clone() {
            if name.is_empty()
                || name.chars().count() > gpui_flow::MAX_BOOKMARK_NAME
                || name.chars().any(char::is_control)
            {
                self.toast = format!(
                    "Bookmark names must be 1–{} characters.",
                    gpui_flow::MAX_BOOKMARK_NAME
                )
                .into();
                cx.notify();
                return;
            }
            let unchanged = self
                .core
                .state
                .read(cx)
                .bookmarks
                .iter()
                .find(|b| b.id == id)
                .is_none_or(|b| b.name == name);
            if !unchanged {
                self.edit(cx, move |s| {
                    s.push_undo();
                    if let Some(bookmark) = s.bookmarks.iter_mut().find(|b| b.id == id) {
                        bookmark.name = name;
                    }
                });
            }
            self.renaming_bookmark = None;
            self.bookmark_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            w.focus(&self.bookmark_input.focus_handle(cx), cx);
            cx.notify();
            return;
        }
        let existing = self.core.state.read(cx).bookmarks.len();
        if existing >= gpui_flow::MAX_BOOKMARKS {
            self.toast = format!("Bookmark limit reached ({}).", gpui_flow::MAX_BOOKMARKS).into();
            cx.notify();
            return;
        }
        let name = if name.is_empty() {
            format!("View {}", existing + 1)
        } else {
            name
        };
        if name.chars().count() > gpui_flow::MAX_BOOKMARK_NAME || name.chars().any(char::is_control)
        {
            self.toast = format!(
                "Bookmark names can be up to {} characters.",
                gpui_flow::MAX_BOOKMARK_NAME
            )
            .into();
            cx.notify();
            return;
        }
        self.edit(cx, move |s| {
            let mut id = s.unique_id("view").to_string();
            while s.bookmarks.iter().any(|b| b.id == id) {
                id = s.unique_id("view").to_string();
            }
            let viewport = s.viewport;
            s.push_undo();
            s.bookmarks
                .push(gpui_flow::ViewportBookmark { id, name, viewport });
        });
        self.bookmark_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.bookmark_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn delete_bookmark(&mut self, id: String, cx: &mut Context<Self>) {
        if self.renaming_bookmark.as_deref() == Some(id.as_str()) {
            self.renaming_bookmark = None;
        }
        self.edit(cx, |s| {
            s.push_undo();
            s.bookmarks.retain(|b| b.id != id);
        });
        cx.notify();
    }

    pub(super) fn jump_bookmark(
        &mut self,
        index: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let reduced = cx.reduce_motion();
        let jumped = self.core.state.update(cx, |s, cx| {
            let jumped = s.jump_to_bookmark(index, reduced);
            if jumped {
                cx.notify();
            }
            jumped
        });
        if jumped {
            self.views_open = false;
            self.renaming_bookmark = None;
            w.focus(&self.core.flow.focus_handle(cx), cx);
            cx.notify();
        }
        jumped
    }
}
