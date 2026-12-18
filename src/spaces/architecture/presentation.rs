use super::*;
use gpui_kit::component::{Colorize as _, Icon, tooltip::Tooltip};
use std::collections::HashSet;

fn slide_text_button(
    id: (&'static str, usize),
    label: &'static str,
    tip: &'static str,
    enabled: bool,
    t: subspace_framework::dashboard::Tokens,
    cx: &mut Context<Architecture>,
    click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let mut button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(tip)
        .flex()
        .items_center()
        .justify_center()
        .size(px(22.))
        .flex_shrink_0()
        .rounded_md()
        .text_size(px(12.))
        .text_color(if enabled {
            t.muted
        } else {
            t.muted.opacity(0.35)
        });
    if enabled {
        let hover = t.button_hover;
        button = button
            .cursor_pointer()
            .hover(move |el| el.bg(hover))
            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
            .on_click(cx.listener(move |s, _, w, cx| click(s, w, cx)));
    }
    button.child(label).into_any_element()
}

fn clean_slide_title(raw: &str) -> String {
    let mut clean = String::new();
    for c in raw.chars() {
        if c == '\n' || c == '\r' || c == '\t' || c.is_control() {
            if !clean.ends_with(' ') {
                clean.push(' ');
            }
        } else {
            clean.push(c);
        }
    }
    clean
        .trim()
        .chars()
        .take(gpui_flow::MAX_PRESENTATION_TITLE_LEN)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn clean_slide_notes(raw: &str) -> String {
    raw.chars()
        .map(|c| if c != '\n' && c.is_control() { ' ' } else { c })
        .take(gpui_flow::MAX_PRESENTATION_NOTES_LEN)
        .collect()
}

impl Architecture {
    fn presentation_canvas_size(&self, window: Option<&Window>, cx: &App) -> (f32, f32) {
        self.core
            .state
            .read(cx)
            .canvas_size()
            .or_else(|| {
                window.map(|w| {
                    let size = w.viewport_size();
                    (size.width.as_f32(), size.height.as_f32())
                })
            })
            .filter(|(w, h)| w.is_finite() && h.is_finite() && *w > 0.0 && *h > 0.0)
            .unwrap_or((1280., 760.))
    }

    pub(super) fn toggle_present_popover(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.present_open {
            self.close_present_popover(Some(w), cx);
            return;
        }
        if self.layout_open || self.layout_preview.is_some() {
            self.discard_layout_preview(cx);
        }
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.layers_open = false;
        self.layers_needs_focus = false;
        if self.find_open {
            self.clear_find_state(cx);
        }
        self.slash = None;
        self.branch = None;
        self.present_open = true;
        self.editing_slide_id = None;
        self.slide_progressive = true;
        self.slide_title_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.slide_notes_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.slide_title_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn close_present_popover(&mut self, w: Option<&mut Window>, cx: &mut Context<Self>) {
        self.present_open = false;
        self.editing_slide_id = None;
        if let Some(w) = w {
            self.slide_title_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            self.slide_notes_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn cancel_slide_input(&mut self, w: Option<&mut Window>, cx: &mut Context<Self>) {
        self.editing_slide_id = None;
        self.slide_progressive = true;
        if let Some(w) = w {
            self.slide_title_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            self.slide_notes_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            w.focus(&self.slide_title_input.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn begin_edit_slide(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        let frame = self
            .core
            .state
            .read(cx)
            .presentation_frames
            .iter()
            .find(|frame| frame.id == id)
            .cloned();
        let Some(frame) = frame else {
            return;
        };
        self.editing_slide_id = Some(id);
        self.slide_progressive = frame.progressive;
        self.slide_title_input.update(cx, |input, cx| {
            input.set_value(frame.title.clone(), w, cx);
            input.focus(w, cx);
        });
        self.slide_notes_input
            .update(cx, |input, cx| input.set_value(frame.notes.clone(), w, cx));
        cx.notify();
    }

    pub(super) fn commit_slide_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            cx.notify();
            return;
        }
        let raw_title = self.slide_title_input.read(cx).value().to_string();
        let raw_notes = self.slide_notes_input.read(cx).value().to_string();
        let title = clean_slide_title(&raw_title);
        let notes = clean_slide_notes(&raw_notes);
        let progressive = self.slide_progressive;
        if let Some(id) = self.editing_slide_id.clone() {
            let existing = self
                .core
                .state
                .read(cx)
                .presentation_frames
                .iter()
                .find(|frame| frame.id == id)
                .cloned();
            if let Some(mut updated) = existing {
                if !title.is_empty() {
                    updated.title = title;
                }
                updated.notes = notes;
                updated.progressive = progressive;
                self.edit(cx, |state| {
                    state.update_presentation_frame(&id, updated);
                });
            }
            self.editing_slide_id = None;
        } else {
            let count = self.core.state.read(cx).presentation_frames.len();
            let title = if title.is_empty() {
                format!("Slide {}", count + 1)
            } else {
                title
            };
            let mut captured = false;
            let mut failure = None;
            if count >= gpui_flow::MAX_PRESENTATION_FRAMES {
                failure = Some(format!(
                    "Slide limit reached ({}).",
                    gpui_flow::MAX_PRESENTATION_FRAMES
                ));
            } else {
                let title_for_edit = title.clone();
                let notes_for_edit = notes.clone();
                self.edit(cx, |state| {
                    captured = state
                        .capture_presentation_frame(title_for_edit, notes_for_edit, progressive)
                        .is_some();
                });
                if !captured {
                    failure = Some("Provide a valid slide title and note.".to_owned());
                }
            }
            if let Some(message) = failure {
                self.toast = message.into();
            }
        }
        self.slide_title_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.slide_notes_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.slide_progressive = true;
        w.focus(&self.slide_title_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn capture_quick_slide(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            cx.notify();
            return;
        }
        let raw_title = self.slide_title_input.read(cx).value().to_string();
        let notes = clean_slide_notes(self.slide_notes_input.read(cx).value().as_ref());
        let progressive = self.slide_progressive;
        let (count, selected_title) = {
            let state = self.core.state.read(cx);
            let selected_title = state
                .nodes
                .iter()
                .find(|node| node.selected && !node.hidden && !node.user_hidden)
                .and_then(|node| {
                    let first = node.label.lines().next().unwrap_or("");
                    let cleaned = clean_slide_title(first);
                    (!cleaned.is_empty()).then_some(cleaned)
                });
            (state.presentation_frames.len(), selected_title)
        };
        let mut title = clean_slide_title(&raw_title);
        if title.is_empty() {
            title = selected_title.unwrap_or_else(|| format!("Slide {}", count + 1));
        }
        if count >= gpui_flow::MAX_PRESENTATION_FRAMES {
            self.toast = format!(
                "Slide limit reached ({}).",
                gpui_flow::MAX_PRESENTATION_FRAMES
            )
            .into();
            cx.notify();
            return;
        }
        let mut captured = false;
        self.edit(cx, |state| {
            captured = state
                .capture_presentation_frame(title.clone(), notes.clone(), progressive)
                .is_some();
        });
        if !captured {
            self.toast = "Provide a valid slide title and note.".into();
        }
        self.editing_slide_id = None;
        self.slide_title_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.slide_notes_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.slide_progressive = true;
        w.focus(&self.slide_title_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn update_editing_slide_selection(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.editing_slide_id.clone() else {
            return;
        };
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            cx.notify();
            return;
        }
        let mut updated = false;
        self.edit(cx, |state| {
            let Some(mut frame) = state
                .presentation_frames
                .iter()
                .find(|frame| frame.id == id)
                .cloned()
            else {
                return;
            };
            let mut reveal_nodes = Vec::new();
            let mut seen = HashSet::new();
            for node in &state.nodes {
                if node.selected
                    && !node.hidden
                    && !node.user_hidden
                    && node.stroke_points.is_empty()
                    && seen.insert(node.id.clone())
                {
                    reveal_nodes.push(node.id.clone());
                }
            }
            let selected_edges: Vec<gpui_flow::EdgeId> = state
                .edges
                .iter()
                .filter(|edge| edge.selected && !edge.hidden && !edge.temporary)
                .map(|edge| edge.id.clone())
                .collect();
            let journey_edges = state.order_journey_edges(&selected_edges);
            for edge_id in &journey_edges {
                let Some(edge) = state.edges.iter().find(|edge| edge.id == *edge_id) else {
                    continue;
                };
                for endpoint in [&edge.source, &edge.target] {
                    if state.get_node(endpoint).is_some() && seen.insert(endpoint.clone()) {
                        reveal_nodes.push(endpoint.clone());
                    }
                }
            }
            frame.reveal_nodes = reveal_nodes;
            frame.journey_edges = journey_edges;
            updated = state.update_presentation_frame(&id, frame);
        });
        self.toast = if updated {
            "Updated slide selection.".into()
        } else {
            "Select shapes or connectors to reveal.".into()
        };
        cx.notify();
    }

    pub(super) fn update_editing_slide_camera(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.editing_slide_id.clone() else {
            return;
        };
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            cx.notify();
            return;
        }
        let mut updated = false;
        self.edit(cx, |state| {
            let Some(mut frame) = state
                .presentation_frames
                .iter()
                .find(|frame| frame.id == id)
                .cloned()
            else {
                return;
            };
            frame.viewport = Some(state.viewport);
            updated = state.update_presentation_frame(&id, frame);
        });
        self.toast = if updated {
            "Updated slide camera.".into()
        } else {
            "Move or zoom the canvas first.".into()
        };
        cx.notify();
    }

    pub(super) fn auto_build_presentation(&mut self, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            cx.notify();
            return;
        }
        let mut count = 0usize;
        self.edit(cx, |state| {
            count = state.generate_default_presentation();
        });
        self.toast = if count > 0 {
            format!("Built {count} presentation slides")
        } else {
            "Add shapes before building a walkthrough".to_owned()
        }
        .into();
        cx.notify();
    }

    fn preview_slide_camera(&mut self, index: usize, cx: &mut Context<Self>) {
        let frame = self
            .core
            .state
            .read(cx)
            .presentation_frames
            .get(index)
            .cloned();
        let Some(frame) = frame else {
            return;
        };
        let (width, height) = self.presentation_canvas_size(None, cx);
        let reduce = cx.reduce_motion();
        let duration = if reduce {
            0
        } else {
            gpui_flow::CAMERA_TRANSITION_MS
        };
        self.core.state.update(cx, |state, cx| {
            if let Some(viewport) = frame.viewport {
                state.animate_viewport_to(viewport, duration);
            } else if let Some(target) = frame.target_node.as_ref() {
                state.focus_region(target.as_str(), 56.0, width, height, reduce);
            } else {
                state.fit_view_animated(56.0, width, height, duration);
            }
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn start_presentation_mode(
        &mut self,
        frame_index: usize,
        w: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.components_open = false;
        self.component_renaming = None;
        self.design_system_open = false;
        self.ds_status = None;
        let count = self.core.state.read(cx).presentation_frames.len();
        if count == 0 {
            self.present_open = true;
            self.toast = "Add or auto-build slides to start presenting".into();
            cx.notify();
            return;
        }
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.commit_label(cx);
        self.present_open = false;
        self.editing_slide_id = None;
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.layers_open = false;
        self.layers_needs_focus = false;
        if self.find_open {
            self.clear_find_state(cx);
        }
        self.slash = None;
        self.branch = None;
        self.tool = "select";
        self.space_pan = false;
        self.drag = None;
        if !self.presenting {
            self.present_panels = Some((self.show_library, self.properties));
            self.presenting = true;
            self.dock_revealed = false;
            self.show_library = false;
            self.properties = false;
        }
        let index = frame_index.min(count.saturating_sub(1));
        let (width, height) = self.presentation_canvas_size(w.as_deref(), cx);
        let reduce_motion = cx.reduce_motion();
        let started = self.core.state.update(cx, |state, cx| {
            let started = state.start_presentation(index, width, height, reduce_motion);
            cx.notify();
            started
        });
        if !started {
            self.stop_presentation_mode(None, cx);
            self.present_open = true;
            self.toast = "Add or auto-build slides to start presenting".into();
            cx.notify();
            return;
        }
        if let Some(w) = w {
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn step_presentation_mode(
        &mut self,
        delta: isize,
        w: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if !self.presenting {
            return;
        }
        let (width, height) = self.presentation_canvas_size(w.as_deref(), cx);
        let reduce_motion = cx.reduce_motion();
        self.core.state.update(cx, |state, cx| {
            state.step_presentation(delta, width, height, reduce_motion);
            cx.notify();
        });
        if let Some(w) = w {
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn jump_presentation_frame(
        &mut self,
        index: usize,
        w: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if !self.presenting {
            return;
        }
        if index >= self.core.state.read(cx).presentation_frames.len() {
            return;
        }
        let (width, height) = self.presentation_canvas_size(w.as_deref(), cx);
        let reduce_motion = cx.reduce_motion();
        self.core.state.update(cx, |state, cx| {
            state.goto_presentation_frame(index, width, height, reduce_motion);
            cx.notify();
        });
        if let Some(w) = w {
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn toggle_presentation_pause_mode(&mut self, cx: &mut Context<Self>) {
        if !self.presenting {
            return;
        }
        self.core.state.update(cx, |state, cx| {
            state.toggle_presentation_pause();
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn stop_presentation_mode(
        &mut self,
        w: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if !self.presenting {
            if self.core.state.read(cx).presentation.active {
                self.core.state.update(cx, |state, cx| {
                    state.stop_presentation();
                    cx.notify();
                });
            }
            return;
        }
        self.presenting = false;
        let restored = restore_focus_panels(
            (self.show_library, self.properties),
            self.present_panels.take(),
        );
        self.show_library = restored.0;
        self.properties = restored.1;
        self.core.state.update(cx, |state, cx| {
            state.stop_presentation();
            cx.notify();
        });
        if let Some(w) = w {
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn present_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !(self.present_open && !self.presenting && !self.focus) {
            return None;
        }
        let t = flow_tokens(cx);
        let state = self.core.state.read(cx);
        let frames = state.presentation_frames.clone();
        let interactive = state.interactive;
        let count = frames.len();
        let editing = self.editing_slide_id.is_some();
        let at_limit = !editing && count >= gpui_flow::MAX_PRESENTATION_FRAMES;
        let mut popover = v_flex()
            .id("present-popover")
            .absolute()
            .bottom(px(56.))
            .left(px(16.))
            .w(px(332.))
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
            );
        let mut start = h_flex()
            .id("present-start")
            .role(Role::Button)
            .aria_label("Present from first slide")
            .items_center()
            .justify_center()
            .gap(px(5.))
            .h(px(28.))
            .px(px(10.))
            .flex_shrink_0()
            .rounded_md()
            .border_1()
            .border_color(if count > 0 { t.accent } else { t.line })
            .bg(if count > 0 {
                t.accent.opacity(0.16)
            } else {
                t.pane
            })
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if count > 0 {
                t.fg_strong
            } else {
                t.muted.opacity(0.6)
            })
            .child(
                Icon::new(IconName::Play)
                    .size(px(12.))
                    .text_color(if count > 0 {
                        t.accent.mix_oklab(t.fg_strong, 0.4)
                    } else {
                        t.muted
                    }),
            )
            .child(div().child("Present"));
        if count > 0 {
            let hover = t.button_hover;
            start = start
                .cursor_pointer()
                .hover(move |el| el.bg(hover))
                .on_click(cx.listener(|s, _, w, cx| s.start_presentation_mode(0, Some(w), cx)));
        }
        popover = popover.child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.fg_strong)
                                .child("Slides"),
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
                                .font_features(gpui_kit::FontFeatures(std::sync::Arc::new(vec![(
                                    "tnum".to_string(),
                                    1,
                                )])))
                                .child(format!("{count} / {}", gpui_flow::MAX_PRESENTATION_FRAMES)),
                        ),
                )
                .child(start),
        );
        let action_hover = t.button_hover;
        let auto = div()
            .id("present-auto")
            .role(Role::Button)
            .aria_label("Auto-build a presentation walkthrough")
            .flex()
            .items_center()
            .justify_center()
            .h(px(26.))
            .px(px(10.))
            .flex_1()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .bg(t.pane)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.fg_strong)
            .cursor_pointer()
            .hover(move |el| el.bg(action_hover))
            .on_click(cx.listener(|s, _, _, cx| s.auto_build_presentation(cx)))
            .child("Auto-build");
        let capture = div()
            .id("present-capture")
            .role(Role::Button)
            .aria_label("Capture current selection and camera as a slide")
            .flex()
            .items_center()
            .justify_center()
            .h(px(26.))
            .px(px(10.))
            .flex_1()
            .rounded_md()
            .border_1()
            .border_color(t.accent.opacity(0.55))
            .bg(t.button_on)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.fg_strong)
            .cursor_pointer()
            .hover(move |el| el.bg(action_hover))
            .on_click(cx.listener(|s, _, w, cx| s.capture_quick_slide(w, cx)))
            .child("+ Capture");
        popover = popover.child(h_flex().items_center().gap_1().child(auto).child(capture));

        let mut list = v_flex()
            .id("present-list")
            .gap(px(2.))
            .max_h(px(210.))
            .overflow_y_scroll();
        if frames.is_empty() {
            list = list.child(
                div()
                    .px_1()
                    .py_2()
                    .text_xs()
                    .text_color(t.muted)
                    .child("No slides yet. Select shapes or Auto-build a walkthrough."),
            );
        } else {
            let hover = t.button_hover;
            for (index, frame) in frames.iter().enumerate() {
                let chip = if !frame.journey_edges.is_empty() {
                    format!("Journey {}", frame.journey_edges.len())
                } else if !frame.reveal_nodes.is_empty() {
                    format!("Reveal {}", frame.reveal_nodes.len())
                } else {
                    "Overview".to_owned()
                };
                let title = frame.title.clone();
                let main = h_flex()
                    .id(("present-jump", index))
                    .role(Role::Button)
                    .aria_label(format!("Preview slide {title}"))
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
                            .child(format!("{}", index + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(t.fg_strong)
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .rounded_md()
                            .border_1()
                            .border_color(t.line)
                            .px(px(5.))
                            .py(px(1.))
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child(chip),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.preview_slide_camera(index, cx)));
                let mut row = h_flex().items_center().gap_1().rounded_md().child(main);
                if interactive {
                    let delete_id = frame.id.clone();
                    let edit_id = frame.id.clone();
                    let can_up = index > 0;
                    let can_down = index + 1 < frames.len();
                    row = row
                        .child(slide_text_button(
                            ("slide-up", index),
                            "↑",
                            "Move slide up",
                            can_up,
                            t,
                            cx,
                            move |s, _, cx| {
                                s.edit(cx, |state| {
                                    state.move_presentation_frame(index, index.saturating_sub(1));
                                });
                            },
                        ))
                        .child(slide_text_button(
                            ("slide-down", index),
                            "↓",
                            "Move slide down",
                            can_down,
                            t,
                            cx,
                            move |s, _, cx| {
                                s.edit(cx, |state| {
                                    state.move_presentation_frame(index, index + 1);
                                });
                            },
                        ))
                        .child(slide_text_button(
                            ("slide-rename", index),
                            "✎",
                            "Edit slide",
                            true,
                            t,
                            cx,
                            move |s, w, cx| s.begin_edit_slide(edit_id.clone(), w, cx),
                        ))
                        .child(slide_text_button(
                            ("slide-delete", index),
                            "×",
                            "Delete slide",
                            true,
                            t,
                            cx,
                            move |s, w, cx| {
                                if s.editing_slide_id.as_deref() == Some(delete_id.as_str()) {
                                    s.editing_slide_id = None;
                                    s.slide_title_input.update(cx, |input, cx| {
                                        input.set_value("", w, cx);
                                    });
                                    s.slide_notes_input.update(cx, |input, cx| {
                                        input.set_value("", w, cx);
                                    });
                                    s.slide_progressive = true;
                                }
                                s.edit(cx, |state| {
                                    state.remove_presentation_frame(&delete_id);
                                });
                                cx.notify();
                            },
                        ));
                }
                list = list.child(row);
            }
        }
        popover = popover.child(list);

        let mut form = v_flex()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .bg(t.pane)
            .p_2()
            .child(Input::new(&self.slide_title_input).small())
            .child(Input::new(&self.slide_notes_input).small())
            .child(h_flex().items_center().gap_1().child(Self::chip(
                "slide-progressive".to_owned(),
                "Progressive reveal",
                132.,
                self.slide_progressive,
                cx,
                |s, _, cx| {
                    s.slide_progressive = !s.slide_progressive;
                    cx.notify();
                },
            )));
        if editing {
            form = form.child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(Self::chip(
                        "slide-use-selection".to_owned(),
                        "Use selection",
                        98.,
                        false,
                        cx,
                        |s, _, cx| s.update_editing_slide_selection(cx),
                    ))
                    .child(Self::chip(
                        "slide-use-camera".to_owned(),
                        "Use camera",
                        84.,
                        false,
                        cx,
                        |s, _, cx| s.update_editing_slide_camera(cx),
                    )),
            );
        }
        let submit_label = if editing { "Save" } else { "+ Add" };
        let mut submit = div()
            .id("present-submit")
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
                .on_click(cx.listener(|s, _, w, cx| s.commit_slide_input(w, cx)));
        }
        let cancel_hover = t.button_hover;
        let cancel = div()
            .id("present-cancel")
            .role(Role::Button)
            .aria_label("Cancel slide edit")
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(10.))
            .flex_shrink_0()
            .rounded_md()
            .border_1()
            .border_color(t.line)
            .cursor_pointer()
            .hover(move |el| el.bg(cancel_hover))
            .text_xs()
            .text_color(t.muted)
            .on_click(cx.listener(|s, _, w, cx| s.cancel_slide_input(Some(w), cx)))
            .child("Cancel");
        form = form.child(h_flex().items_center().gap_1().child(submit).child(cancel));
        popover = popover.child(form);
        popover = popover.child(
            div()
                .text_size(px(10.))
                .text_color(t.muted)
                .child("⇧S slides · ⇧↵ present · ← → step · Space pause"),
        );
        Some(popover.into_any_element())
    }

    pub(super) fn presentation_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.presenting {
            return None;
        }
        let t = flow_tokens(cx);
        let state = self.core.state.read(cx);
        let playback = state.presentation.clone();
        let frames = state.presentation_frames.clone();
        let ink = t.accent.mix_oklab(t.fg_strong, 0.4);
        let exit_hover = t.button_hover;
        let exit = h_flex()
            .id("present-exit")
            .absolute()
            .top(px(16.))
            .right(px(16.))
            .occlude()
            .role(Role::Button)
            .aria_label("Exit presentation · Esc")
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .items_center()
            .gap(px(6.))
            .h(px(32.))
            .px(px(10.))
            .rounded_full()
            .bg(t.surface)
            .border_1()
            .border_color(t.accent.opacity(0.65))
            .shadow_md()
            .hover(move |el| el.bg(exit_hover))
            .focus_visible(move |el| el.border_color(t.fg_strong))
            .tooltip(move |w, cx| Tooltip::new("Exit presentation · Esc").build(w, cx))
            .child(Icon::new(IconName::X).size(px(13.)).text_color(ink))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.fg_strong)
                    .child("Exit presentation"),
            )
            .child(div().text_size(px(10.)).text_color(t.muted).child("Esc"))
            .on_click(cx.listener(|s, _, w, cx| s.stop_presentation_mode(Some(w), cx)));
        let mut overlay = div().absolute().inset_0().child(exit);
        let total = frames.len();
        if playback.active && total > 0 {
            let index = playback.frame_index.min(total - 1);
            let frame = &frames[index];
            let can_prev = index > 0;
            let can_next = index + 1 < total;
            let nav_hover = t.button_hover;
            let mut prev = div()
                .id("present-prev")
                .role(Role::Button)
                .aria_label("Previous slide")
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.))
                .flex_shrink_0()
                .rounded_md()
                .text_size(px(16.))
                .text_color(if can_prev {
                    t.fg_strong
                } else {
                    t.muted.opacity(0.35)
                })
                .child("‹");
            if can_prev {
                prev = prev
                    .cursor_pointer()
                    .hover(move |el| el.bg(nav_hover))
                    .on_click(cx.listener(|s, _, w, cx| s.step_presentation_mode(-1, Some(w), cx)));
            }
            let mut next = div()
                .id("present-next")
                .role(Role::Button)
                .aria_label("Next slide")
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.))
                .flex_shrink_0()
                .rounded_md()
                .text_size(px(16.))
                .text_color(if can_next {
                    t.fg_strong
                } else {
                    t.muted.opacity(0.35)
                })
                .child("›");
            if can_next {
                next = next
                    .cursor_pointer()
                    .hover(move |el| el.bg(nav_hover))
                    .on_click(cx.listener(|s, _, w, cx| s.step_presentation_mode(1, Some(w), cx)));
            }
            let counter = div()
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .border_color(t.accent.opacity(0.45))
                .bg(t.accent.opacity(0.16))
                .px(px(9.))
                .py(px(2.))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.fg_strong)
                .font_features(gpui_kit::FontFeatures(std::sync::Arc::new(vec![(
                    "tnum".to_string(),
                    1,
                )])))
                .child(format!("{} / {}", index + 1, total));
            let title = h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.fg_strong)
                        .child(frame.title.clone()),
                )
                .when(!frame.journey_edges.is_empty(), |el| {
                    el.child(
                        div()
                            .flex_shrink_0()
                            .rounded_full()
                            .border_1()
                            .border_color(t.line)
                            .bg(t.button_on)
                            .px(px(7.))
                            .py(px(2.))
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child(format!("Journey · {} hops", frame.journey_edges.len())),
                    )
                });
            let mut row = h_flex()
                .items_center()
                .gap_3()
                .child(prev)
                .child(counter)
                .child(title);
            if !frame.journey_edges.is_empty() {
                let paused = playback.paused;
                let pause_hover = t.button_hover;
                row = row.child(
                    div()
                        .id("present-pause")
                        .role(Role::Button)
                        .aria_label(if paused {
                            "Play journey"
                        } else {
                            "Pause journey"
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(5.))
                        .h(px(28.))
                        .px(px(9.))
                        .flex_shrink_0()
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .bg(t.pane)
                        .cursor_pointer()
                        .hover(move |el| el.bg(pause_hover))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child(
                            Icon::new(if paused {
                                IconName::Play
                            } else {
                                IconName::Pause
                            })
                            .size(px(11.))
                            .text_color(t.muted),
                        )
                        .child(if paused { "Play" } else { "Pause" })
                        .on_click(cx.listener(|s, _, _, cx| s.toggle_presentation_pause_mode(cx))),
                );
            }
            row = row.child(next);
            let mut card = v_flex()
                .w_full()
                .max_w(px(680.))
                .gap(px(6.))
                .rounded(px(14.))
                .border_1()
                .border_color(t.line)
                .bg(t.surface)
                .shadow_lg()
                .px(px(14.))
                .py(px(10.))
                .child(row);
            if !frame.notes.is_empty() {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(t.muted)
                        .child(frame.notes.clone()),
                );
            }
            let mut dots = h_flex().items_center().justify_center().gap(px(2.));
            for i in 0..total {
                let active = i == index;
                let dot = div()
                    .h(px(6.))
                    .rounded_full()
                    .w(px(if active { 18. } else { 6. }))
                    .bg(if active {
                        t.accent
                    } else {
                        t.muted.opacity(0.4)
                    });
                dots =
                    dots.child(
                        div()
                            .id(("present-dot", i))
                            .role(Role::Button)
                            .aria_label(format!("Go to slide {}", i + 1))
                            .cursor_pointer()
                            .px(px(2.))
                            .py(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.jump_presentation_frame(i, Some(w), cx)
                            }))
                            .child(dot),
                    );
            }
            card = card.child(dots);
            overlay = overlay.child(
                h_flex()
                    .id("presenter-bar")
                    .absolute()
                    .bottom(px(20.))
                    .left_0()
                    .right_0()
                    .px(px(16.))
                    .justify_center()
                    .occlude()
                    .child(card),
            );
        }
        Some(overlay.into_any_element())
    }
}
