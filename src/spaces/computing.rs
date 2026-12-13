//! Computing Flows Space: recreates React Flow's "Computing Flows" example with
//! live reactive value propagation across RGB channel inputs, mixer & contrast
//! transform nodes, dynamic edge labels, and real-time color swatch outputs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, MarkerType, Minimap, Viewport,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Task, Window, div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING,
    DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context, flow_status,
    info_banner, sync_flow_theme,
};

pub const ID: &str = "computing";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_ancestors_are_evaluated_once_in_a_deep_diamond_graph() {
        let mut nodes = vec![FlowNode::new("input", 0.0, 0.0).node_type("chan_r")];
        let mut edges = Vec::new();
        let mut previous = vec!["input".to_string()];
        for layer in 0..60 {
            let current: Vec<_> = (0..2).map(|slot| format!("mix-{layer}-{slot}")).collect();
            for id in &current {
                nodes.push(FlowNode::new(id.clone(), 0.0, 0.0).node_type("mixer"));
                for source in &previous {
                    edges.push(FlowEdge::new(
                        format!("{source}-{id}"),
                        source.clone(),
                        id.clone(),
                    ));
                }
            }
            previous = current;
        }
        let values = evaluate_colors(
            &nodes,
            &edges,
            RgbChannels {
                r: 1,
                g: 0,
                b: 0,
                phase: 0.0,
            },
        );
        assert_eq!(values.len(), 121);
        assert_eq!(values["mix-59-0"].unwrap().hex_u32(), 0xff0000);
        assert_eq!(values["mix-59-1"].unwrap().hex_u32(), 0xff0000);
    }

    #[test]
    fn edge_labels_follow_topology_changes_without_channel_updates() {
        let channels = RgbChannels::initial();
        let (nodes, edges) = ComputingSpace::build_graph(channels);
        let mut state = FlowState::new(nodes, edges);
        let refresh = |state: &mut FlowState| {
            let values = evaluate_colors(&state.nodes, &state.edges, channels);
            update_computed_edges(state, &values);
        };
        refresh(&mut state);
        state.edges.retain(|edge| edge.source.as_ref() != "in-r");
        refresh(&mut state);
        assert_eq!(
            state
                .edges
                .iter()
                .find(|edge| edge.id.as_ref() == "e-mix-primary")
                .unwrap()
                .label
                .as_deref(),
            Some("#0082F6")
        );
        let edge = state
            .edges
            .iter_mut()
            .find(|edge| edge.id.as_ref() == "e-mix-primary")
            .unwrap();
        edge.source = "in-r".into();
        refresh(&mut state);
        assert_eq!(
            state
                .edges
                .iter()
                .find(|edge| edge.id.as_ref() == "e-mix-primary")
                .unwrap()
                .label
                .as_deref(),
            Some("#3B0000")
        );
    }

    #[test]
    fn computing_follows_disconnections_and_reconnected_sources() {
        let channels = RgbChannels::initial();
        let (nodes, mut edges) = ComputingSpace::build_graph(channels);
        assert_eq!(
            evaluate_color("out-primary", &nodes, &edges, channels)
                .unwrap()
                .hex_u32(),
            0x3b82f6
        );
        edges.retain(|edge| edge.source.as_ref() != "in-r");
        assert_eq!(
            evaluate_color("out-primary", &nodes, &edges, channels)
                .unwrap()
                .hex_u32(),
            0x0082f6
        );
        edges.retain(|edge| edge.target.as_ref() != "out-primary");
        assert!(evaluate_color("out-primary", &nodes, &edges, channels).is_none());
        edges.push(FlowEdge::new("rewired", "in-r", "out-primary"));
        assert_eq!(
            evaluate_color("out-primary", &nodes, &edges, channels)
                .unwrap()
                .hex_u32(),
            0x3b0000
        );
        edges.push(FlowEdge::new("cycle", "mixer", "mixer"));
        assert_eq!(
            evaluate_color("mixer", &nodes, &edges, channels)
                .unwrap()
                .hex_u32(),
            0x0082f6
        );
    }
}

#[derive(Clone, Copy, Debug)]
struct RgbChannels {
    r: u8,
    g: u8,
    b: u8,
    phase: f32,
}

impl RgbChannels {
    fn initial() -> Self {
        Self {
            r: 59,
            g: 130,
            b: 246,
            phase: 0.0,
        }
    }

    fn hex_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    fn hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    fn complement(self) -> Self {
        Self {
            r: 255 - self.r,
            g: 255 - self.g,
            b: 255 - self.b,
            phase: self.phase,
        }
    }

    fn luminance_pct(self) -> u8 {
        let l = 0.2126 * (self.r as f32) + 0.7152 * (self.g as f32) + 0.0722 * (self.b as f32);
        ((l / 255.0) * 100.0).round().clamp(0.0, 100.0) as u8
    }

    fn text_on_swatch(self) -> u32 {
        if self.luminance_pct() > 54 {
            0x0f172a
        } else {
            0xffffff
        }
    }
}

fn evaluate_colors(
    nodes: &[FlowNode],
    edges: &[FlowEdge],
    channels: RgbChannels,
) -> HashMap<String, Option<RgbChannels>> {
    let indices: HashMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.clone(), index))
        .collect();
    let mut incoming = vec![Vec::new(); nodes.len()];
    for edge in edges {
        let (Some(&source), Some(&target)) = (indices.get(&edge.source), indices.get(&edge.target))
        else {
            continue;
        };
        incoming[target].push(source);
    }
    let mut status = vec![0u8; nodes.len()];
    let mut values = vec![None::<RgbChannels>; nodes.len()];
    for root in 0..nodes.len() {
        if status[root] != 0 {
            continue;
        }
        status[root] = 1;
        let mut stack = vec![(root, 0)];
        while let Some((index, next)) = stack.last_mut() {
            let index = *index;
            if *next < incoming[index].len() {
                let source = incoming[index][*next];
                *next += 1;
                if status[source] == 0 {
                    status[source] = 1;
                    stack.push((source, 0));
                }
                continue;
            }
            let node = &nodes[index];
            let mut color = RgbChannels {
                r: 0,
                g: 0,
                b: 0,
                phase: channels.phase,
            };
            let value = match node.node_type.as_deref() {
                Some("chan_r") => {
                    color.r = channels.r;
                    Some(color)
                }
                Some("chan_g") => {
                    color.g = channels.g;
                    Some(color)
                }
                Some("chan_b") => {
                    color.b = channels.b;
                    Some(color)
                }
                Some("mixer" | "swatch_primary" | "swatch_complement") => {
                    let mut connected = false;
                    for &source in &incoming[index] {
                        // Active ancestors are feedback edges, ignored in this evaluation.
                        let Some(input) = values[source] else {
                            continue;
                        };
                        connected = true;
                        color.r = color.r.saturating_add(input.r);
                        color.g = color.g.saturating_add(input.g);
                        color.b = color.b.saturating_add(input.b);
                    }
                    connected.then(|| {
                        if node.node_type.as_deref() == Some("swatch_complement") {
                            color.complement()
                        } else {
                            color
                        }
                    })
                }
                // Unknown custom nodes do not implement an RGB operation.
                Some(_) | None => None,
            };
            values[index] = value;
            status[index] = 2;
            stack.pop();
        }
    }
    nodes
        .iter()
        .zip(values)
        .map(|(node, value)| (node.id.to_string(), value))
        .collect()
}

#[cfg(test)]
fn evaluate_color(
    id: &str,
    nodes: &[FlowNode],
    edges: &[FlowEdge],
    channels: RgbChannels,
) -> Option<RgbChannels> {
    evaluate_colors(nodes, edges, channels)
        .get(id)
        .copied()
        .flatten()
}

fn update_computed_edges(
    state: &mut FlowState,
    values: &HashMap<String, Option<RgbChannels>>,
) -> bool {
    let mut changed = false;
    for edge in &mut state.edges {
        let (label, color) = match values.get(edge.source.as_ref()).copied().flatten() {
            Some(value) => (value.hex_string(), Some(value.hex_u32())),
            None => ("Disconnected".to_string(), None),
        };
        let label = Some(label.into());
        if edge.label != label || edge.color != color {
            edge.label = label;
            edge.color = color;
            changed = true;
        }
    }
    changed
}

fn render_computed_node(node: &FlowNode, color: Option<RgbChannels>, cx: &App) -> AnyElement {
    let Some(color) = color else {
        let tokens = Tokens::current(cx);
        return v_flex()
            .size_full()
            .p_3()
            .rounded_lg()
            .bg(tokens.pane)
            .text_color(tokens.muted)
            .child(node.label.clone())
            .child("Disconnected")
            .into_any_element();
    };
    match node.node_type.as_deref() {
        Some("mixer") => render_mixer_node(color, node.selected, cx),
        Some("swatch_complement") => {
            render_swatch_node("COMPLEMENTARY OUTPUT", color, node.selected, cx)
        }
        // This renderer is registered only for compute/output node types.
        Some(_) | None => render_swatch_node("PRIMARY OUTPUT", color, node.selected, cx),
    }
}

pub struct ComputingSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    channels: Rc<RefCell<RgbChannels>>,
    values: Rc<RefCell<HashMap<String, Option<RgbChannels>>>>,
    animating: bool,
    anim_task: Option<Task<()>>,
}

impl ComputingSpace {
    fn build_graph(ch: RgbChannels) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = vec![
            FlowNode::new("in-r", 30.0, 40.0)
                .label("Red Channel")
                .node_type("chan_r")
                .size(195.0, 82.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("in-g", 30.0, 165.0)
                .label("Green Channel")
                .node_type("chan_g")
                .size(195.0, 82.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("in-b", 30.0, 290.0)
                .label("Blue Channel")
                .node_type("chan_b")
                .size(195.0, 82.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("mixer", 340.0, 140.0)
                .label("RGB Mixer")
                .node_type("mixer")
                .size(215.0, 128.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("out-primary", 670.0, 65.0)
                .label("Primary Swatch")
                .node_type("swatch_primary")
                .size(230.0, 122.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("out-complement", 670.0, 230.0)
                .label("Complementary Swatch")
                .node_type("swatch_complement")
                .size(230.0, 122.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
        ];

        let mix_color = ch.hex_u32();
        let comp_color = ch.complement().hex_u32();

        let edges = vec![
            FlowEdge::new("e-r-mix", "in-r", "mixer")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 14.0,
                    offset: 24.0,
                })
                .color(ACCENT_ROSE)
                .stroke_width(2.2)
                .animated(true)
                .particle(true)
                .label(format!("R = {}", ch.r))
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("e-g-mix", "in-g", "mixer")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 14.0,
                    offset: 24.0,
                })
                .color(ACCENT_EMERALD)
                .stroke_width(2.2)
                .animated(true)
                .particle(true)
                .label(format!("G = {}", ch.g))
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("e-b-mix", "in-b", "mixer")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 14.0,
                    offset: 24.0,
                })
                .color(ACCENT_BLUE)
                .stroke_width(2.2)
                .animated(true)
                .particle(true)
                .label(format!("B = {}", ch.b))
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("e-mix-primary", "mixer", "out-primary")
                .edge_type(EdgeType::Bezier { curvature: 0.3 })
                .color(mix_color)
                .stroke_width(3.0)
                .animated(true)
                .particle(true)
                .label(ch.hex_string())
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("e-mix-comp", "mixer", "out-complement")
                .edge_type(EdgeType::Bezier { curvature: 0.3 })
                .color(comp_color)
                .stroke_width(2.6)
                .animated(true)
                .particle(true)
                .label(ch.complement().hex_string())
                .marker_end(MarkerType::ArrowClosed),
        ];

        (nodes, edges)
    }

    fn propagate_to_edges(&self, cx: &mut Context<Self>) {
        let ch = *self.channels.borrow();
        self.state.update(cx, |state, cx| {
            let values = evaluate_colors(&state.nodes, &state.edges, ch);
            let changed = update_computed_edges(state, &values);
            *self.values.borrow_mut() = values;
            if changed {
                cx.notify();
            }
        });
        self.flow.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn bump_channel(&mut self, channel: char, delta: u8, cx: &mut Context<Self>) {
        {
            let mut ch = self.channels.borrow_mut();
            match channel {
                'r' => ch.r = ch.r.wrapping_add(delta),
                'g' => ch.g = ch.g.wrapping_add(delta),
                _ => ch.b = ch.b.wrapping_add(delta),
            }
        }
        self.propagate_to_edges(cx);
    }

    fn toggle_animate(&mut self, cx: &mut Context<Self>) {
        self.animating = !self.animating;
        if !self.animating {
            self.anim_task = None;
            cx.notify();
            return;
        }
        self.anim_task = Some(cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let keep_going = weak.update(cx, |this, cx| {
                    if !this.animating {
                        return false;
                    }
                    {
                        let mut ch = this.channels.borrow_mut();
                        ch.phase += 0.35;
                        ch.r = (128.0 + 115.0 * ch.phase.sin()).round().clamp(10.0, 250.0) as u8;
                        ch.g = (128.0 + 115.0 * (ch.phase + 2.1).sin())
                            .round()
                            .clamp(10.0, 250.0) as u8;
                        ch.b = (128.0 + 115.0 * (ch.phase + 4.2).sin())
                            .round()
                            .clamp(10.0, 250.0) as u8;
                    }
                    this.propagate_to_edges(cx);
                    true
                });
                match keep_going {
                    Ok(true) => {}
                    Ok(false) | Err(_) => break,
                }
            }
        }));
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.animating = false;
        self.anim_task = None;
        *self.channels.borrow_mut() = RgbChannels::initial();
        let (nodes, edges) = Self::build_graph(*self.channels.borrow());
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.set_viewport(Viewport {
                x: 80.0,
                y: 95.0,
                zoom: 0.92,
            });
            cx.notify();
        });
        cx.notify();
    }
}

fn render_channel_node(
    label: &str,
    value: u8,
    accent: u32,
    selected: bool,
    cx: &App,
) -> AnyElement {
    let tokens = Tokens::current(cx);
    let bar_w = ((value as f32) / 255.0) * 165.0;
    v_flex()
        .size_full()
        .px_3()
        .py_2()
        .gap_1p5()
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_l_4()
        .border_color(if selected {
            rgb(ACCENT_BLUE)
        } else {
            rgb(accent)
        })
        .shadow_sm()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(accent))
                        .child("INPUT CHANNEL"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(tokens.fg_strong)
                        .child(format!("{value}")),
                ),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(tokens.fg_strong)
                .child(label.to_string()),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(tokens.bg)
                .overflow_hidden()
                .child(div().h_full().w(px(bar_w)).rounded_full().bg(rgb(accent))),
        )
        .into_any_element()
}

fn render_mixer_node(ch: RgbChannels, selected: bool, cx: &App) -> AnyElement {
    let tokens = Tokens::current(cx);
    let mix = ch.hex_u32();
    v_flex()
        .size_full()
        .px_3()
        .py_2p5()
        .gap_2()
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_color(if selected {
            rgb(ACCENT_BLUE).into()
        } else {
            tokens.line
        })
        .shadow_sm()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.muted)
                        .child("COMPUTE NODE"),
                )
                .child(div().size(px(14.0)).rounded_full().bg(rgb(mix))),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(tokens.fg_strong)
                .child("RGB Color Mixer"),
        )
        .child(
            div()
                .px_2()
                .py_1()
                .rounded_md()
                .bg(tokens.bg)
                .text_xs()
                .text_color(tokens.fg)
                .child(format!("rgb({}, {}, {})", ch.r, ch.g, ch.b)),
        )
        .child(
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child(format!("Luminance: {}%", ch.luminance_pct())),
        )
        .into_any_element()
}

fn render_swatch_node(title: &str, ch: RgbChannels, selected: bool, cx: &App) -> AnyElement {
    let tokens = Tokens::current(cx);
    let swatch = ch.hex_u32();
    let fg = ch.text_on_swatch();
    v_flex()
        .size_full()
        .px_3()
        .py_2()
        .gap_2()
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_color(if selected {
            rgb(ACCENT_BLUE).into()
        } else {
            tokens.line
        })
        .shadow_sm()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.muted)
                .child(title.to_string()),
        )
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .items_center()
                .justify_center()
                .rounded_md()
                .bg(rgb(swatch))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(fg))
                        .child(ch.hex_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(fg))
                        .child(format!("Luma {}%", ch.luminance_pct())),
                ),
        )
        .into_any_element()
}

impl EventEmitter<DashboardEvent> for ComputingSpace {}

impl Focusable for ComputingSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ComputingSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let ch = self.values.borrow().get("mixer").copied().flatten();
        let banner = info_banner(
            "Computing Flows · Live Reactive Dataflow",
            &format!(
                "Mix {} · Live wires drive the outputs. Missing channels are zero; disconnected outputs show no value; feedback is ignored.",
                ch.map(|ch| ch.hex_string())
                    .unwrap_or_else(|| "disconnected".to_string())
            ),
            &tokens,
        );

        canvas_shell(
            self.flow.clone(),
            self.controls.clone(),
            self.minimap.clone(),
            Some(banner),
            &tokens,
        )
        .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
        .track_focus(&self.focus)
    }
}

impl Dashboard for ComputingSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Computing Flows";
    const DESCRIPTION: &'static str =
        "Live reactive dataflow graph propagating RGB values into computed hex swatches";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's Computing Flows example: channel inputs propagate live through a compute node into primary & complementary swatches with live edge labels.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial = RgbChannels::initial();
        let (nodes, edges) = Self::build_graph(initial);
        let channels = Rc::new(RefCell::new(initial));
        let values = Rc::new(RefCell::new(evaluate_colors(&nodes, &edges, initial)));

        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            update_computed_edges(&mut flow_state, &values.borrow());
            flow_state.min_zoom = 0.25;
            flow_state.set_viewport(Viewport {
                x: 80.0,
                y: 95.0,
                zoom: 0.92,
            });
            flow_state
        });

        let ch_r = channels.clone();
        let ch_g = channels.clone();
        let ch_b = channels.clone();
        let values_mix = values.clone();
        let values_pri = values.clone();
        let values_comp = values.clone();

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .node_renderer("chan_r", move |node, _w, cx| {
                    render_channel_node(
                        "Red Channel",
                        ch_r.borrow().r,
                        ACCENT_ROSE,
                        node.selected,
                        cx,
                    )
                })
                .node_renderer("chan_g", move |node, _w, cx| {
                    render_channel_node(
                        "Green Channel",
                        ch_g.borrow().g,
                        ACCENT_EMERALD,
                        node.selected,
                        cx,
                    )
                })
                .node_renderer("chan_b", move |node, _w, cx| {
                    render_channel_node(
                        "Blue Channel",
                        ch_b.borrow().b,
                        ACCENT_BLUE,
                        node.selected,
                        cx,
                    )
                })
                .node_renderer("mixer", move |node, _w, cx| {
                    render_computed_node(
                        node,
                        values_mix.borrow().get(node.id.as_ref()).copied().flatten(),
                        cx,
                    )
                })
                .node_renderer("swatch_primary", move |node, _w, cx| {
                    render_computed_node(
                        node,
                        values_pri.borrow().get(node.id.as_ref()).copied().flatten(),
                        cx,
                    )
                })
                .node_renderer("swatch_complement", move |node, _w, cx| {
                    render_computed_node(
                        node,
                        values_comp
                            .borrow()
                            .get(node.id.as_ref())
                            .copied()
                            .flatten(),
                        cx,
                    )
                })
        });

        let controls = cx.new(|_| {
            Controls::new(state.clone()).container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });
        let minimap = cx.new(|_| {
            Minimap::new(state.clone()).container_bounds(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });

        cx.observe(&state, |this, _, cx| this.propagate_to_edges(cx))
            .detach();

        Self {
            focus: cx.focus_handle(),
            state,
            flow,
            controls,
            minimap,
            channels,
            values,
            animating: false,
            anim_task: None,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let anim_btn = action::toolbar_button(
            "comp-anim",
            if self.animating {
                IconName::Pause
            } else {
                IconName::Play
            },
            "Animate RGB channels continuously",
            (Intent::Neutral, false),
            cx,
        )
        .label(if self.animating {
            "Pause Mix"
        } else {
            "Animate Mix"
        })
        .latched(self.animating)
        .on_click(cx.listener(|this, _, _, cx| {
            this.toggle_animate(cx);
        }));

        let r_btn = action::toolbar_button(
            "comp-r",
            IconName::Plus,
            "Increase Red channel by +40",
            (Intent::Neutral, false),
            cx,
        )
        .label("R +40")
        .on_click(cx.listener(|this, _, _, cx| {
            this.bump_channel('r', 40, cx);
        }));

        let g_btn = action::toolbar_button(
            "comp-g",
            IconName::Plus,
            "Increase Green channel by +40",
            (Intent::Neutral, false),
            cx,
        )
        .label("G +40")
        .on_click(cx.listener(|this, _, _, cx| {
            this.bump_channel('g', 40, cx);
        }));

        let b_btn = action::toolbar_button(
            "comp-b",
            IconName::Plus,
            "Increase Blue channel by +40",
            (Intent::Neutral, false),
            cx,
        )
        .label("B +40")
        .on_click(cx.listener(|this, _, _, cx| {
            this.bump_channel('b', 40, cx);
        }));

        let fit_btn = action::toolbar_button(
            "comp-fit",
            IconName::Maximize2,
            "Fit graph in view",
            (Intent::Neutral, false),
            cx,
        )
        .label("Fit View")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |s, cx| {
                s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
                cx.notify();
            });
            cx.notify();
        }));

        Some(
            h_flex()
                .gap_1()
                .child(anim_btn)
                .child(r_btn)
                .child(g_btn)
                .child(b_btn)
                .child(fit_btn)
                .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        let ch = *self.channels.borrow();
        let base = flow_status(&self.state, cx);
        Some(format!("{base} · {}", ch.hex_string()).into())
    }

    fn keys(&self) -> &'static [KeyHelp] {
        STANDARD_KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.reset(cx);
    }
}
