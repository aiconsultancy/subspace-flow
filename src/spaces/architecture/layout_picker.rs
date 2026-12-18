use super::*;
use gpui_kit::component::Colorize as _;

pub(super) struct LayoutPreviewSession {
    pub preset: gpui_flow::LayoutPreset,
    pub baseline_nodes: Vec<gpui_flow::FlowNode>,
    pub baseline_viewport: gpui_flow::Viewport,
    pub moved_count: usize,
    pub pinned_count: usize,
    pub constraints_applied: usize,
}

fn apply_preview_plan(
    state: &mut FlowState,
    preset: gpui_flow::LayoutPreset,
) -> (usize, usize, usize) {
    let plan = state.compute_layout(preset);
    let mut moved_collapsed = Vec::new();
    for node in &state.nodes {
        if node.locked || !node.collapsed {
            continue;
        }
        let Some(&target) = plan.positions.get(&node.id) else {
            continue;
        };
        if node.position != target {
            moved_collapsed.push((node.id.clone(), node.position, target));
        }
    }
    for node in &mut state.nodes {
        let Some(&target) = plan.positions.get(&node.id) else {
            continue;
        };
        if !node.locked {
            node.position = target;
        }
    }
    for node in &mut state.nodes {
        let Some(&(width, height)) = plan.sizes.get(&node.id) else {
            continue;
        };
        if node.locked || node.collapsed {
            continue;
        }
        node.width = Some(width);
        node.height = Some(height);
    }
    for (boundary_id, old, new) in moved_collapsed {
        let (dx, dy) = (new.x - old.x, new.y - old.y);
        if dx == 0. && dy == 0. {
            continue;
        }
        let descendants: Vec<usize> = state
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                node.id != boundary_id
                    && node.hidden
                    && state.is_ancestor(boundary_id.as_str(), node.id.as_str())
            })
            .map(|(index, _)| index)
            .collect();
        for index in descendants {
            state.nodes[index].position.x += dx;
            state.nodes[index].position.y += dy;
        }
    }
    state.sync_boundary_collapse();
    (
        plan.moved_count,
        plan.pinned_count,
        plan.constraints_applied,
    )
}

fn fit_layout_camera(state: &mut FlowState, focus: bool, reduce_motion: bool) {
    let start = state.viewport;
    fit_with_focus(state, focus);
    let target = state.viewport;
    state.viewport = start;
    state.animate_viewport_to(
        target,
        if reduce_motion {
            0
        } else {
            gpui_flow::CAMERA_TRANSITION_MS
        },
    );
}

impl Architecture {
    pub(super) fn toggle_layout_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.layout_open {
            self.cancel_layout_preview(window, cx);
            return;
        }
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.present_open = false;
        self.editing_slide_id = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.layers_open = false;
        self.layers_needs_focus = false;
        self.slash = None;
        self.branch = None;
        self.layout_open = true;
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn preview_layout(
        &mut self,
        preset: gpui_flow::LayoutPreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            cx.notify();
            return;
        }
        let (baseline_nodes, baseline_viewport) = match self.layout_preview.take() {
            Some(session) => (session.baseline_nodes, session.baseline_viewport),
            None => {
                let state = self.core.state.read(cx);
                (state.nodes.clone(), state.viewport)
            }
        };
        let reduce_motion = cx.reduce_motion();
        let focus = self.focus;
        let restored = baseline_nodes.clone();
        let (moved_count, pinned_count, constraints_applied) =
            self.core.state.update(cx, move |state, cx| {
                state.nodes = restored;
                state.rebuild_lookup();
                state.sync_boundary_collapse();
                let counts = apply_preview_plan(state, preset);
                fit_layout_camera(state, focus, reduce_motion);
                cx.notify();
                counts
            });
        self.layout_preview = Some(LayoutPreviewSession {
            preset,
            baseline_nodes,
            baseline_viewport,
            moved_count,
            pinned_count,
            constraints_applied,
        });
        self.refresh_dirty(cx);
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn discard_layout_preview(&mut self, cx: &mut Context<Self>) {
        self.layout_open = false;
        if let Some(session) = self.layout_preview.take() {
            let reduce_motion = cx.reduce_motion();
            self.core.state.update(cx, |state, cx| {
                state.nodes = session.baseline_nodes;
                state.rebuild_lookup();
                state.sync_boundary_collapse();
                state.animate_viewport_to(
                    session.baseline_viewport,
                    if reduce_motion {
                        0
                    } else {
                        gpui_flow::CAMERA_TRANSITION_MS
                    },
                );
                cx.notify();
            });
            self.refresh_dirty(cx);
        }
        cx.notify();
    }

    pub(super) fn cancel_layout_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.discard_layout_preview(cx);
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn apply_layout_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.layout_preview.take() else {
            return;
        };
        self.layout_open = false;
        let interactive = self.core.state.read(cx).interactive;
        let reduce_motion = cx.reduce_motion();
        let focus = self.focus;
        self.core.state.update(cx, move |state, cx| {
            state.nodes = session.baseline_nodes;
            state.rebuild_lookup();
            state.sync_boundary_collapse();
            if interactive {
                state.apply_layout_preset(session.preset);
            }
            fit_layout_camera(state, focus, reduce_motion);
            cx.notify();
        });
        self.refresh_dirty(cx);
        if self.find_open {
            self.update_find_results(false, cx);
        }
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn toggle_selected_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            return;
        }
        if let Some(preset) = self.layout_preview.as_ref().map(|session| session.preset) {
            let baseline = self.layout_preview.as_ref().unwrap().baseline_nodes.clone();
            let changed = self.core.state.update(cx, move |state, cx| {
                state.nodes = baseline;
                state.rebuild_lookup();
                state.sync_boundary_collapse();
                let changed = state.toggle_selected_pinned();
                cx.notify();
                changed
            });
            if changed {
                let baseline = self.core.state.read(cx).nodes.clone();
                if let Some(session) = &mut self.layout_preview {
                    session.baseline_nodes = baseline;
                }
                self.preview_layout(preset, window, cx);
            }
            return;
        }
        let changed = self.core.state.update(cx, |state, cx| {
            let changed = state.toggle_selected_pinned();
            cx.notify();
            changed
        });
        if changed {
            self.refresh_dirty(cx);
            if self.find_open {
                self.update_find_results(false, cx);
            }
            cx.notify();
        }
    }

    pub(super) fn add_layout_rule(
        &mut self,
        subject: SharedString,
        anchor: SharedString,
        kind: gpui_flow::ConstraintKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.core.state.read(cx).interactive {
            return;
        }
        if let Some(preset) = self.layout_preview.as_ref().map(|session| session.preset) {
            let baseline = self.layout_preview.as_ref().unwrap().baseline_nodes.clone();
            let added = self.core.state.update(cx, move |state, cx| {
                state.nodes = baseline;
                state.rebuild_lookup();
                state.sync_boundary_collapse();
                let added = state.add_layout_constraint(subject, anchor, kind).is_some();
                cx.notify();
                added
            });
            if added {
                let baseline = self.core.state.read(cx).nodes.clone();
                if let Some(session) = &mut self.layout_preview {
                    session.baseline_nodes = baseline;
                }
                self.preview_layout(preset, window, cx);
            }
            return;
        }
        let added = self.core.state.update(cx, move |state, cx| {
            let added = state.add_layout_constraint(subject, anchor, kind).is_some();
            cx.notify();
            added
        });
        if added {
            self.refresh_dirty(cx);
            if self.find_open {
                self.update_find_results(false, cx);
            }
            cx.notify();
        }
    }

    pub(super) fn remove_layout_rule(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.core.state.read(cx).interactive {
            return;
        }
        if let Some(preset) = self.layout_preview.as_ref().map(|session| session.preset) {
            let baseline = self.layout_preview.as_ref().unwrap().baseline_nodes.clone();
            let id = id.to_owned();
            let removed = self.core.state.update(cx, move |state, cx| {
                state.nodes = baseline;
                state.rebuild_lookup();
                state.sync_boundary_collapse();
                let removed = state.remove_layout_constraint(&id);
                cx.notify();
                removed
            });
            if removed {
                let baseline = self.core.state.read(cx).nodes.clone();
                if let Some(session) = &mut self.layout_preview {
                    session.baseline_nodes = baseline;
                }
                self.preview_layout(preset, window, cx);
            }
            return;
        }
        let removed = self.core.state.update(cx, |state, cx| {
            let removed = state.remove_layout_constraint(id);
            cx.notify();
            removed
        });
        if removed {
            self.refresh_dirty(cx);
            if self.find_open {
                self.update_find_results(false, cx);
            }
            cx.notify();
        }
    }

    pub(super) fn layout_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.layout_open || self.focus {
            return None;
        }
        let t = flow_tokens(cx);
        let active = self.layout_preview.as_ref().map(|session| session.preset);
        let note: String = match &self.layout_preview {
            None => "Choose a layout to preview live".into(),
            Some(session)
                if session.moved_count == 0
                    && session.pinned_count == 0
                    && session.constraints_applied == 0 =>
            {
                "Already aligned".into()
            }
            Some(session) => format!(
                "{} moved · {} pinned · {} {}",
                session.moved_count,
                session.pinned_count,
                session.constraints_applied,
                if session.constraints_applied == 1 {
                    "rule"
                } else {
                    "rules"
                }
            ),
        };
        let badge = active.map(|preset| format!("Previewing {}", preset.label()));
        let (pin_label, rule_pair, rule_rows) = {
            let state = self.core.state.read(cx);
            let unlockable: Vec<&FlowNode> = state
                .nodes
                .iter()
                .filter(|n| {
                    n.selected
                        && !n.locked
                        && !n.hidden
                        && !n.user_hidden
                        && n.stroke_points.is_empty()
                })
                .collect();
            let pin_label = (!unlockable.is_empty()).then(|| {
                if unlockable.iter().any(|n| !n.pinned) {
                    "Pin"
                } else {
                    "Unpin"
                }
            });
            let visible: Vec<&FlowNode> = state
                .nodes
                .iter()
                .filter(|n| n.selected && !n.hidden && !n.user_hidden && n.stroke_points.is_empty())
                .collect();
            let rule_pair = (visible.len() == 2).then(|| {
                let (first, second) = (visible[0], visible[1]);
                (
                    first.id.clone(),
                    second.id.clone(),
                    first.position.x,
                    first.position.y,
                    second.position.x,
                    second.position.y,
                )
            });
            let title = |id: &str| {
                state
                    .nodes
                    .iter()
                    .find(|n| n.id.as_str() == id)
                    .map(|n| {
                        let name = n.label.lines().next().unwrap_or("").trim();
                        if name.is_empty() {
                            n.id.to_string()
                        } else {
                            name.to_owned()
                        }
                    })
                    .unwrap_or_else(|| id.to_owned())
            };
            let rows = state
                .layout_constraints
                .iter()
                .map(|constraint| {
                    let subject = title(constraint.subject.as_str());
                    let anchor = title(constraint.anchor.as_str());
                    (
                        constraint.id.clone(),
                        format!("{subject} · {} · {anchor}", constraint.kind.short_label()),
                    )
                })
                .collect::<Vec<_>>();
            (pin_label, rule_pair, rows)
        };

        let header = h_flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.fg_strong)
                    .child("Layouts"),
            )
            .when_some(badge, |row, badge| {
                row.child(
                    div()
                        .rounded_full()
                        .px(px(7.))
                        .py(px(1.))
                        .bg(t.pane)
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.muted)
                        .whitespace_nowrap()
                        .child(badge),
                )
            });

        let rows = gpui_flow::LayoutPreset::ALL
            .into_iter()
            .map(|preset| {
                let selected = active == Some(preset);
                let hover = t.button_hover;
                let ink = if selected {
                    t.accent.mix_oklab(t.fg_strong, 0.5)
                } else {
                    t.fg_strong
                };
                v_flex()
                    .id(format!("layout-preset-{}", preset.id()))
                    .role(Role::Button)
                    .aria_label(format!(
                        "Preview {} layout: {}",
                        preset.label(),
                        preset.summary()
                    ))
                    .w_full()
                    .items_start()
                    .gap(px(1.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded_lg()
                    .border_1()
                    .border_color(if selected { t.accent } else { t.line })
                    .bg(if selected { t.button_on } else { t.surface })
                    .cursor_pointer()
                    .hover(move |el| el.bg(hover))
                    .on_click(cx.listener(move |s, _, w, cx| s.preview_layout(preset, w, cx)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink)
                            .child(preset.label()),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child(preset.summary()),
                    )
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        let cancel_hover = t.button_hover;
        let cancel = div()
            .id("layout-cancel")
            .role(Role::Button)
            .aria_label("Cancel layout preview")
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(10.))
            .flex_shrink_0()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .bg(t.surface)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.fg)
            .cursor_pointer()
            .hover(move |el| el.bg(cancel_hover))
            .child("Cancel")
            .on_click(cx.listener(|s, _, w, cx| s.cancel_layout_preview(w, cx)));

        let can_apply = self.layout_preview.is_some();
        let apply_hover = t.button_hover;
        let mut apply = div()
            .id("layout-apply")
            .role(Role::Button)
            .aria_label("Apply layout")
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(11.))
            .flex_shrink_0()
            .rounded_md()
            .border_1()
            .border_color(if can_apply { t.accent } else { t.line })
            .bg(if can_apply { t.button_on } else { t.pane })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(if can_apply { t.fg_strong } else { t.muted })
            .child("Apply");
        if can_apply {
            apply = apply
                .cursor_pointer()
                .hover(move |el| el.bg(apply_hover))
                .on_click(cx.listener(|s, _, w, cx| s.apply_layout_preview(w, cx)));
        } else {
            apply = apply.opacity(0.45);
        }

        let pin_hover = t.button_hover;
        let pin_control = pin_label.map(|label| {
            div()
                .id("layout-pin-selected")
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .justify_center()
                .h(px(22.))
                .px(px(7.))
                .flex_shrink_0()
                .rounded_md()
                .border_1()
                .border_color(t.line)
                .bg(t.surface)
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.fg_strong)
                .cursor_pointer()
                .hover(move |el| el.bg(pin_hover))
                .child(label)
                .on_click(cx.listener(|s, _, w, cx| s.toggle_selected_pin(w, cx)))
        });

        let rule_chips = rule_pair.map(|(id0, id1, x0, y0, x1, y1)| {
            let (left_subject, left_anchor) = if x0 <= x1 {
                (id0.clone(), id1.clone())
            } else {
                (id1.clone(), id0.clone())
            };
            let (above_subject, above_anchor) = if y0 <= y1 {
                (id0.clone(), id1.clone())
            } else {
                (id1.clone(), id0.clone())
            };
            [
                ("Left of", gpui_flow::ConstraintKind::LeftOf),
                ("Above", gpui_flow::ConstraintKind::Above),
                ("Same row", gpui_flow::ConstraintKind::SameRow),
                ("Same col", gpui_flow::ConstraintKind::SameColumn),
                ("Keep offset", gpui_flow::ConstraintKind::RelativeOffset),
            ]
            .into_iter()
            .map(|(label, kind)| {
                let (subject, anchor) = match kind {
                    gpui_flow::ConstraintKind::LeftOf => {
                        (left_subject.clone(), left_anchor.clone())
                    }
                    gpui_flow::ConstraintKind::Above => {
                        (above_subject.clone(), above_anchor.clone())
                    }
                    _ => (id0.clone(), id1.clone()),
                };
                let chip_hover = t.button_hover;
                div()
                    .id(format!("layout-rule-{}", kind.id()))
                    .role(Role::Button)
                    .aria_label(label)
                    .px(px(6.))
                    .py(px(2.))
                    .rounded_md()
                    .border_1()
                    .border_color(t.line)
                    .bg(t.pane)
                    .text_size(px(10.))
                    .text_color(t.fg)
                    .cursor_pointer()
                    .hover(move |el| el.bg(chip_hover))
                    .child(label)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.add_layout_rule(subject.clone(), anchor.clone(), kind, w, cx)
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>()
        });

        let remove_hover = t.button_hover;
        let mut rules_list = v_flex()
            .id("layout-rules-list")
            .gap(px(2.))
            .max_h(px(96.))
            .overflow_y_scroll();
        if rule_rows.is_empty() {
            rules_list = rules_list.child(
                div()
                    .text_size(px(10.))
                    .text_color(t.muted)
                    .child("Select two shapes to add a rule."),
            );
        } else {
            for (id, text) in rule_rows {
                let remove_id = id.to_string();
                rules_list = rules_list.child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .bg(t.pane)
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_size(px(10.))
                                .text_color(t.fg)
                                .child(text),
                        )
                        .child(
                            div()
                                .id(format!("layout-remove-{}", id))
                                .role(Role::Button)
                                .aria_label("Remove layout rule")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(16.))
                                .flex_shrink_0()
                                .rounded_md()
                                .cursor_pointer()
                                .text_size(px(11.))
                                .text_color(t.muted)
                                .hover(move |el| el.bg(remove_hover))
                                .child("×")
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.remove_layout_rule(&remove_id, w, cx)
                                })),
                        ),
                );
            }
        }

        let mut pins_section = v_flex()
            .gap(px(5.))
            .pt(px(6.))
            .border_t_1()
            .border_color(t.line)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.muted)
                            .child("Pins & rules"),
                    )
                    .when_some(pin_control, |row, control| row.child(control)),
            );
        if let Some(chips) = rule_chips {
            pins_section = pins_section.child(h_flex().flex_wrap().gap(px(4.)).children(chips));
        }
        pins_section = pins_section.child(rules_list);

        Some(
            v_flex()
                .id("layout-popover")
                .absolute()
                .bottom(px(56.))
                .left(px(16.))
                .w(px(284.))
                .occlude()
                .p_2()
                .gap(px(6.))
                .rounded_xl()
                .border_1()
                .border_color(t.line)
                .bg(t.surface)
                .shadow_lg()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .child(header)
                .child(
                    v_flex()
                        .id("layout-list")
                        .gap(px(3.))
                        .max_h(px(440.))
                        .overflow_y_scroll()
                        .children(rows),
                )
                .child(pins_section)
                .child(div().text_size(px(11.)).text_color(t.muted).child(note))
                .child(h_flex().justify_end().gap_2().child(cancel).child(apply))
                .into_any_element(),
        )
    }
}
