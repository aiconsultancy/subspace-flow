use super::tools::active_ink;
use super::*;
use gpui_flow::{EdgeType, FlowEdge, MarkerType};
use gpui_kit::component::{Icon, tooltip::Tooltip};

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Direction {
    Left,
    Right,
    Up,
    Down,
}
impl Direction {
    pub(super) fn shortcut(key: &str) -> Option<Self> {
        match key {
            "enter" | "right" => Some(Self::Right),
            "left" => Some(Self::Left),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            _ => None,
        }
    }
}
pub(super) fn selected_shape(state: &FlowState) -> Option<&FlowNode> {
    let mut nodes = state.nodes.iter().filter(|n| n.selected);
    let n = nodes.next()?;
    (state.interactive
        && !n.hidden
        && nodes.next().is_none()
        && formats::simple(kind(n))
        && kind(n) != "text"
        && n.stroke_points.is_empty()
        && state.context_menu.is_none()
        && state.drag_state.is_none()
        && state.resize_state.is_none()
        && state.selection_box.is_none())
    .then_some(n)
}

fn frame_caption_width(caption: &str) -> f32 {
    caption.chars().count() as f32 * 6.0 + 4.0
}

fn frame_group_width(caption: &str, labels: &[&str]) -> f32 {
    frame_caption_width(caption)
        + labels
            .iter()
            .map(|label| 3.0 + frame_chip_width(label))
            .sum::<f32>()
}

fn frame_options_width() -> f32 {
    let backgrounds: [&str; 3] = FRAME_BAR_BACKGROUNDS.map(|(label, _)| label);
    let titles: [&str; 4] = FRAME_BAR_TITLES.map(|(label, _)| label);
    let paddings: [&str; 3] = FRAME_BAR_PADDINGS.map(|(label, _)| label);
    let reflows: [&str; 4] = FRAME_BAR_REFLOWS.map(|(label, _)| label);
    let groups = frame_group_width("Bg", &backgrounds)
        + frame_group_width("Title", &titles)
        + frame_group_width("Pad", &paddings)
        + frame_group_width("Reflow", &reflows);
    groups + 3.0 + 6.0 * 4.0
}

fn typography_options_width() -> f32 {
    let fonts = ["Auto", "Sans", "Hand", "Mono"];
    let sizes = ["S", "M", "L", "XL"];
    let styles = ["L", "C", "R", "B", "I"];
    frame_group_width("Font", &fonts)
        + frame_group_width("Size", &sizes)
        + frame_group_width("Align", &styles)
        + 18.0
}

const TEXT_TOGGLE_WIDTH: f32 = 58.0;

pub(super) fn source_node(state: &FlowState) -> Option<&FlowNode> {
    selected_shape(state).filter(|n| n.parent_id.is_none())
}

pub(super) fn branchable(n: &FlowNode) -> bool {
    !n.locked
        && !n.hidden
        && n.parent_id.is_none()
        && n.stroke_points.is_empty()
        && formats::simple(kind(n))
        && kind(n) != "text"
}

pub(crate) const CYCLE: [&str; 4] = ["rectangle", "diamond", "ellipse", "triangle"];

pub(crate) fn change_shape(node: &mut FlowNode, next: &str) {
    // Keep the displayed fill even when the original shape used its default.
    node.fill_color = Some(node.fill_color.unwrap_or_else(|| paint::color(kind(node))));
    node.node_type = Some(next.to_owned().into());
    node.shape = None;
}

pub(super) fn cycle_shape(state: &mut FlowState, backwards: bool) -> bool {
    let Some(node) = selected_shape(state) else {
        return false;
    };
    let Some(index) = CYCLE.iter().position(|&key| key == kind(node)) else {
        return false;
    };
    if state.connecting.is_some()
        || state.waypoint_drag.is_some()
        || state.pan_drag.is_some()
        || state.edges.iter().any(|e| e.selected)
    {
        return false;
    }
    let step = if backwards { CYCLE.len() - 1 } else { 1 };
    let next = CYCLE[(index + step) % CYCLE.len()];
    let id = node.id.clone();
    state.push_undo();
    let node = state.get_node_mut(&id).expect("selected shape");
    change_shape(node, next);
    true
}

pub(super) fn extend_flow(
    state: &mut FlowState,
    direction: Direction,
    shape: Option<&str>,
) -> Option<SharedString> {
    let source = source_node(state)?;
    let (w, h) = source.dimensions();
    let id = state.unique_id("shape");
    let mut next = card(&id, "", shape.unwrap_or_else(|| kind(source))).size(w, h);
    next.fill_color = source.fill_color;
    next.stroke_color = source.stroke_color;
    next.shape_style = source.shape_style;
    let mut link = FlowEdge::new(state.unique_id("link"), source.id.clone(), id.clone());
    link.floating = true;
    link.sketch = source.sketch;
    link.edge_type = EdgeType::Straight;
    link.marker_end = MarkerType::ArrowClosed;
    insert_toward(state, next, direction);
    state.edges.push(link);
    Some(id)
}

impl Architecture {
    pub(super) fn add_step(
        &mut self,
        direction: Direction,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_shape(direction, None, w, cx);
    }
    pub(super) fn add_shape(
        &mut self,
        direction: Direction,
        shape: Option<&str>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = None;
        self.edit(cx, |st| next = extend_flow(st, direction, shape));
        if let Some(id) = next {
            self.begin_label(id, w, cx);
        }
    }
    pub(super) fn load_sample(&mut self, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            return;
        }
        self.file = Default::default();
        self.request += 1;
        self.tool = "select";
        self.drag = None;
        self.pending_source = Some(SAMPLE.into());
        self.replace(formats::parse(SAMPLE).unwrap(), Library::new(), false, cx);
    }

    pub(super) fn dock(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let ink = active_ink(&t);
        let locked = self.keep_tool;
        let pin_tip = if locked {
            "Tool locked · Click to unlock"
        } else {
            "Keep drawing with the selected tool"
        };
        let pin = h_flex()
            .id("pin-tool")
            .role(Role::Button)
            .aria_label(pin_tip)
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .items_center()
            .justify_center()
            .w(px(30.))
            .h(px(38.))
            .rounded_lg()
            .border_1()
            .border_color(if locked {
                t.accent.opacity(0.65)
            } else {
                transparent_black()
            })
            .bg(if locked {
                t.button_on
            } else {
                transparent_black()
            })
            .hover(move |el| {
                if locked {
                    el.bg(t.button_on)
                } else {
                    el.bg(t.button_hover)
                }
            })
            .active(move |el| el.bg(t.button_on))
            .focus_visible(move |el| el.border_color(t.fg_strong))
            .tooltip(move |w, cx| Tooltip::new(pin_tip).build(w, cx))
            .child(
                Icon::new(if locked {
                    IconName::Lock
                } else {
                    IconName::LockOpen
                })
                .size(px(15.))
                .text_color(if locked { ink } else { t.muted }),
            )
            .on_click(cx.listener(|s, _, w, cx| {
                let next = !s.keep_tool;
                s.set_sticky_default(next, cx);
                w.focus(&s.core.flow.focus_handle(cx), cx);
                cx.notify();
            }));
        h_flex()
            .absolute()
            .top(px(16.))
            .left_0()
            .w_full()
            .justify_center()
            .child(
                h_flex()
                    .id("tool-strip")
                    .occlude()
                    .items_center()
                    .bg(t.surface)
                    .rounded_xl()
                    .border_1()
                    .border_color(t.line)
                    .shadow_md()
                    .px(px(6.))
                    .py(px(4.))
                    .children(self.tools(cx))
                    .child(div().w(px(1.)).h(px(20.)).mx(px(4.)).bg(t.line))
                    .child(pin),
            )
            .into_any_element()
    }

    pub(super) fn welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(card) = self.recovery_card(cx) {
            return card;
        }
        let t = flow_tokens(cx);
        let mut art = String::new();
        for (d, fill, stroke) in [
            ("M8 32L84 24L90 82L14 90Z", "#dceaff", 0x4877ad),
            ("M115 56L163 12L210 56L163 101Z", "#ffefbb", 0xb77b23),
            (
                "M239 57C239 9 327 9 327 57C327 105 239 105 239 57Z",
                "#caf1df",
                0x278567,
            ),
        ] {
            art.push_str(&sketch::contour(d, fill, stroke, d));
        }
        let pen = crate::flow_space::hsla_to_u32(t.fg);
        for d in [
            "M73 15Q111 -7 138 20M126 20L138 20L136 9",
            "M195 85Q218 108 247 87M236 86L247 87L245 98",
        ] {
            art.push_str(&sketch::contour(d, "none", pen, d));
        }
        v_flex()
            .absolute()
            .inset_0()
            .items_center()
            .justify_center()
            .gap_3()
            .child(sketch::image(336., 112., art).w(px(294.)).h(px(98.)))
            .child(
                div()
                    .font_family("Kalam")
                    .text_size(px(29.))
                    .text_color(t.fg_strong)
                    .child("What are you sketching?"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(t.muted)
                    .child("R for a box, P for a pencil, or double-click to type."),
            )
            .child(
                h_flex()
                    .mt_2()
                    .gap_2()
                    .child(Self::button(
                        "start-box",
                        "Draw a box",
                        true,
                        cx,
                        |s, w, cx| s.select_tool("rectangle", w, cx),
                    ))
                    .child(Self::button(
                        "start-example",
                        "Try an example",
                        false,
                        cx,
                        |s, _, cx| s.load_sample(cx),
                    ))
                    .child(Self::button(
                        "start-open",
                        "Open file…",
                        false,
                        cx,
                        |s, w, cx| s.switch_document(canvas_file::Destination::Picker, w, cx),
                    )),
            )
            .into_any_element()
    }

    pub(super) fn begin_label(&mut self, id: SharedString, w: &mut Window, cx: &mut Context<Self>) {
        let st = self.core.state.read(cx);
        let Some(n) = self.draft_text.as_ref().or_else(|| st.get_node(&id)) else {
            return;
        };
        if !st.interactive || n.locked || !n.stroke_points.is_empty() {
            return;
        }
        if kind(n) == "text" {
            let label = n.label.clone();
            self.editing = Some(LabelTarget::Note(id));
            self.core.flow.update(cx, |_, cx| cx.notify());
            self.note.update(cx, |input, cx| {
                input.set_value(label, w, cx);
                input.focus(w, cx);
                input.select_all(w, cx);
            });
            cx.notify();
            return;
        }
        let name = n.label.lines().next().unwrap_or_default().to_owned();
        self.start_editor(LabelTarget::Node(id), name, w, cx);
    }

    pub(super) fn begin_edge_label(
        &mut self,
        id: SharedString,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_edge_label_target(id, gpui_flow::EdgeLabelTarget::Primary, w, cx);
    }

    pub(super) fn begin_edge_label_target(
        &mut self,
        id: SharedString,
        target: gpui_flow::EdgeLabelTarget,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = {
            let st = self.core.state.read(cx);
            if !st.interactive {
                return;
            }
            let Some(edge) = st.edges.iter().find(|e| e.id == id && !e.hidden) else {
                return;
            };
            match &target {
                gpui_flow::EdgeLabelTarget::Primary => {
                    edge.label.as_deref().unwrap_or_default().to_owned()
                }
                gpui_flow::EdgeLabelTarget::Extra(extra_id) => {
                    let Some(extra) = edge.extra_labels.iter().find(|e| e.id == *extra_id) else {
                        return;
                    };
                    extra.text.to_string()
                }
            }
        };
        let already_selected = self
            .core
            .state
            .read(cx)
            .edges
            .iter()
            .any(|e| e.id == id && e.selected && !e.hidden);
        if !already_selected {
            self.core.state.update(cx, |st, cx| {
                st.clear_selection();
                if let Some(edge) = st.edges.iter_mut().find(|e| e.id == id && !e.hidden) {
                    edge.selected = true;
                }
                cx.notify();
            });
        }
        self.start_editor(
            LabelTarget::Edge {
                id,
                target,
                create_at_t: None,
            },
            text,
            w,
            cx,
        );
    }

    pub(super) fn begin_add_edge_label(
        &mut self,
        id: SharedString,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (has_primary, extra_count, t) = {
            let st = self.core.state.read(cx);
            if !st.interactive {
                return;
            }
            let Some(edge) = st.edges.iter().find(|e| e.id == id && !e.hidden) else {
                return;
            };
            (
                edge.label.is_some(),
                edge.extra_labels.len(),
                gpui_flow::FlowState::next_edge_label_t(edge),
            )
        };
        if !has_primary {
            self.begin_edge_label(id, w, cx);
            return;
        }
        if extra_count >= gpui_flow::MAX_EDGE_EXTRA_LABELS {
            return;
        }
        self.start_editor(
            LabelTarget::Edge {
                id,
                target: gpui_flow::EdgeLabelTarget::Primary,
                create_at_t: Some(t),
            },
            String::new(),
            w,
            cx,
        );
    }

    fn start_editor(
        &mut self,
        target: LabelTarget,
        name: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing = Some(target);
        self.inline.update(cx, |input, cx| {
            input.set_value(name, w, cx);
            input.focus(w, cx);
            input.select_all(w, cx);
        });
        cx.notify();
    }

    pub(super) fn editing_note(&self) -> bool {
        matches!(self.editing, Some(LabelTarget::Note(_)))
    }

    pub(super) fn commit_label(&mut self, cx: &mut Context<Self>) {
        let value = if self.editing_note() {
            self.note.read(cx).value()
        } else {
            self.inline.read(cx).value()
        };
        let Some(target) = self.editing.take() else {
            return;
        };
        let id = match target {
            LabelTarget::Node(id) | LabelTarget::Note(id) => id,
            LabelTarget::Edge {
                id,
                target,
                create_at_t,
            } => {
                let cleaned = value.trim();
                if let Some(t) = create_at_t {
                    if !cleaned.is_empty() {
                        self.edit(cx, |st| {
                            st.add_edge_extra_label(id.as_str(), value, t);
                        });
                    }
                } else {
                    let next: Option<SharedString> = (!cleaned.is_empty()).then_some(value);
                    self.edit(cx, |st| {
                        st.set_edge_label_text(id.as_str(), &target, next);
                    });
                }
                return;
            }
        };
        if let Some(mut draft) = self.draft_text.take() {
            if !value.trim().is_empty() {
                draft.label = value;
                let doc_style = self.active_style(cx);
                notes::fit_for(&mut draft, doc_style);
                self.edit(cx, |st| place(st, draft));
            }
            cx.notify();
            return;
        }
        self.edit(cx, |st| {
            let Some(n) = st.get_node(&id) else { return };
            if n.locked {
                return;
            }
            let label = notes::replacement(n, &value);
            if n.label.as_ref() != label {
                st.push_undo();
                let doc_style = st.active_visual_style();
                if let Some(n) = st.get_node_mut(&id) {
                    n.label = label.into();
                    notes::fit_for(n, doc_style);
                }
            }
        });
    }

    pub(super) fn inline_editor(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.core.state.read(cx);
        let (x, y, width) = match self.editing.as_ref()? {
            LabelTarget::Node(id) | LabelTarget::Note(id) => {
                let n = self.draft_text.as_ref().or_else(|| s.get_node(id))?;
                let (x, y) = s.viewport.flow_to_screen(n.position);
                let (w, h) = n.dimensions();
                let mid = if kind(n) == "Boundary" { 18. } else { h / 2. };
                (
                    x + w * s.viewport.zoom / 2.,
                    y + mid * s.viewport.zoom,
                    w * s.viewport.zoom,
                )
            }
            LabelTarget::Edge {
                id,
                target,
                create_at_t,
            } => {
                let e = s.edges.iter().find(|e| e.id == *id)?;
                let (x, y) = if let Some(t) = *create_at_t {
                    let point = gpui_flow::edges::edge_label_anchor(s, e, t, 0.0, 0.0)?;
                    s.viewport.flow_to_screen(point)
                } else {
                    let placed = gpui_flow::edges::layout_edge_labels(s);
                    if let Some(label) = placed
                        .iter()
                        .find(|label| label.edge_id == *id && &label.target == target)
                    {
                        s.viewport.flow_to_screen(label.center)
                    } else {
                        gpui_flow::edges::compute_edge_label_position(s, e)?
                    }
                };
                (x, y, 200.)
            }
        };
        let (cw, ch) = s.canvas_size()?;
        let blueprint = s.active_visual_style() == gpui_flow::VisualStyle::Blueprint;
        let note = self.editing_note();
        let min_width = if note { 260. } else { 160. };
        let width = width.clamp(min_width, 380.).min(cw);
        let left = (x - width / 2.).clamp(0., (cw - width).max(0.));
        let height = if note { 90. } else { 34. };
        let top = (y - height / 2.).clamp(0., (ch - height).max(0.));
        let show_next = matches!(&self.editing,Some(LabelTarget::Node(id)) if source_node(s).is_some_and(|n| n.id==*id))
            && top + 64. < ch
            && width >= 170.;
        let t = flow_tokens(cx);
        Some(
            div()
                .absolute()
                .left(px(left))
                .map(|el| {
                    if note && top + 220. > ch {
                        el.bottom(px((ch - top - height).max(0.)))
                    } else {
                        el.top(px(top))
                    }
                })
                .w(px(width))
                .occlude()
                .shadow_md()
                .bg(flow_tokens(cx).surface)
                .rounded_md()
                .on_mouse_down_out(cx.listener(|s, _, _, cx| s.commit_label(cx)))
                .when(note, |el| {
                    let area = Textarea::new(&self.note);
                    let area = if blueprint {
                        area.text_color(rgb(0xf0f8ff)).bg(rgb(0x0d3660))
                    } else {
                        area
                    };
                    el.child(area).child(
                        div()
                            .py_1()
                            .text_center()
                            .text_xs()
                            .text_color(if blueprint {
                                rgb(0x9dd0f7).into()
                            } else {
                                t.muted
                            })
                            .child(
                                "Enter to save · Shift+Enter new line · **bold** *italic* `code`",
                            ),
                    )
                })
                .when(!note, |el| el.child(Input::new(&self.inline)))
                .when(show_next, |el| {
                    el.child(
                        h_flex()
                            .justify_center()
                            .w_full()
                            .py_1()
                            .text_xs()
                            .text_color(t.fg)
                            .child("↵ Done     ⌘↵ Next step"),
                    )
                })
                .into_any_element(),
        )
    }

    pub(super) fn selection_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let min_top = if self.has_task_tray(cx) { 116. } else { 76. };
        let state = self.core.state.read(cx);
        if !state.interactive
            || state.selection_box.is_some()
            || state.resize_state.is_some()
            || state.context_menu.is_some()
            || state.drag_state.is_some()
        {
            return None;
        }
        let mut selected = state.nodes.iter().filter(|n| n.selected && !n.hidden);
        let n = selected.next()?;
        let multiple = selected.next().is_some();
        let frame = kind(n) == "Boundary";
        let collapsed = n.collapsed;
        let editable = n.stroke_points.is_empty();
        let colors = !kind(n).starts_with("icon:");
        let current = if !editable || frame {
            n.stroke_color
        } else {
            Some(n.fill_color.unwrap_or_else(|| paint::color(kind(n))))
        };
        let id = n.id.clone();
        let text_style = n.text_style;
        let locked = !multiple && n.locked;
        let (left, top, right, bottom) = state.visible_nodes_bounds(true)?;
        let (x, y) = state.viewport.flow_to_screen(FlowPoint::new(left, top));
        let (w, h) = (right - left, bottom - top);
        let z = state.viewport.zoom;
        let (cw, ch) = state.canvas_size()?;
        if x + w * z < 0. || x > cw || y + h * z < 0. || y > ch {
            return None;
        }
        if locked {
            let width = 178.;
            let left = (x + (w * z - width) / 2.).clamp(8., (cw - width - 12.).max(8.));
            let above = y - 50.;
            let below = y + h * z + 12.;
            let top = if above > min_top && below + 48. > ch {
                above
            } else {
                below.min(ch - 48.)
            };
            let top = top.clamp(min_top, (ch - 48.).max(min_top));
            let t = flow_tokens(cx);
            let unlock_id = id.clone();
            return Some(
                h_flex()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .id("selection-tools")
                    .occlude()
                    .items_center()
                    .rounded_lg()
                    .border_1()
                    .border_color(t.line)
                    .bg(t.surface)
                    .shadow_md()
                    .p_1()
                    .gap_1()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .px_1()
                            .child(Icon::new(IconName::Lock).size(px(12.)).text_color(t.muted))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.fg_strong)
                                    .child("Locked"),
                            ),
                    )
                    .child(tb(
                        "unlock-object",
                        IconName::LockOpen,
                        "Unlock",
                        "Unlock layer",
                        false,
                        move |s, cx| {
                            s.edit(cx, |st| {
                                st.toggle_node_locked(&unlock_id);
                            });
                        },
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        let extend = source_node(state).is_some();
        let shape = !multiple && editable && formats::simple(kind(n)) && kind(n) != "text";
        let text_editable = !multiple && notes::editable(n);
        let text_panel = text_editable && self.show_text;
        let frame_panel = !multiple && frame;
        let frame_options = frame_panel && self.show_frame && !text_panel;
        let show_next = extend && cw >= 630. && !text_panel;
        let show_label =
            !multiple && editable && (!shape || cw >= 550.) && !frame_options && !text_panel;
        let extra_text_toggle = if text_editable && !text_panel {
            TEXT_TOGGLE_WIDTH + 4.
        } else {
            0.
        };
        let width = if text_panel {
            8. + TEXT_TOGGLE_WIDTH + 4. + typography_options_width() + 4. + 1. + 4. + 32. + 4. + 32.
        } else if shape {
            460. + if show_label { 66. } else { 0. }
                + if show_next { 76. } else { 0. }
                + extra_text_toggle
        } else if multiple {
            354.
        } else if frame_panel {
            (if frame_options {
                156. + frame_options_width()
            } else {
                640.
            }) + extra_text_toggle
        } else if extend {
            350. + extra_text_toggle
        } else if editable {
            264. + extra_text_toggle
        } else {
            198.
        };
        let left = (x + (w * z - width) / 2.).clamp(8., (cw - width - 12.).max(8.));
        let clearance = if extend { 30. } else { 0. };
        let above = y - 50. - clearance;
        let below = y + h * z + 12. + clearance;
        let covers_node = |top: f32| {
            state.nodes.iter().any(|other| {
                if other.selected || other.hidden || other.z_index < 0 {
                    return false;
                }
                let (ox, oy) = state.viewport.flow_to_screen(other.position);
                let (ow, oh) = other.dimensions();
                ox < left + width && ox + ow * z > left && oy < top + 40. && oy + oh * z > top
            })
        };
        let top =
            if above > min_top && (below + 48. > ch || !covers_node(above) || covers_node(below)) {
                above
            } else {
                below.min(ch - 48.)
            };
        let top = top.clamp(min_top, (ch - 48.).max(min_top));
        let t = flow_tokens(cx);
        let mut bar = h_flex()
            .absolute()
            .left(px(left))
            .top(px(top))
            .id("selection-tools")
            .occlude()
            .rounded_lg()
            .border_1()
            .border_color(t.line)
            .bg(t.surface)
            .shadow_md()
            .p_1()
            .gap_1();
        if show_label {
            let id = id.clone();
            bar = bar.child(Self::button(
                "rename",
                "Label ↵",
                false,
                cx,
                move |s, w, cx| s.begin_label(id.clone(), w, cx),
            ));
        }
        if show_next {
            bar = bar.child(Self::button(
                "next-shape",
                "+ Next ⌘↵",
                false,
                cx,
                |s, w, cx| s.add_step(Direction::Right, w, cx),
            ));
        }
        if multiple || (frame && !frame_options) {
            bar = bar.child(tb(
                "wrap",
                IconName::Layers,
                if multiple { "Group" } else { "Ungroup" },
                "Group or release the selection",
                false,
                |s, cx| s.group(cx),
                cx,
            ));
        }
        if !multiple && frame && !frame_options && !text_panel {
            let boundary_id = id.clone();
            bar = bar.child(tb(
                "boundary-collapse",
                if collapsed {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronUp
                },
                if collapsed { "Expand" } else { "Collapse" },
                if collapsed {
                    "Expand boundary · C"
                } else {
                    "Collapse boundary · C"
                },
                false,
                move |s, cx| {
                    s.edit(cx, |st| {
                        st.toggle_boundary_collapse(&boundary_id);
                    });
                },
                cx,
            ));
        }
        if multiple {
            bar = bar.child(tb(
                "align-row",
                IconName::AlignHorizontalDistributeCenter,
                "Row",
                "Align tops and space evenly",
                false,
                |s, cx| {
                    s.edit(cx, |st| {
                        st.align_selected_row();
                    })
                },
                cx,
            ));
        }
        if text_panel {
            bar = bar.child(self.text_toggle_button(cx));
            bar = bar.child(self.text_options(text_style, id.clone(), cx));
        } else if shape {
            bar = bar.child(Self::button(
                "shape-style",
                if self.show_style { "Colours" } else { "Style" },
                self.show_style,
                cx,
                |s, w, cx| {
                    s.show_style = !s.show_style;
                    s.show_text = false;
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                    cx.notify();
                },
            ));
            bar = bar.child(if self.show_style {
                self.style_palette(id, cx)
            } else {
                self.shape_palette(id, cx)
            });
            bar = bar.child(Self::button(
                "format-brush",
                "Brush",
                false,
                cx,
                |s, w, cx| s.copy_style(true, w, cx),
            ));
            if text_editable {
                bar = bar.child(self.text_toggle_button(cx));
            }
        } else if frame_panel {
            bar = bar.child(div().w(px(1.)).h(px(18.)).bg(t.line));
            bar = bar.child(Self::button(
                "frame-panel",
                if self.show_frame { "Colours" } else { "Frame" },
                self.show_frame,
                cx,
                |s, w, cx| {
                    s.show_frame = !s.show_frame;
                    s.show_text = false;
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                    cx.notify();
                },
            ));
            bar = bar.child(if self.show_frame {
                self.frame_options(id.clone(), cx)
            } else {
                self.frame_colours(id.clone(), cx)
            });
            if text_editable {
                bar = bar.child(self.text_toggle_button(cx));
            }
        } else if colors {
            if editable || multiple {
                bar = bar.child(div().w(px(1.)).h(px(18.)).bg(t.line));
            }
            for (label, color) in palette::FILLS {
                bar = bar.child(
                    div()
                        .id(label)
                        .role(Role::Button)
                        .aria_label(label)
                        .size(px(20.))
                        .rounded_full()
                        .bg(rgb(color))
                        .border_1()
                        .border_color(t.line)
                        .when(!multiple && current == Some(color), |el| {
                            el.flex()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(0x263752))
                                .text_xs()
                                .child("✓")
                        })
                        .cursor_pointer()
                        .hover(|el| el.border_color(t.fg_strong))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.edit(cx, |st| {
                                st.push_undo();
                                for n in st.nodes.iter_mut().filter(|n| {
                                    n.selected && !n.locked && !kind(n).starts_with("icon:")
                                }) {
                                    if !n.stroke_points.is_empty() || kind(n) == "Boundary" {
                                        n.stroke_color = Some(color);
                                    } else {
                                        n.fill_color = Some(color);
                                    }
                                }
                            });
                            w.focus(&s.core.flow.focus_handle(cx), cx);
                        })),
                );
            }
            if text_editable {
                bar = bar.child(self.text_toggle_button(cx));
            }
        } else if text_editable {
            bar = bar.child(self.text_toggle_button(cx));
        }
        Some(
            bar.child(div().w(px(1.)).h(px(18.)).bg(t.line))
                .child(tb(
                    "duplicate-object",
                    IconName::Copy,
                    "",
                    "Duplicate",
                    false,
                    |s, cx| {
                        s.edit(cx, |st| {
                            if st.copy_selected() > 0 {
                                st.paste_clipboard();
                            }
                        })
                    },
                    cx,
                ))
                .child(tb(
                    "delete-object",
                    IconName::Trash,
                    "",
                    "Delete",
                    false,
                    |s, cx| {
                        s.edit(cx, |st| {
                            st.delete_selected();
                        })
                    },
                    cx,
                ))
                .into_any_element(),
        )
    }
    fn text_toggle_button(&self, cx: &mut Context<Self>) -> AnyElement {
        Self::button(
            "selection-text-toggle",
            "Text",
            self.show_text,
            cx,
            |s, w, cx| {
                s.show_text = !s.show_text;
                s.show_style = false;
                s.show_frame = false;
                w.focus(&s.core.flow.focus_handle(cx), cx);
                cx.notify();
            },
        )
    }

    fn text_options(
        &self,
        style: gpui_flow::TextStyle,
        id: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = flow_tokens(cx);
        let caption = |name: &'static str| {
            div()
                .w(px(frame_caption_width(name)))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(px(9.0))
                .text_color(t.muted)
                .child(name)
        };
        let divider = || div().w(px(1.)).h(px(18.)).flex_shrink_0().bg(t.line);
        let mut row = h_flex().items_center().gap_1();
        let mut font = h_flex().items_center().gap(px(3.)).child(caption("Font"));
        for value in [
            gpui_flow::TextFont::Auto,
            gpui_flow::TextFont::Sans,
            gpui_flow::TextFont::Hand,
            gpui_flow::TextFont::Mono,
        ] {
            let node_id = id.clone();
            let label = value.label();
            font = font.child(Self::chip(
                format!("selection-text-font-{}", label.to_lowercase()),
                label,
                frame_chip_width(label),
                style.font == value,
                cx,
                move |s, w, cx| {
                    s.apply_text_style_change(
                        vec![node_id.clone()],
                        TextStyleChange::Font(value),
                        cx,
                    );
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        row = row.child(font).child(divider());
        let mut size = h_flex().items_center().gap(px(3.)).child(caption("Size"));
        for (value, suffix) in [
            (gpui_flow::TextSize::Small, "small"),
            (gpui_flow::TextSize::Medium, "medium"),
            (gpui_flow::TextSize::Large, "large"),
            (gpui_flow::TextSize::XLarge, "xlarge"),
        ] {
            let node_id = id.clone();
            let label = value.short_label();
            size = size.child(Self::chip(
                format!("selection-text-size-{suffix}"),
                label,
                frame_chip_width(label),
                style.size == value,
                cx,
                move |s, w, cx| {
                    s.apply_text_style_change(
                        vec![node_id.clone()],
                        TextStyleChange::Size(value),
                        cx,
                    );
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        row = row.child(size).child(divider());
        let mut style_row = h_flex().items_center().gap(px(3.)).child(caption("Align"));
        for (value, label) in [
            (gpui_flow::TextAlign::Left, "L"),
            (gpui_flow::TextAlign::Center, "C"),
            (gpui_flow::TextAlign::Right, "R"),
        ] {
            let node_id = id.clone();
            let suffix = value.label().to_lowercase();
            style_row = style_row.child(Self::chip(
                format!("selection-text-align-{suffix}"),
                label,
                frame_chip_width(label),
                style.align == value,
                cx,
                move |s, w, cx| {
                    s.apply_text_style_change(
                        vec![node_id.clone()],
                        TextStyleChange::Align(value),
                        cx,
                    );
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        let bold_id = id.clone();
        style_row = style_row.child(Self::chip(
            "selection-text-bold".into(),
            "B",
            frame_chip_width("B"),
            style.bold,
            cx,
            move |s, w, cx| {
                s.apply_text_style_change(vec![bold_id.clone()], TextStyleChange::ToggleBold, cx);
                w.focus(&s.core.flow.focus_handle(cx), cx);
            },
        ));
        let italic_id = id.clone();
        style_row = style_row.child(Self::chip(
            "selection-text-italic".into(),
            "I",
            frame_chip_width("I"),
            style.italic,
            cx,
            move |s, w, cx| {
                s.apply_text_style_change(
                    vec![italic_id.clone()],
                    TextStyleChange::ToggleItalic,
                    cx,
                );
                w.focus(&s.core.flow.focus_handle(cx), cx);
            },
        ));
        row = row.child(style_row);
        row.into_any_element()
    }

    fn frame_colours(&self, id: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let active = self.paint_channel;
        let (fill_color, stroke_color) = {
            let Some(n) = self.core.state.read(cx).get_node(&id) else {
                return div().into_any_element();
            };
            (n.fill_color, n.stroke_color)
        };
        let current = match active {
            palette::Channel::Fill => fill_color,
            palette::Channel::Stroke => stroke_color,
        };
        let active_label = match active {
            palette::Channel::Fill => "Fill",
            palette::Channel::Stroke => "Stroke",
        };
        let mut row = h_flex().items_center().gap_1();
        for (channel, label, preview_color) in [
            (palette::Channel::Fill, "Fill", fill_color),
            (palette::Channel::Stroke, "Stroke", stroke_color),
        ] {
            let preview = div()
                .size(px(10.))
                .rounded_full()
                .border_1()
                .border_color(t.line)
                .when_some(preview_color, |el, color| el.bg(rgb(color)));
            row = row.child(
                h_flex()
                    .id(format!("frame-channel-{}", label.to_lowercase()))
                    .role(Role::Button)
                    .aria_label(label)
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .w(px(52.))
                    .h(px(24.))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(if channel == active { t.accent } else { t.line })
                    .bg(if channel == active {
                        t.button_on
                    } else {
                        t.pane
                    })
                    .hover(|el| el.bg(t.button_hover))
                    .text_size(px(10.0))
                    .text_color(if channel == active { t.fg_strong } else { t.fg })
                    .child(preview)
                    .child(label)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.paint_channel = channel;
                        w.focus(&s.core.flow.focus_handle(cx), cx);
                        cx.notify();
                    })),
            );
        }
        let swatches = match active {
            palette::Channel::Fill => palette::FILLS,
            palette::Channel::Stroke => palette::STROKES,
        };
        for (name, color) in swatches {
            let node_id = id.clone();
            row = row.child(
                div()
                    .id(format!("frame-swatch-{name}"))
                    .role(Role::Button)
                    .aria_label(format!("{active_label}: {name}"))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded_full()
                    .bg(rgb(color))
                    .border_1()
                    .border_color(if current == Some(color) {
                        t.fg_strong
                    } else {
                        t.line
                    })
                    .text_xs()
                    .text_color(rgb(gpui_flow::readable_ink(color)))
                    .when(current == Some(color), |el| el.child("✓"))
                    .hover(|el| el.border_color(t.fg_strong))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        let node_id = node_id.clone();
                        s.edit(cx, |st| {
                            let Some(n) = st.get_node(&node_id) else {
                                return;
                            };
                            if !n.selected || n.locked || kind(n) != "Boundary" {
                                return;
                            }
                            let existing = match active {
                                palette::Channel::Fill => n.fill_color,
                                palette::Channel::Stroke => n.stroke_color,
                            };
                            if existing == Some(color) {
                                return;
                            }
                            st.push_undo();
                            if let Some(n) = st.get_node_mut(&node_id) {
                                match active {
                                    palette::Channel::Fill => {
                                        n.fill_color = Some(color);
                                        if n.frame_style.background
                                            == gpui_flow::FrameBackground::None
                                        {
                                            n.frame_style.background =
                                                gpui_flow::FrameBackground::Tinted;
                                        }
                                    }
                                    palette::Channel::Stroke => n.stroke_color = Some(color),
                                }
                            }
                        });
                        w.focus(&s.core.flow.focus_handle(cx), cx);
                    })),
            );
        }
        let reset_id = id.clone();
        row = row.child(tb(
            "frame-reset-colour",
            IconName::RotateCcw,
            "",
            match active {
                palette::Channel::Fill => "Reset fill",
                palette::Channel::Stroke => "Reset stroke",
            },
            false,
            move |s, cx| {
                let node_id = reset_id.clone();
                s.edit(cx, |st| {
                    let Some(n) = st.get_node(&node_id) else {
                        return;
                    };
                    if !n.selected || n.locked || kind(n) != "Boundary" {
                        return;
                    }
                    let existing = match active {
                        palette::Channel::Fill => n.fill_color,
                        palette::Channel::Stroke => n.stroke_color,
                    };
                    if existing.is_none() {
                        return;
                    }
                    st.push_undo();
                    if let Some(n) = st.get_node_mut(&node_id) {
                        match active {
                            palette::Channel::Fill => n.fill_color = None,
                            palette::Channel::Stroke => n.stroke_color = None,
                        }
                    }
                });
            },
            cx,
        ));
        row.into_any_element()
    }

    fn frame_options(&self, id: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let style = {
            let Some(n) = self.core.state.read(cx).get_node(&id) else {
                return div().into_any_element();
            };
            n.frame_style
        };
        let caption = |name: &'static str| {
            div()
                .w(px(frame_caption_width(name)))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(px(9.0))
                .text_color(t.muted)
                .child(name)
        };
        let divider = || div().w(px(1.)).h(px(18.)).flex_shrink_0().bg(t.line);
        let mut row = h_flex().items_center().gap_1();
        let mut bg = h_flex().items_center().gap(px(3.)).child(caption("Bg"));
        for (label, value) in FRAME_BAR_BACKGROUNDS {
            let node_id = id.clone();
            bg = bg.child(Self::chip(
                format!("frame-bg-{label}"),
                label,
                frame_chip_width(label),
                style.background == value,
                cx,
                move |s, w, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.background = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        row = row.child(bg).child(divider());
        let mut title = h_flex().items_center().gap(px(3.)).child(caption("Title"));
        for (label, value) in FRAME_BAR_TITLES {
            let node_id = id.clone();
            title = title.child(Self::chip(
                format!("frame-title-{label}"),
                label,
                frame_chip_width(label),
                style.title == value,
                cx,
                move |s, w, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.title = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        row = row.child(title).child(divider());
        let mut pad = h_flex().items_center().gap(px(3.)).child(caption("Pad"));
        for (label, value) in FRAME_BAR_PADDINGS {
            let node_id = id.clone();
            pad = pad.child(Self::chip(
                format!("frame-pad-{label}"),
                label,
                frame_chip_width(label),
                style.padding == value,
                cx,
                move |s, w, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.padding = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        row = row.child(pad).child(divider());
        let mut reflow = h_flex().items_center().gap(px(3.)).child(caption("Reflow"));
        for (label, value) in FRAME_BAR_REFLOWS {
            let node_id = id.clone();
            reflow = reflow.child(Self::chip(
                format!("frame-reflow-{label}"),
                label,
                frame_chip_width(label),
                style.reflow == value,
                cx,
                move |s, w, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.reflow = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ));
        }
        row = row.child(reflow);
        row.into_any_element()
    }

    pub(super) fn focus_reveal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.focus || self.dock_revealed || self.presenting {
            return None;
        }
        let t = flow_tokens(cx);
        Some(
            h_flex()
                .absolute()
                .top(px(6.))
                .left_0()
                .w_full()
                .justify_center()
                .child(
                    div()
                        .w(px(36.))
                        .h(px(3.))
                        .rounded_full()
                        .bg(t.muted.opacity(0.45)),
                )
                .into_any_element(),
        )
    }
    pub(super) fn focus_exit(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.focus || self.presenting {
            return None;
        }
        let t = flow_tokens(cx);
        let ink = active_ink(&t);
        Some(
            h_flex()
                .id("exit-focus")
                .absolute()
                .top(px(16.))
                .right(px(16.))
                .occlude()
                .role(Role::Button)
                .aria_label("Exit focus mode · F or Esc")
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
                .hover(move |el| el.bg(t.button_hover))
                .focus_visible(move |el| el.border_color(t.fg_strong))
                .tooltip(move |w, cx| Tooltip::new("Exit focus mode · F or Esc").build(w, cx))
                .child(Icon::new(IconName::Minimize2).size(px(13.)).text_color(ink))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg_strong)
                        .child("Exit focus"),
                )
                .child(div().text_size(px(10.)).text_color(t.muted).child("Esc"))
                .on_click(cx.listener(|s, _, w, cx| s.set_focus(false, Some(w), cx)))
                .into_any_element(),
        )
    }
}
