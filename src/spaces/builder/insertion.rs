use super::*;
use drop::Target;
use gpui_kit::{Animation, AnimationExt as _, KeyDownEvent};
use std::time::Duration;

pub(super) struct Chooser {
    point: FlowPoint,
    target: Target,
    choices: Vec<PaletteTemplate>,
    query: String,
    index: usize,
}

fn fade_in(el: gpui_kit::Div, id: &'static str, ms: u64, peak: f32, reduced: bool) -> AnyElement {
    if reduced {
        return el.opacity(peak).into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(ms)).with_easing(|t| 1. - (1. - t).powi(3)),
        move |el, t| el.opacity(t * peak),
    )
    .into_any_element()
}

impl Chooser {
    fn matches(&self) -> Vec<PaletteTemplate> {
        self.choices
            .iter()
            .copied()
            .filter(|t| t.title().to_lowercase().contains(&self.query))
            .collect()
    }
}

impl BuilderSpace {
    pub(super) fn pointer_target(&self, window: &Window, cx: &App) -> Option<(FlowPoint, Target)> {
        let origin = self.core.flow.read(cx).canvas_origin();
        let mouse = window.mouse_position();
        let (x, y) = (f32::from(mouse.x) - origin.0, f32::from(mouse.y) - origin.1);
        let state = self.core.state.read(cx);
        let (w, h) = state.canvas_size()?;
        if x < 0. || y < 0. || x > w || y > h {
            return None;
        }
        let wire = if window.modifiers().alt {
            None
        } else {
            gpui_flow::edges::hit_test_edges(state, x, y, 12.)
        };
        Some((
            state.viewport.screen_to_flow(x, y),
            wire.map_or(Target::Canvas, Target::Wire),
        ))
    }

    pub(super) fn insert(
        &mut self,
        tpl: PaletteTemplate,
        point: FlowPoint,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chooser = None;
        let plan = drop::plan(
            self.core.state.read(cx),
            tpl,
            point,
            &target,
            self.next_id,
            !window.modifiers().alt,
        );
        if let Some(plan) = plan {
            self.toast_message = match target {
                Target::Wire(_) => format!("Inserted {} on wire", plan.node.label),
                _ if !plan.edges.is_empty() => format!("Connected {}", plan.node.label),
                _ => format!("Added {}", plan.node.label),
            }
            .into();
            self.core.state.update(cx, |s, cx| {
                plan.commit(s);
                cx.notify();
            });
            self.next_id += 1;
            self.recent = tpl;
            self.core.flow.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.toast_message = if self.core.state.read(cx).interactive {
                "Choose a template with compatible ports."
            } else {
                "Unlock the canvas to add nodes."
            }
            .into();
        }
        cx.notify();
    }

    pub(super) fn open_chooser(
        &mut self,
        point: FlowPoint,
        target: Target,
        cx: &mut Context<Self>,
    ) {
        let choices: Vec<_> = PaletteTemplate::ALL
            .iter()
            .copied()
            .filter(|t| {
                drop::plan(
                    self.core.state.read(cx),
                    *t,
                    point,
                    &target,
                    self.next_id,
                    true,
                )
                .is_some()
            })
            .collect();
        if choices.is_empty() {
            self.toast_message = "No compatible nodes available.".into();
        } else {
            let index = choices.iter().position(|t| *t == self.recent).unwrap_or(0);
            self.chooser = Some(Chooser {
                point,
                target,
                choices,
                index,
                query: String::new(),
            });
        }
        cx.notify();
    }

    fn choose(&mut self, tpl: PaletteTemplate, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.chooser.take() {
            self.insert(tpl, menu.point, menu.target, window, cx);
        }
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        if mods.platform || mods.control || mods.alt {
            return;
        }
        let key = event.keystroke.key.as_str();
        if let Some(menu) = &mut self.chooser {
            let choices = menu.matches();
            let len = choices.len().max(1);
            match key {
                "escape" => self.chooser = None,
                "up" => menu.index = (menu.index + len - 1) % len,
                "down" | "tab" => menu.index = (menu.index + 1) % len,
                "enter" => {
                    if let Some(&tpl) = choices.get(menu.index) {
                        self.choose(tpl, window, cx);
                    }
                }
                "backspace" => {
                    menu.query.pop();
                    menu.index = 0;
                }
                "space" if menu.query.len() < 24 => {
                    menu.query.push(' ');
                    menu.index = 0;
                }
                k if menu.query.len() < 24
                    && k.len() == 1
                    && k.as_bytes()[0].is_ascii_alphanumeric() =>
                {
                    menu.query.push_str(&k.to_lowercase());
                    menu.index = 0;
                }
                _ => {}
            }
        } else {
            let s = self.core.state.read(cx);
            if !s.interactive
                || s.drag_state.is_some()
                || s.connecting.is_some()
                || s.context_menu.is_some()
            {
                return;
            }
            match key {
                "n" => self.open_chooser(drop::center(s), Target::Canvas, cx),
                "i" => {
                    let Some(edge) = s.edges.iter().find(|e| e.selected && !e.hidden) else {
                        return;
                    };
                    let Some((x, y)) = gpui_flow::edges::compute_edge_label_position(s, edge)
                    else {
                        return;
                    };
                    self.open_chooser(
                        s.viewport.screen_to_flow(x, y),
                        Target::Wire(edge.id.clone()),
                        cx,
                    );
                }
                "e" => {
                    let Some(node) = s.nodes.iter().find(|n| n.selected) else {
                        return;
                    };
                    let mut ports = node
                        .handles
                        .iter()
                        .filter(|h| s.can_start_connection(&node.id, &h.id, h.handle_type));
                    let Some(port) = (if mods.shift {
                        ports.next_back()
                    } else {
                        ports
                            .find(|h| h.handle_type == HandleType::Source)
                            .or_else(|| {
                                node.handles.iter().find(|h| {
                                    s.can_start_connection(&node.id, &h.id, h.handle_type)
                                })
                            })
                    }) else {
                        return;
                    };
                    let dx = if port.handle_type == HandleType::Source {
                        node.dimensions().0 + 130.
                    } else {
                        -130.
                    };
                    let point = FlowPoint::new(
                        node.position.x + dx,
                        node.position.y + node.dimensions().1 / 2.,
                    );
                    self.open_chooser(
                        point,
                        Target::Port(ConnectionDrop {
                            from_node: node.id.clone(),
                            from_handle: port.id.clone(),
                            from_type: port.handle_type,
                            flow_position: point,
                        }),
                        cx,
                    );
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn render_chooser(
        &self,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.chooser.as_ref()?;
        let state = self.core.state.read(cx);
        let (x, y) = state.viewport.flow_to_screen(menu.point);
        let (w, h) = state.canvas_size()?;
        let choices = menu.matches();
        let heading = match menu.target {
            Target::Canvas => "Add node",
            Target::Wire(_) => "Insert on wire",
            Target::Port(_) => "Connect to",
        };
        let popup =
            div()
                .absolute()
                .left(px(x.clamp(6., (w - 236.).max(6.))))
                .top(px(y.clamp(6., (h - 230.).max(6.))))
                .child(
                    v_flex()
                        .id("builder-chooser")
                        .w(px(228.))
                        .p_2()
                        .gap_1()
                        .rounded_md()
                        .shadow_lg()
                        .bg(tokens.pane)
                        .border_1()
                        .border_color(tokens.line)
                        .text_xs()
                        .text_color(tokens.fg)
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.chooser = None;
                            cx.notify();
                        }))
                        .child(div().px_2().py_1().text_color(tokens.muted).child(format!(
                            "{heading}  ·  {}",
                            if menu.query.is_empty() {
                                "Type to filter"
                            } else {
                                &menu.query
                            }
                        )))
                        .children(choices.is_empty().then_some("No matches"))
                        .children(choices.into_iter().enumerate().map(|(i, tpl)| {
                            h_flex()
                                .id(("insert-template", i))
                                .gap_2()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(if i == menu.index {
                                    tokens.button_on
                                } else {
                                    tokens.pane
                                })
                                .hover(|s| s.bg(tokens.button_hover))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.choose(tpl, window, cx)
                                }))
                                .child(div().size(px(8.)).rounded_full().bg(rgb(tpl.accent())))
                                .child(tpl.title())
                        })),
                );
        Some(fade_in(
            popup,
            "builder-open",
            90,
            1.0,
            cx.reduce_motion() || !window.is_window_active(),
        ))
    }

    pub(super) fn render_preview(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        if !cx.has_active_drag() {
            return None;
        }
        let plan = self.preview.as_ref()?;
        let state = self.core.state.read(cx);
        let mut nodes = state.nodes.clone();
        nodes.push(plan.node.clone());
        let mut ghost = FlowState::new(nodes, plan.edges.clone());
        ghost.viewport = state.viewport;
        for e in &mut ghost.edges {
            e.color = Some(ACCENT_EMERALD);
            e.dashed = true;
            e.animated = false;
            e.particle = false;
        }
        let (x, y) = ghost.viewport.flow_to_screen(plan.node.position);
        let zoom = ghost.viewport.zoom;
        let card = div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(PALETTE_NODE_SIZE.0 * zoom))
            .h(px(PALETTE_NODE_SIZE.1 * zoom))
            .rounded_md()
            .overflow_hidden()
            .bg(crate::flow_space::flow_tokens(cx).pane)
            .border_2()
            .border_color(rgb(ACCENT_EMERALD))
            .child(render_accent_node(
                &plan.node,
                ACCENT_EMERALD,
                "INSERT",
                None,
                cx,
            ));
        let layer = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(
                gpui_kit::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        gpui_flow::edges::paint_edges(
                            &ghost,
                            (bounds.origin.x.into(), bounds.origin.y.into()),
                            0.,
                            window,
                        );
                    },
                )
                .size_full(),
            )
            .child(card);
        Some(fade_in(
            layer,
            "builder-insert",
            80,
            0.75,
            cx.reduce_motion() || !window.is_window_active(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooser_filters_templates_case_insensitively() {
        let mut chooser = Chooser {
            point: FlowPoint::new(0.0, 0.0),
            target: Target::Canvas,
            choices: PaletteTemplate::ALL.to_vec(),
            query: String::new(),
            index: 0,
        };
        assert_eq!(chooser.matches().len(), PaletteTemplate::ALL.len());
        let first_title = PaletteTemplate::ALL[0].title().to_lowercase();
        chooser.query = first_title.clone();
        let matched = chooser.matches();
        assert!(!matched.is_empty());
        assert!(
            matched
                .iter()
                .all(|t| t.title().to_lowercase().contains(&first_title))
        );
        chooser.query = "nonexistent-template-xyz".into();
        assert!(chooser.matches().is_empty());
    }
}
