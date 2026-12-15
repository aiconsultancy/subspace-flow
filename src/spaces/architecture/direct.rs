use super::*;
use gpui_flow::{EdgeType, FlowEdge, MarkerType};

pub(super) fn extend_flow(state: &mut FlowState) -> Option<SharedString> {
    let source = state.nodes.iter().find(|n| n.selected)?;
    let (w, h) = source.dimensions();
    let id = state.unique_id("shape");
    let mut next = card(&id, "", kind(source)).size(w, h);
    next.fill_color = source.fill_color;
    next.stroke_color = source.stroke_color;
    let mut link = FlowEdge::new(state.unique_id("link"), source.id.clone(), id.clone());
    link.floating = true;
    link.sketch = source.sketch;
    link.edge_type = EdgeType::Straight;
    link.marker_end = MarkerType::ArrowClosed;
    insert(state, next);
    state.edges.push(link);
    Some(id)
}
use subspace_framework::dashboard::action::{self, Intent};

impl Architecture {
    pub(super) fn load_sample(&mut self, cx: &mut Context<Self>) {
        self.request += 1;
        self.tool = "select";
        self.drag = None;
        self.pending_source = Some(SAMPLE.into());
        self.replace(formats::parse(SAMPLE).unwrap(), Library::new(), false, cx);
    }

    pub(super) fn dock(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let pin = action::toolbar_button(
            "pin-tool",
            if self.keep_tool {
                IconName::Lock
            } else {
                IconName::LockOpen
            },
            "Keep drawing with the selected tool",
            (Intent::Neutral, false),
            cx,
        )
        .latched(self.keep_tool)
        .on_click(cx.listener(|s, _, w, cx| {
            s.keep_tool = !s.keep_tool;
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
                    .bg(t.surface)
                    .rounded_xl()
                    .border_1()
                    .border_color(t.line)
                    .shadow_md()
                    .p_1()
                    .gap_1()
                    .children(self.tools(cx))
                    .child(div().w(px(1.)).h(px(24.)).bg(t.line))
                    .child(pin),
            )
            .into_any_element()
    }

    pub(super) fn welcome(&self, cx: &mut Context<Self>) -> AnyElement {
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
                    .child("R for a box, P for a pencil, or T to start typing."),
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
                        |s, _, cx| s.open(false, cx),
                    )),
            )
            .into_any_element()
    }

    pub(super) fn begin_label(&mut self, id: SharedString, w: &mut Window, cx: &mut Context<Self>) {
        let st = self.core.state.read(cx);
        let Some(n) = self.draft_text.as_ref().or_else(|| st.get_node(&id)) else {
            return;
        };
        if !st.interactive || !n.stroke_points.is_empty() {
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
        let st = self.core.state.read(cx);
        let Some(edge) = st
            .edges
            .iter()
            .find(|e| e.id == id && e.selected && !e.hidden)
        else {
            return;
        };
        if !st.interactive {
            return;
        }
        let name = edge.label.as_deref().unwrap_or_default().to_owned();
        self.start_editor(LabelTarget::Edge(id), name, w, cx);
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

    pub(super) fn commit_label(&mut self, value: SharedString, cx: &mut Context<Self>) {
        let Some(target) = self.editing.take() else {
            return;
        };
        let id = match target {
            LabelTarget::Node(id) => id,
            LabelTarget::Edge(id) => {
                self.edit(cx, |st| {
                    crate::inspector::edit_edge(st, &id, |e| {
                        e.label = (!value.trim().is_empty()).then_some(value)
                    });
                });
                return;
            }
        };
        if let Some(mut draft) = self.draft_text.take() {
            if !value.trim().is_empty() {
                draft.label = value;
                self.edit(cx, |st| place(st, draft));
            }
            cx.notify();
            return;
        }
        self.edit(cx, |st| {
            let Some(n) = st.get_node(&id) else { return };
            let mut label = value.to_string();
            if let Some((_, tail)) = n.label.split_once('\n') {
                label.push('\n');
                label.push_str(tail);
            }
            if n.label.as_ref() != label {
                st.push_undo();
                st.set_node_label(&id, label);
            }
        });
    }

    pub(super) fn inline_editor(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.core.state.read(cx);
        let (x, y, width) = match self.editing.as_ref()? {
            LabelTarget::Node(id) => {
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
            LabelTarget::Edge(id) => {
                let e = s.edges.iter().find(|e| e.id == *id)?;
                let (x, y) = gpui_flow::edges::compute_edge_label_position(s, e)?;
                (x, y, 200.)
            }
        };
        let (cw, ch) = s.canvas_size()?;
        let width = width.clamp(160., 380.).min(cw);
        let left = (x - width / 2.).clamp(0., (cw - width).max(0.));
        let top = (y - 17.).clamp(0., (ch - 34.).max(0.));
        Some(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .occlude()
                .shadow_md()
                .bg(flow_tokens(cx).surface)
                .rounded_md()
                .on_mouse_down_out(
                    cx.listener(|s, _, _, cx| s.commit_label(s.inline.read(cx).value(), cx)),
                )
                .child(Input::new(&self.inline))
                .into_any_element(),
        )
    }

    pub(super) fn selection_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
        let editable = n.stroke_points.is_empty();
        let colors = !kind(n).starts_with("icon:");
        let id = n.id.clone();
        let (left, top, right, bottom) = state.visible_nodes_bounds(true)?;
        let (x, y) = state.viewport.flow_to_screen(FlowPoint::new(left, top));
        let (w, h) = (right - left, bottom - top);
        let z = state.viewport.zoom;
        let (cw, ch) = state.canvas_size()?;
        if x + w * z < 0. || x > cw || y + h * z < 0. || y > ch {
            return None;
        }
        let extend =
            !multiple && n.parent_id.is_none() && formats::simple(kind(n)) && kind(n) != "text";
        let width = if multiple {
            338.
        } else if extend || frame {
            252.
        } else if editable {
            218.
        } else {
            184.
        };
        let left = (x + (w * z - width) / 2.).clamp(8., (cw - width - 12.).max(8.));
        let top = if y > 126. {
            y - 50.
        } else {
            (y + h * z + 12.).min(ch - 48.)
        };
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
        if !multiple && editable {
            bar = bar.child(
                action::toolbar_button(
                    "rename",
                    IconName::TextCursorInput,
                    "Edit label · Enter",
                    (Intent::Neutral, false),
                    cx,
                )
                .on_click(cx.listener(move |s, _, w, cx| s.begin_label(id.clone(), w, cx))),
            );
        }
        if extend {
            bar = bar.child(
                action::toolbar_button(
                    "next-shape",
                    IconName::Plus,
                    "Add a connected shape to the right",
                    (Intent::Neutral, false),
                    cx,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    let mut next = None;
                    s.edit(cx, |state| next = extend_flow(state));
                    if let Some(id) = next {
                        s.begin_label(id, w, cx);
                    }
                })),
            );
        }
        if multiple || frame {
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
        if colors {
            for (label, color) in [
                ("Sky", 0xbad9ff),
                ("Mint", 0xa6e8d0),
                ("Honey", 0xffdf8c),
                ("Coral", 0xffb9ac),
                ("Lilac", 0xd8c2ff),
            ] {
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
                        .cursor_pointer()
                        .hover(|el| el.border_color(t.fg_strong))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.edit(cx, |st| {
                                st.push_undo();
                                for n in st
                                    .nodes
                                    .iter_mut()
                                    .filter(|n| n.selected && !kind(n).starts_with("icon:"))
                                {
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
        }
        Some(
            bar.child(tb(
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
}
