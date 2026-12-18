use super::*;
use crate::spaces::builder::document::Document;
use gpui_flow::{
    DiffStatus, EdgeId, NodeId, SnapshotDiff, SnapshotTrigger, VersionDiffOverlay, Viewport,
};
use gpui_kit::component::{Icon, tooltip::Tooltip};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(super) struct HistoryScrubSession {
    pub(super) snapshot_id: String,
    pub(super) baseline_doc: Document,
    pub(super) baseline_viewport: Viewport,
    pub(super) diff: SnapshotDiff,
    pub(super) focused_node: Option<NodeId>,
    pub(super) focused_edge: Option<EdgeId>,
    baseline_interactive: bool,
}

fn apply_document_fields(state: &mut FlowState, doc: &Document) {
    state.nodes = doc.nodes.clone();
    state.edges = doc.edges.clone();
    state.paper = doc.paper.unwrap_or_default();
    state.style = doc.style;
    state.design_system = doc.design_system.clone();
    state.bookmarks = doc.bookmarks.clone();
    state.set_expanded_trunks(doc.expanded_trunks.clone());
    state.set_layout_constraints(doc.layout_constraints.clone());
    state.presentation_frames = doc.presentation_frames.clone();
    state.set_components(doc.components.clone());
    state.version_diff.clear();
    state.rebuild_lookup();
    state.sync_boundary_collapse();
}

fn apply_snapshot_fields(state: &mut FlowState, snapshot: &gpui_flow::VersionSnapshot) {
    state.nodes = snapshot.nodes.clone();
    state.edges = snapshot.edges.clone();
    state.paper = snapshot.paper.unwrap_or_default();
    state.style = snapshot.style;
    state.design_system = snapshot.design_system.clone();
    state.bookmarks = snapshot.bookmarks.clone();
    state.set_expanded_trunks(snapshot.expanded_trunks.clone());
    state.set_layout_constraints(snapshot.layout_constraints.clone());
    state.presentation_frames = snapshot.presentation_frames.clone();
    state.set_components(snapshot.components.clone());
    state.rebuild_lookup();
    state.sync_boundary_collapse();
}

fn state_from_document(doc: &Document) -> FlowState {
    let mut state = FlowState::new(doc.nodes.clone(), doc.edges.clone());
    state.viewport = doc.viewport;
    state.paper = doc.paper.unwrap_or_default();
    state.style = doc.style;
    state.design_system = doc.design_system.clone();
    state.bookmarks = doc.bookmarks.clone();
    state.set_expanded_trunks(doc.expanded_trunks.clone());
    state.set_layout_constraints(doc.layout_constraints.clone());
    state.presentation_frames = doc.presentation_frames.clone();
    state.set_components(doc.components.clone());
    state
}

impl Architecture {
    fn toggle_history_state(&mut self, cx: &mut Context<Self>) {
        if self.history_open {
            self.discard_history_scrub(cx);
            self.history_open = false;
            self.history_renaming = None;
            self.history_status = None;
            cx.notify();
            return;
        }
        self.discard_layout_preview(cx);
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
        self.design_system_open = false;
        self.ds_status = None;
        self.slash = None;
        self.branch = None;
        self.history_open = true;
        self.history_renaming = None;
        self.history_status = None;
        cx.notify();
    }

    pub(super) fn toggle_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.history_open {
            self.cancel_history_scrub(w, cx);
            self.history_open = false;
            self.history_renaming = None;
            self.history_status = None;
            cx.notify();
            return;
        }
        self.toggle_history_state(cx);
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn cancel_history_scrub(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        self.history_status = None;
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn cancel_history_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.history_renaming.take().is_some() {
            self.history_input
                .update(cx, |input, cx| input.set_value("", w, cx));
        }
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    fn restore_history_baseline(&mut self, animate: bool, cx: &mut Context<Self>) {
        let Some(scrub) = self.history_scrub.take() else {
            return;
        };
        let reduce_motion = cx.reduce_motion();
        let viewport = scrub.baseline_viewport;
        let interactive = scrub.baseline_interactive;
        self.core.state.update(cx, |state, cx| {
            apply_document_fields(state, &scrub.baseline_doc);
            state.interactive = interactive;
            if animate {
                state.animate_viewport_to(
                    viewport,
                    if reduce_motion {
                        0
                    } else {
                        gpui_flow::CAMERA_TRANSITION_MS
                    },
                );
            } else {
                state.set_viewport(viewport);
            }
            cx.notify();
        });
        self.refresh_dirty(cx);
    }

    pub(super) fn discard_history_scrub(&mut self, cx: &mut Context<Self>) {
        self.history_open = false;
        self.history_renaming = None;
        self.restore_history_baseline(true, cx);
        cx.notify();
    }

    pub(super) fn exit_history_scrub_keep_open(&mut self, cx: &mut Context<Self>) {
        self.history_open = true;
        self.history_renaming = None;
        self.restore_history_baseline(true, cx);
        cx.notify();
    }

    pub(super) fn scrub_to_snapshot(&mut self, snapshot_id: String, cx: &mut Context<Self>) {
        let snapshot = self
            .core
            .state
            .read(cx)
            .version_snapshots
            .iter()
            .find(|snapshot| snapshot.id == snapshot_id)
            .cloned();
        let Some(snapshot) = snapshot else {
            self.history_status = Some("Version snapshot not found.".into());
            cx.notify();
            return;
        };
        let existing = self.history_scrub.as_ref().map(|scrub| {
            (
                scrub.baseline_doc.clone(),
                scrub.baseline_viewport,
                scrub.baseline_interactive,
            )
        });
        let (baseline_doc, baseline_viewport, baseline_interactive) = match existing {
            Some(values) => values,
            None => {
                let state = self.core.state.read(cx);
                (formats::document(state), state.viewport, state.interactive)
            }
        };
        let baseline_state = state_from_document(&baseline_doc);
        let diff = baseline_state.diff_against_snapshot(&snapshot);
        self.core.state.update(cx, |state, cx| {
            apply_snapshot_fields(state, &snapshot);
            state.interactive = false;
            state.set_version_diff(VersionDiffOverlay::from_diff(&diff));
            cx.notify();
        });
        self.history_scrub = Some(HistoryScrubSession {
            snapshot_id,
            baseline_doc,
            baseline_viewport,
            diff,
            focused_node: None,
            focused_edge: None,
            baseline_interactive,
        });
        self.history_renaming = None;
        self.refresh_dirty(cx);
        cx.notify();
    }

    pub(super) fn step_history_scrub(&mut self, delta: isize, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .core
            .state
            .read(cx)
            .version_snapshots
            .iter()
            .map(|snapshot| snapshot.id.clone())
            .collect();
        let len = ids.len();
        let current = match &self.history_scrub {
            Some(scrub) => ids
                .iter()
                .position(|id| id == &scrub.snapshot_id)
                .unwrap_or(len),
            None => len,
        };
        let next = (current as isize + delta).clamp(0, len as isize) as usize;
        if next == len {
            if self.history_scrub.is_some() {
                self.exit_history_scrub_keep_open(cx);
            }
            return;
        }
        let Some(id) = ids.get(next).cloned() else {
            return;
        };
        if self
            .history_scrub
            .as_ref()
            .is_some_and(|scrub| scrub.snapshot_id == id)
        {
            return;
        }
        self.scrub_to_snapshot(id, cx);
    }

    pub(super) fn capture_checkpoint(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.history_scrub.is_some() {
            self.exit_history_scrub_keep_open(cx);
        }
        let label = self.history_input.read(cx).value().trim().to_owned();
        self.history_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.history_renaming = None;
        let mut created = None;
        self.core.state.update(cx, |state, cx| {
            created = Some(state.capture_version_snapshot(
                label,
                SnapshotTrigger::Checkpoint,
                unix_now_secs(),
            ));
            cx.notify();
        });
        if let Some(snapshot) = created {
            self.history_status = Some(format!("Saved checkpoint \"{}\"", snapshot.label));
        }
        self.refresh_dirty(cx);
        cx.notify();
    }

    pub(super) fn commit_history_rename(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(snapshot_id) = self.history_renaming.take() else {
            self.capture_checkpoint(w, cx);
            return;
        };
        let label = self.history_input.read(cx).value().trim().to_owned();
        self.history_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        if !gpui_flow::is_valid_snapshot_label(&label) {
            self.history_status = Some(format!(
                "Checkpoint names must be 1–{} characters.",
                gpui_flow::MAX_SNAPSHOT_LABEL_LEN
            ));
            cx.notify();
            return;
        }
        let mut renamed = false;
        self.core.state.update(cx, |state, cx| {
            renamed = state.rename_version_snapshot(&snapshot_id, &label);
            cx.notify();
        });
        if renamed {
            self.history_status = Some(format!("Renamed checkpoint to \"{label}\""));
            self.refresh_dirty(cx);
        }
        cx.notify();
    }

    fn snapshot_label(&self, cx: &App, snapshot_id: &str) -> String {
        self.core
            .state
            .read(cx)
            .version_snapshots
            .iter()
            .find(|snapshot| snapshot.id == snapshot_id)
            .map(|snapshot| snapshot.label.clone())
            .unwrap_or_else(|| snapshot_id.to_owned())
    }

    pub(super) fn sync_find_results(&mut self, cx: &mut Context<Self>) {
        if self.find_open {
            self.update_find_results(false, cx);
        }
    }

    pub(super) fn restore_scrubbed_version(&mut self, cx: &mut Context<Self>) {
        let Some(scrub) = self.history_scrub.take() else {
            return;
        };
        self.history_open = true;
        self.history_renaming = None;
        let snapshot_id = scrub.snapshot_id.clone();
        let label = self.snapshot_label(cx, &snapshot_id);
        let reduce_motion = cx.reduce_motion();
        let mut restored = false;
        self.core.state.update(cx, |state, cx| {
            apply_document_fields(state, &scrub.baseline_doc);
            state.interactive = scrub.baseline_interactive;
            restored = state.restore_version_snapshot(&snapshot_id);
            state.animate_viewport_to(
                scrub.baseline_viewport,
                if reduce_motion {
                    0
                } else {
                    gpui_flow::CAMERA_TRANSITION_MS
                },
            );
            cx.notify();
        });
        self.history_status = Some(if restored {
            format!("Restored \"{label}\" (⌘Z to undo)")
        } else {
            format!("\"{label}\" is already the current drawing")
        });
        self.refresh_dirty(cx);
        self.sync_find_results(cx);
        cx.notify();
    }

    pub(super) fn recover_object_from_scrub(
        &mut self,
        is_node: bool,
        id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(scrub) = self.history_scrub.take() else {
            return;
        };
        self.history_open = true;
        self.history_renaming = None;
        let snapshot_id = scrub.snapshot_id.clone();
        let node_label = scrub
            .diff
            .nodes
            .iter()
            .find(|node| node.id.as_ref() == id.as_str())
            .map(|node| node.label.clone())
            .or_else(|| {
                scrub
                    .baseline_doc
                    .nodes
                    .iter()
                    .find(|node| node.id.as_ref() == id.as_str())
                    .map(|node| node.label.to_string())
            })
            .unwrap_or_else(|| id.clone());
        let edge_label = scrub
            .diff
            .edges
            .iter()
            .find(|edge| edge.id.as_ref() == id.as_str())
            .map(|edge| edge.label.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| id.clone());
        let (cw, ch) = self
            .core
            .state
            .read(cx)
            .canvas_size()
            .unwrap_or((1100.0, 700.0));
        let reduce_motion = cx.reduce_motion();
        let mut outcome = None;
        self.core.state.update(cx, |state, cx| {
            apply_document_fields(state, &scrub.baseline_doc);
            state.interactive = scrub.baseline_interactive;
            outcome = if is_node {
                state.recover_node_from_snapshot(&snapshot_id, &NodeId::from(id.clone()))
            } else {
                state.recover_edge_from_snapshot(&snapshot_id, &EdgeId::from(id.clone()))
            };
            if outcome.is_some() {
                if is_node {
                    let _ = state.focus_search_node(id.as_str(), cw, ch, reduce_motion);
                } else {
                    let _ = state.focus_edge_animated(id.as_str(), cw, ch, reduce_motion);
                }
            }
            cx.notify();
        });
        self.history_status = Some(match outcome {
            Some(result) if is_node => {
                let links = result.recovered_edges.len();
                if links > 0 {
                    format!(
                        "Recovered {node_label} (+{links} link{}) · ⌘Z to undo",
                        if links == 1 { "" } else { "s" }
                    )
                } else {
                    format!("Recovered {node_label} · ⌘Z to undo")
                }
            }
            Some(_) => format!("Recovered connector {edge_label} · ⌘Z to undo"),
            None => "Could not recover that object.".into(),
        });
        self.refresh_dirty(cx);
        self.sync_find_results(cx);
        cx.notify();
    }

    pub(super) fn focus_diff_object(&mut self, is_node: bool, id: String, cx: &mut Context<Self>) {
        let Some(scrub) = self.history_scrub.as_mut() else {
            return;
        };
        if is_node {
            scrub.focused_node = Some(NodeId::from(id.clone()));
            scrub.focused_edge = None;
        } else {
            scrub.focused_edge = Some(EdgeId::from(id.clone()));
            scrub.focused_node = None;
        }
        let (cw, ch) = self
            .core
            .state
            .read(cx)
            .canvas_size()
            .unwrap_or((1100.0, 700.0));
        let reduce_motion = cx.reduce_motion();
        self.core.state.update(cx, |state, cx| {
            if is_node {
                let node_id = NodeId::from(id.clone());
                state.version_diff.focused_node = Some(node_id);
                state.version_diff.focused_edge = None;
                let _ = state.focus_search_node(id.as_str(), cw, ch, reduce_motion);
            } else {
                let edge_id = EdgeId::from(id.clone());
                state.version_diff.focused_edge = Some(edge_id);
                state.version_diff.focused_node = None;
                let _ = state.focus_edge_animated(id.as_str(), cw, ch, reduce_motion);
            }
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn delete_snapshot(&mut self, snapshot_id: String, cx: &mut Context<Self>) {
        if self
            .history_scrub
            .as_ref()
            .is_some_and(|scrub| scrub.snapshot_id == snapshot_id)
        {
            self.exit_history_scrub_keep_open(cx);
        }
        if self.history_renaming.as_deref() == Some(snapshot_id.as_str()) {
            self.history_renaming = None;
        }
        let mut deleted = false;
        self.core.state.update(cx, |state, cx| {
            deleted = state.delete_version_snapshot(&snapshot_id);
            cx.notify();
        });
        if deleted {
            self.history_status = Some("Deleted checkpoint.".into());
            self.refresh_dirty(cx);
        }
        cx.notify();
    }

    pub(super) fn history_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.history_open {
            return div().into_any_element();
        }
        let t = flow_tokens(cx);
        let snapshots = self.core.state.read(cx).version_snapshots.clone();
        let scrub = self.history_scrub.as_ref().map(|session| {
            (
                session.snapshot_id.clone(),
                session.diff.clone(),
                session.focused_node.clone(),
                session.focused_edge.clone(),
            )
        });
        let active_id = scrub.as_ref().map(|(id, ..)| id.clone());
        let renaming = self.history_renaming.clone();

        let close_button = div()
            .id("history-close")
            .role(Role::Button)
            .aria_label("Close version history")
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
            .on_click(cx.listener(|s, _, w, cx| {
                s.cancel_history_scrub(w, cx);
                s.history_open = false;
                s.history_renaming = None;
                s.history_status = None;
                cx.notify();
            }));

        let badge_label = scrub
            .as_ref()
            .map(|(id, ..)| {
                let label = snapshots
                    .iter()
                    .find(|snapshot| snapshot.id == *id)
                    .map(|snapshot| snapshot.label.clone())
                    .unwrap_or_else(|| id.clone());
                format!("Previewing · {label}")
            })
            .unwrap_or_else(|| "Live".to_owned());
        let mut popover = v_flex()
            .id("history-popover")
            .absolute()
            .top(px(64.))
            .right(px(16.))
            .w(px(336.))
            .max_h(px(620.))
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
                                    .child("Version History"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(if scrub.is_some() { t.accent } else { t.line })
                                    .px(px(5.))
                                    .py(px(1.))
                                    .text_size(px(10.))
                                    .text_color(if scrub.is_some() {
                                        t.fg_strong
                                    } else {
                                        t.muted
                                    })
                                    .child(badge_label),
                            ),
                    )
                    .child(close_button),
            );

        let submit_label = if renaming.is_some() {
            "Rename"
        } else {
            "+ Checkpoint"
        };
        let capture_row = h_flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.history_input).small()),
            )
            .child(
                div()
                    .id("history-capture")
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
                    .border_color(t.accent)
                    .bg(t.button_on)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.fg_strong)
                    .cursor_pointer()
                    .hover({
                        let hover = t.button_hover;
                        move |el| el.bg(hover)
                    })
                    .on_click(cx.listener(|s, _, w, cx| {
                        if s.history_renaming.is_some() {
                            s.commit_history_rename(w, cx);
                        } else {
                            s.capture_checkpoint(w, cx);
                        }
                    }))
                    .child(submit_label),
            );
        popover = popover.child(capture_row);

        let live_count = snapshots.len();
        let current_index = active_id
            .as_ref()
            .and_then(|id| snapshots.iter().position(|snapshot| &snapshot.id == id))
            .unwrap_or(live_count);
        let can_prev = current_index > 0;
        let can_next = current_index < live_count;
        let mut track = h_flex().items_center().gap(px(4.)).flex_wrap();
        let prev_button = div()
            .id("history-prev")
            .role(Role::Button)
            .aria_label("Previous version")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.))
            .flex_shrink_0()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .text_xs()
            .text_color(if can_prev {
                t.fg_strong
            } else {
                t.muted.opacity(0.4)
            })
            .when(can_prev, |el| {
                let hover = t.button_hover;
                el.cursor_pointer()
                    .hover(move |el| el.bg(hover))
                    .on_click(cx.listener(|s, _, _, cx| s.step_history_scrub(-1, cx)))
            })
            .child("◀");
        track = track.child(prev_button);
        for (index, snapshot) in snapshots.iter().enumerate() {
            let active = active_id.as_deref() == Some(snapshot.id.as_str());
            let label = format!("v{}", index + 1);
            let tooltip_label = snapshot.label.clone();
            let snapshot_id = snapshot.id.clone();
            let hover = t.button_hover;
            track = track.child(
                div()
                    .id(format!("history-step-{}", snapshot.id))
                    .role(Role::Button)
                    .aria_label(format!("Scrub to {}", snapshot.label))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(24.))
                    .min_w(px(26.))
                    .px(px(5.))
                    .rounded_md()
                    .border_1()
                    .border_color(if active { t.accent } else { t.line })
                    .bg(if active { t.button_on } else { t.pane })
                    .text_size(px(10.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active { t.fg_strong } else { t.fg })
                    .cursor_pointer()
                    .hover(move |el| el.bg(hover))
                    .tooltip(move |w, cx| Tooltip::new(tooltip_label.clone()).build(w, cx))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.scrub_to_snapshot(snapshot_id.clone(), cx);
                    }))
                    .child(label),
            );
        }
        let live_active = active_id.is_none();
        let hover = t.button_hover;
        track = track.child(
            div()
                .id("history-live")
                .role(Role::Button)
                .aria_label("Return to live drawing")
                .flex()
                .items_center()
                .justify_center()
                .h(px(24.))
                .px(px(8.))
                .rounded_md()
                .border_1()
                .border_color(if live_active { t.accent } else { t.line })
                .bg(if live_active { t.button_on } else { t.pane })
                .text_size(px(10.))
                .font_weight(if live_active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if live_active { t.fg_strong } else { t.fg })
                .cursor_pointer()
                .hover(move |el| el.bg(hover))
                .on_click(cx.listener(|s, _, _, cx| s.exit_history_scrub_keep_open(cx)))
                .child("Now"),
        );
        let next_button = div()
            .id("history-next")
            .role(Role::Button)
            .aria_label("Next version")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.))
            .flex_shrink_0()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .text_xs()
            .text_color(if can_next {
                t.fg_strong
            } else {
                t.muted.opacity(0.4)
            })
            .when(can_next, |el| {
                let hover = t.button_hover;
                el.cursor_pointer()
                    .hover(move |el| el.bg(hover))
                    .on_click(cx.listener(|s, _, _, cx| s.step_history_scrub(1, cx)))
            })
            .child("▶");
        track = track.child(next_button);
        popover = popover.child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.muted)
                        .child("TIMELINE"),
                )
                .child(track),
        );

        if snapshots.is_empty() {
            popover = popover.child(
                div()
                    .rounded_md()
                    .border_1()
                    .border_color(t.line)
                    .bg(t.pane)
                    .p_2()
                    .text_xs()
                    .text_color(t.muted)
                    .child("Capture your first checkpoint to enable visual timeline scrubbing and individual object recovery."),
            );
        } else {
            let mut list = v_flex()
                .id("history-list")
                .gap(px(2.))
                .max_h(px(176.))
                .overflow_y_scroll();
            for snapshot in snapshots.iter().rev() {
                let active = active_id.as_deref() == Some(snapshot.id.as_str());
                let is_renaming = renaming.as_deref() == Some(snapshot.id.as_str());
                let label = snapshot.label.clone();
                let trigger = snapshot.trigger.label();
                let counts = format!(
                    "{} node{} · {} link{}",
                    snapshot.nodes.len(),
                    if snapshot.nodes.len() == 1 { "" } else { "s" },
                    snapshot.edges.len(),
                    if snapshot.edges.len() == 1 { "" } else { "s" }
                );
                let snapshot_id = snapshot.id.clone();
                let scrub_id = snapshot.id.clone();
                let rename_id = snapshot.id.clone();
                let rename_label = snapshot.label.clone();
                let delete_id = snapshot.id.clone();
                let hover = t.button_hover;
                let main = v_flex()
                    .id(format!("history-row-{}", snapshot.id))
                    .role(Role::Button)
                    .aria_label(format!("Preview {}", snapshot.label))
                    .flex_1()
                    .min_w_0()
                    .gap(px(1.))
                    .px_1()
                    .py(px(4.))
                    .rounded_md()
                    .when(active, |el| el.bg(t.button_on))
                    .cursor_pointer()
                    .hover(move |el| el.bg(hover))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.history_scrub
                            .as_ref()
                            .is_some_and(|scrub| scrub.snapshot_id == scrub_id)
                        {
                            s.exit_history_scrub_keep_open(cx);
                        } else {
                            s.scrub_to_snapshot(scrub_id.clone(), cx);
                        }
                    }))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(4.))
                            .min_w_0()
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(t.fg_strong)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(t.line)
                                    .px(px(4.))
                                    .py(px(1.))
                                    .text_size(px(9.5))
                                    .text_color(t.muted)
                                    .child(trigger),
                            ),
                    )
                    .child(div().text_size(px(10.)).text_color(t.muted).child(counts));
                let mut row = h_flex()
                    .items_center()
                    .gap_1()
                    .rounded_md()
                    .border_1()
                    .border_color(if is_renaming || active {
                        t.accent
                    } else {
                        t.line
                    })
                    .px_1()
                    .py(px(2.))
                    .child(main);
                if !is_renaming {
                    let hover = t.button_hover;
                    row = row.child(
                        div()
                            .id(format!("history-rename-{}", snapshot.id))
                            .role(Role::Button)
                            .aria_label("Rename checkpoint")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .flex_shrink_0()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(move |el| el.bg(hover))
                            .tooltip(move |w, cx| Tooltip::new("Rename checkpoint").build(w, cx))
                            .child(
                                Icon::new(IconName::Pencil)
                                    .size(px(11.))
                                    .text_color(t.muted),
                            )
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.history_renaming = Some(rename_id.clone());
                                s.history_input.update(cx, |input, cx| {
                                    input.set_value(rename_label.clone(), w, cx)
                                });
                                w.focus(&s.history_input.focus_handle(cx), cx);
                                cx.notify();
                            })),
                    );
                }
                let hover = t.button_hover;
                row = row.child(
                    div()
                        .id(format!("history-delete-{}", snapshot.id))
                        .role(Role::Button)
                        .aria_label(format!("Delete checkpoint {}", snapshot_id))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(22.))
                        .flex_shrink_0()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(move |el| el.bg(hover))
                        .tooltip(move |w, cx| Tooltip::new("Delete checkpoint").build(w, cx))
                        .child(Icon::new(IconName::Trash).size(px(11.)).text_color(t.muted))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.delete_snapshot(delete_id.clone(), cx);
                        })),
                );
                list = list.child(row);
            }
            popover = popover.child(list);
        }

        if let Some((snapshot_id, diff, focused_node, focused_edge)) = scrub.as_ref() {
            let _ = (focused_node, focused_edge);
            let snapshot_label = snapshots
                .iter()
                .find(|snapshot| snapshot.id == *snapshot_id)
                .map(|snapshot| snapshot.label.clone())
                .unwrap_or_else(|| snapshot_id.clone());
            let deleted = diff.deleted_nodes + diff.deleted_edges;
            let modified = diff.modified_nodes + diff.modified_edges;
            let added = diff.added_nodes + diff.added_edges;
            let mut badges = h_flex().items_center().gap(px(4.)).flex_wrap();
            for (label, color, visible) in [
                (format!("{deleted} deleted"), t.green, deleted > 0),
                (format!("{modified} modified"), t.orange, modified > 0),
                (format!("{added} added"), t.muted, added > 0),
            ] {
                if !visible {
                    continue;
                }
                badges = badges.child(
                    div()
                        .rounded_md()
                        .border_1()
                        .border_color(color.opacity(0.6))
                        .px(px(5.))
                        .py(px(1.))
                        .text_size(px(10.))
                        .text_color(color)
                        .child(label),
                );
            }
            let mut style_changes = Vec::new();
            if diff.style_changed {
                style_changes.push("Style");
            }
            if diff.paper_changed {
                style_changes.push("Paper");
            }
            if diff.design_system_changed {
                style_changes.push("Design system");
            }
            if !style_changes.is_empty() {
                badges = badges.child(
                    div()
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .px(px(5.))
                        .py(px(1.))
                        .text_size(px(10.))
                        .text_color(t.muted)
                        .child(format!("{} changed", style_changes.join(", "))),
                );
            }
            let actions = h_flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .id("history-restore")
                        .role(Role::Button)
                        .aria_label(format!("Restore {}", snapshot_label))
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(28.))
                        .rounded_md()
                        .border_1()
                        .border_color(t.accent)
                        .bg(t.button_on)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .cursor_pointer()
                        .hover({
                            let hover = t.button_hover;
                            move |el| el.bg(hover)
                        })
                        .on_click(cx.listener(|s, _, _, cx| s.restore_scrubbed_version(cx)))
                        .child("Restore version"),
                )
                .child(
                    div()
                        .id("history-back-live")
                        .role(Role::Button)
                        .aria_label("Back to Now")
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(28.))
                        .px(px(10.))
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .bg(t.pane)
                        .text_xs()
                        .text_color(t.fg)
                        .cursor_pointer()
                        .hover({
                            let hover = t.button_hover;
                            move |el| el.bg(hover)
                        })
                        .on_click(cx.listener(|s, _, _, cx| s.exit_history_scrub_keep_open(cx)))
                        .child("Back to Now"),
                );
            popover = popover.child(
                v_flex()
                    .gap_2()
                    .mt_1()
                    .pt_2()
                    .border_t_1()
                    .border_color(t.line)
                    .child(
                        h_flex().items_center().justify_between().gap_2().child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.fg_strong)
                                .child(format!("Previewing {snapshot_label}")),
                        ),
                    )
                    .child(badges)
                    .child(actions),
            );
            let mut recover_rows = Vec::new();
            for node in diff
                .nodes
                .iter()
                .filter(|node| matches!(node.status, DiffStatus::Deleted | DiffStatus::Modified))
            {
                recover_rows.push((
                    true,
                    node.id.to_string(),
                    node.label.clone(),
                    node.status,
                    node.summary.clone(),
                    node.connected_edges,
                ));
            }
            for edge in diff
                .edges
                .iter()
                .filter(|edge| matches!(edge.status, DiffStatus::Deleted | DiffStatus::Modified))
            {
                let label = if edge.label.is_empty() {
                    format!("{} → {}", edge.source, edge.target)
                } else {
                    edge.label.clone()
                };
                recover_rows.push((
                    false,
                    edge.id.to_string(),
                    label,
                    edge.status,
                    edge.summary.clone(),
                    0,
                ));
            }
            if recover_rows.is_empty() {
                popover = popover.child(div().text_size(px(10.)).text_color(t.muted).child(
                    if diff.has_changes() {
                        "No deleted or modified objects to recover."
                    } else {
                        "Identical to current live drawing."
                    },
                ));
            } else {
                let mut rows = v_flex()
                    .id("history-recover-list")
                    .gap(px(3.))
                    .max_h(px(220.))
                    .overflow_y_scroll();
                for (is_node, id, label, status, summary, connected_edges) in recover_rows {
                    let deleted_status = status == DiffStatus::Deleted;
                    let status_label = if deleted_status {
                        "Deleted"
                    } else {
                        "Modified"
                    };
                    let status_color = if deleted_status { t.green } else { t.orange };
                    let detail = if deleted_status {
                        if connected_edges > 0 {
                            format!(
                                "{label} · Deleted · {} link{}",
                                connected_edges,
                                if connected_edges == 1 { "" } else { "s" }
                            )
                        } else {
                            format!("{label} · Deleted")
                        }
                    } else if summary.is_empty() {
                        label.clone()
                    } else {
                        format!("{label} · {summary}")
                    };
                    let action_label = if deleted_status { "Recover" } else { "Revert" };
                    let focus_id = id.clone();
                    let action_id = id.clone();
                    let hover = t.button_hover;
                    let mut row = h_flex()
                        .id(format!(
                            "history-object-{}-{}",
                            if is_node { "node" } else { "edge" },
                            id
                        ))
                        .role(Role::Button)
                        .aria_label(format!("Focus {}", detail))
                        .items_center()
                        .gap_1()
                        .w_full()
                        .px_1()
                        .py(px(3.))
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .cursor_pointer()
                        .hover(move |el| el.bg(hover))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.focus_diff_object(is_node, focus_id.clone(), cx);
                        }))
                        .child(
                            div()
                                .size(px(6.))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(status_color),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_size(px(10.))
                                .text_color(t.fg_strong)
                                .child(detail),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .rounded_md()
                                .border_1()
                                .border_color(status_color.opacity(0.6))
                                .px(px(4.))
                                .py(px(1.))
                                .text_size(px(9.))
                                .text_color(status_color)
                                .child(status_label),
                        );
                    row = row.child(
                        div()
                            .id(format!(
                                "history-recover-{}-{}",
                                if is_node { "node" } else { "edge" },
                                action_id
                            ))
                            .role(Role::Button)
                            .aria_label(format!("{} {}", action_label, label))
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(22.))
                            .px(px(6.))
                            .flex_shrink_0()
                            .rounded_md()
                            .border_1()
                            .border_color(t.accent)
                            .bg(t.button_on)
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.fg_strong)
                            .cursor_pointer()
                            .hover({
                                let hover = t.button_hover;
                                move |el| el.bg(hover)
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.recover_object_from_scrub(is_node, action_id.clone(), cx);
                            }))
                            .child(action_label),
                    );
                    rows = rows.child(row);
                }
                popover = popover.child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.muted)
                                .child("OBJECTS TO RECOVER"),
                        )
                        .child(rows),
                );
            }
        } else if !snapshots.is_empty() {
            popover = popover.child(div().text_size(px(10.)).text_color(t.muted).child(
                "Pick any checkpoint on the timeline to scrub visually or recover deleted objects.",
            ));
        }

        if let Some(status) = &self.history_status {
            popover = popover.child(
                div()
                    .rounded_md()
                    .bg(t.pane)
                    .px_2()
                    .py_1()
                    .text_size(px(10.))
                    .text_color(t.fg_strong)
                    .child(status.clone()),
            );
        }
        popover.into_any_element()
    }
}
