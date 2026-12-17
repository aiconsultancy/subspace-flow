use super::*;
use gpui_kit::component::Colorize as _;

pub(super) struct LayoutPreviewSession {
    pub preset: gpui_flow::LayoutPreset,
    pub baseline_nodes: Vec<gpui_flow::FlowNode>,
    pub baseline_viewport: gpui_flow::Viewport,
    pub moved_count: usize,
    pub pinned_count: usize,
}

fn apply_preview_plan(state: &mut FlowState, preset: gpui_flow::LayoutPreset) -> (usize, usize) {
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
    (plan.moved_count, plan.pinned_count)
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
        if self.layout_open {
            self.cancel_layout_preview(window, cx);
            return;
        }
        self.views_open = false;
        self.renaming_bookmark = None;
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
        let (moved_count, pinned_count) = self.core.state.update(cx, move |state, cx| {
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
        });
        if let Some(session) = &self.layout_preview {
            let state = self.core.state.read(cx);
            let _ = self
                .file
                .is_dirty_with_nodes(state, Some(&session.baseline_nodes));
        }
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
            self.file.refresh(self.core.state.read(cx));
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
        self.file.refresh(self.core.state.read(cx));
        if self.find_open {
            self.update_find_results(false, cx);
        }
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn layout_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.layout_open || self.focus {
            return None;
        }
        let t = flow_tokens(cx);
        let active = self.layout_preview.as_ref().map(|session| session.preset);
        let note: String = match &self.layout_preview {
            Some(session) if session.moved_count == 0 => "Already aligned".into(),
            Some(session) if session.pinned_count > 0 => format!(
                "{} moved · {} locked",
                session.moved_count, session.pinned_count
            ),
            Some(session) => format!("{} moved", session.moved_count),
            None => "Choose a layout to preview live".into(),
        };
        let badge = active.map(|preset| format!("Previewing {}", preset.label()));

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

        Some(
            v_flex()
                .id("layout-popover")
                .absolute()
                .bottom(px(56.))
                .left(px(16.))
                .w(px(268.))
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
                .child(div().text_size(px(11.)).text_color(t.muted).child(note))
                .child(h_flex().justify_end().gap_2().child(cancel).child(apply))
                .into_any_element(),
        )
    }
}
