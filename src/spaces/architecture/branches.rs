use super::*;
use direct::{Direction, source_node};
use gpui_kit::component::tooltip::Tooltip;
use tools::{LinkDrop, target_drop};

pub(super) struct Branch {
    source: SharedString,
    direction: Direction,
    start: Point<Pixels>,
    pointer: Option<FlowPoint>,
}

impl Architecture {
    pub(super) fn cancel_stale_branch(&mut self, cx: &App) {
        if let Some(branch) = &self.branch
            && source_node(self.core.state.read(cx)).is_none_or(|n| n.id != branch.source)
        {
            self.branch = None;
        }
    }

    fn finish_branch(&mut self, event: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some(branch) = self.branch.take() else {
            return;
        };
        cx.stop_propagation();
        cx.notify();
        let state = self.core.state.read(cx);
        if source_node(state).is_none_or(|n| n.id != branch.source) {
            return;
        }
        let delta = event.position - branch.start;
        if delta.x.as_f32().hypot(delta.y.as_f32()) < 6. {
            self.add_step(branch.direction, w, cx);
        } else if let LinkDrop::Attached(link) =
            target_drop(state, branch.source, self.point(event.position, cx))
        {
            self.edit(cx, |s| tools::connect(s, link, true));
        }
    }

    pub(super) fn branch_controls(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.core.state.read(cx);
        let n = source_node(state).filter(|n| !n.locked)?;
        let (cw, ch) = state.canvas_size()?;
        let view = state.viewport;
        let (x, y) = view.flow_to_screen(n.position);
        let (w, h) = n.dimensions();
        let (w, h) = (w * view.zoom, h * view.zoom);
        let t = flow_tokens(cx);
        let mut layer = div().absolute().inset_0();
        if let Some(branch) = &self.branch {
            if let Some(pointer) = branch.pointer {
                let start = self.point(branch.start, cx);
                layer = layer
                    .occlude()
                    .cursor(CursorStyle::Crosshair)
                    .child(self.preview(start, pointer, cx))
                    .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                        let p = s.point(e.position, cx);
                        if let Some(b) = &mut s.branch {
                            b.pointer = Some(p);
                        }
                        cx.notify();
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_branch))
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.branch = None;
                            cx.notify();
                        }),
                    );
                if let LinkDrop::Attached(link) = target_drop(state, n.id.clone(), pointer)
                    && let Some(target) = state.get_node(&link.target)
                {
                    let (tx, ty) = view.flow_to_screen(target.position);
                    let (tw, th) = target.dimensions();
                    layer = layer.child(
                        div()
                            .absolute()
                            .left(px(tx - 4.))
                            .top(px(ty - 4.))
                            .w(px(tw * view.zoom + 8.))
                            .h(px(th * view.zoom + 8.))
                            .border_2()
                            .rounded_md()
                            .border_color(t.accent),
                    );
                }
                return Some(layer.into_any_element());
            }
            let (mx, my) = view.flow_to_screen(self.point(branch.start, cx));
            let direction = branch.direction;
            let mut menu = v_flex()
                .absolute()
                .left(px((mx + 10.).clamp(6., (cw - 155.).max(6.))))
                .top(px((my - 18.).clamp(6., (ch - 170.).max(6.))))
                .id("branch-shapes")
                .occlude()
                .rounded_lg()
                .shadow_md()
                .border_1()
                .border_color(t.line)
                .bg(t.surface)
                .p_1()
                .w(px(144.))
                .gap_1()
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.branch = None;
                    cx.notify();
                }));
            for &(shape, label) in formats::BASIC.iter().filter(|(k, _)| *k != "text") {
                menu = menu.child(Self::button(shape, label, false, cx, move |s, w, cx| {
                    s.branch = None;
                    s.add_shape(direction, Some(shape), w, cx);
                }));
            }
            return Some(menu.into_any_element());
        }
        let attached: Vec<_> = state
            .get_connected_edges(&n.id)
            .into_iter()
            .filter(|e| !e.hidden)
            .filter_map(|e| {
                let (a, _, b, _) = gpui_flow::edges::edge_endpoints(state, e)?;
                Some(if e.source == n.id { a } else { b })
            })
            .collect();
        for (direction, label, arrow, mut mid_x, mut mid_y) in [
            (Direction::Left, "Add left", "←", x - 22., y + h / 2.),
            (Direction::Right, "Add right", "→", x + w + 22., y + h / 2.),
            (Direction::Up, "Add above", "↑", x + w / 2., y - 22.),
            (Direction::Down, "Add below", "↓", x + w / 2., y + h + 22.),
        ] {
            // Leave a connected side's centre clear so the arrowhead remains visible.
            if attached
                .iter()
                .any(|(ax, ay)| (ax - mid_x).hypot(ay - mid_y) < 30.)
            {
                match direction {
                    Direction::Left | Direction::Right => mid_y -= 28.,
                    Direction::Up | Direction::Down => mid_x += 28.,
                }
            }
            if mid_x < 12. || mid_x > cw - 12. || mid_y < 12. || mid_y > ch - 12. {
                continue;
            }
            let source = n.id.clone();
            let press =
                move |s: &mut Self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>| {
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                    s.branch = Some(Branch {
                        source: source.clone(),
                        direction,
                        start: e.position,
                        pointer: (e.button == MouseButton::Left).then(|| s.point(e.position, cx)),
                    });
                    cx.stop_propagation();
                    cx.notify();
                };
            layer = layer.child(
                div()
                    .absolute()
                    .left(px(mid_x - 12.))
                    .top(px(mid_y - 12.))
                    .size(px(24.))
                    .id(label)
                    .role(Role::Button)
                    .aria_label(label)
                    .occlude()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .shadow_sm()
                    .border_1()
                    .border_color(t.line)
                    .bg(t.surface)
                    .text_color(t.fg_strong)
                    .text_size(px(16.))
                    .child(arrow)
                    .tooltip(move |w, cx| {
                        Tooltip::new(format!(
                            "{label} · Drag to connect · Right-click for shapes"
                        ))
                        .build(w, cx)
                    })
                    .hover(|el| el.bg(t.button_on).border_color(t.accent))
                    .on_mouse_down(MouseButton::Left, cx.listener(press.clone()))
                    .on_mouse_down(MouseButton::Right, cx.listener(press))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_branch))
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(move |s, e, win, cx| {
                            if s.branch
                                .as_ref()
                                .is_some_and(|b| b.direction == direction && b.pointer.is_some())
                            {
                                s.finish_branch(e, win, cx);
                            }
                        }),
                    ),
            );
        }
        Some(layer.into_any_element())
    }
}
