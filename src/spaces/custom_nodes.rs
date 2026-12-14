//! Custom Nodes Space: recreates React Flow's Custom Node & Turbo Flow
//! examples with bespoke GPUI node renderers (color picker swatch, oscillator
//! synth node, live metric card, and dual-output router).

use std::cell::Cell;
use std::rc::Rc;

use gpui_flow::{BackgroundPattern, EdgeType, FlowEdge, FlowNode, HandlePosition};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div, px, rgb,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    FlowSpaceCore, SRC_B, SRC_R, STANDARD_KEYS, TGT_L, TGT_T, build_nodes, node_display_label, tb,
};

pub const ID: &str = "custom-nodes";

const SWATCH_PALETTE: &[(&str, u32)] = &[
    ("Emerald", ACCENT_EMERALD),
    ("Electric Blue", ACCENT_BLUE),
    ("Violet", ACCENT_VIOLET),
    ("Amber", ACCENT_AMBER),
    ("Rose", ACCENT_ROSE),
    ("Cyan", ACCENT_CYAN),
];

pub struct CustomNodesSpace {
    core: FlowSpaceCore,
    swatch_index: Rc<Cell<usize>>,
}

impl CustomNodesSpace {
    fn initial_graph(swatch_color: u32) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut nodes = build_nodes(&[
            (
                "color-picker",
                40.,
                150.,
                205.,
                92.,
                "Color Selector",
                "color_selector",
                &[SRC_R],
            ),
            (
                "oscillator",
                320.,
                40.,
                210.,
                108.,
                "Oscillator 440Hz",
                "synth",
                &[TGT_L, SRC_R],
            ),
            (
                "turbo-router",
                320.,
                220.,
                215.,
                92.,
                "Turbo Pipeline",
                "turbo",
                &[TGT_L, SRC_R, SRC_B],
            ),
            (
                "metric-out",
                620.,
                90.,
                215.,
                98.,
                "Telemetry Monitor",
                "metrics",
                &[TGT_L],
            ),
            (
                "preview-out",
                620.,
                260.,
                200.,
                86.,
                "Theme Preview",
                "preview",
                &[TGT_L, TGT_T],
            ),
        ]);
        nodes[1] = nodes[1].clone().drag_handle_height(30.0);

        let edges = vec![
            FlowEdge::new("e-color-osc", "color-picker", "oscillator")
                .color(swatch_color)
                .stroke_width(2.5)
                .animated(true)
                .label("theme"),
            FlowEdge::new("e-color-turbo", "color-picker", "turbo-router")
                .color(swatch_color)
                .stroke_width(2.5)
                .animated(true)
                .label("accent"),
            FlowEdge::new("e-osc-metric", "oscillator", "metric-out")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 12.0,
                    offset: 20.0,
                })
                .color(ACCENT_CYAN)
                .stroke_width(2.0)
                .animated(true)
                .label("signal"),
            FlowEdge::new("e-turbo-metric", "turbo-router", "metric-out")
                .color(ACCENT_VIOLET)
                .stroke_width(2.0),
            FlowEdge::new("e-turbo-preview", "turbo-router", "preview-out")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .color(swatch_color)
                .stroke_width(2.5)
                .label("render"),
        ];
        (nodes, edges)
    }

    fn cycle_swatch(&mut self, cx: &mut Context<Self>) {
        let next = (self.swatch_index.get() + 1) % SWATCH_PALETTE.len();
        self.swatch_index.set(next);
        let (_, color) = SWATCH_PALETTE[next];
        self.core.state.update(cx, |state, cx| {
            for edge in &mut state.edges {
                if matches!(
                    edge.id.as_ref(),
                    "e-color-osc" | "e-color-turbo" | "e-turbo-preview"
                ) {
                    edge.color = Some(color);
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.swatch_index.set(0);
        let (nodes, edges) = Self::initial_graph(SWATCH_PALETTE[0].1);
        self.core.reset_graph(nodes, edges, true, cx);
        cx.notify();
    }
}

fn title_el(node: &FlowNode, tokens: &Tokens) -> AnyElement {
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(tokens.fg_strong)
        .child(node_display_label(node))
        .into_any_element()
}

fn header_tag(text: &'static str, color: u32) -> AnyElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(text)
        .into_any_element()
}

impl EventEmitter<DashboardEvent> for CustomNodesSpace {}

impl Focusable for CustomNodesSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for CustomNodesSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let swatch_name = SWATCH_PALETTE[self.swatch_index.get()].0;
        let detail = format!(
            "Active swatch: {swatch_name}. Click 'Cycle Accent' in the toolbar to update custom nodes & edges live."
        );
        self.core
            .render_canvas(Self::ID, "Custom Node Renderers", &detail, |_, _| None, cx)
    }
}

impl Dashboard for CustomNodesSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Custom Nodes";
    const DESCRIPTION: &'static str = "Custom GPUI node renderers inspired by React Flow's Color Selector and Turbo Flow examples";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Demonstrates rich custom GPUI elements rendered inside flow nodes with live accent updates and multi-port handles.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let swatch_index = Rc::new(Cell::new(0usize));
        let (nodes, edges) = Self::initial_graph(SWATCH_PALETTE[0].1);
        let sw_picker = swatch_index.clone();
        let sw_preview = swatch_index.clone();

        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |graph, _| {
                graph
                    .bg_pattern(BackgroundPattern::Cross)
                    .node_renderer("color_selector", move |node, _w, cx| {
                        let tokens = Tokens::current(cx);
                        let idx = sw_picker.get();
                        let (name, color) = SWATCH_PALETTE[idx];
                        v_flex()
                            .gap_2()
                            .w(px(180.0))
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(tokens.fg_strong)
                                            .child(node_display_label(node)),
                                    )
                                    .child(div().size(px(14.0)).rounded_full().bg(rgb(color))),
                            )
                            .child(h_flex().gap_1().children(
                                SWATCH_PALETTE.iter().enumerate().map(|(i, (_, c))| {
                                    let mut dot = div().size(px(16.0)).rounded(px(4.0)).bg(rgb(*c));
                                    if i == idx {
                                        dot = dot.border_2().border_color(tokens.fg_strong);
                                    }
                                    dot
                                }),
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(tokens.muted)
                                    .child(format!("{name}  #{color:06x}")),
                            )
                            .into_any_element()
                    })
                    .node_renderer("synth", |node, _w, cx| {
                        let tokens = Tokens::current(cx);
                        v_flex()
                            .gap_1()
                            .w(px(185.0))
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(tokens.surface)
                                    .border_1()
                                    .border_color(tokens.line)
                                    .child(header_tag("⋮⋮ DRAG HANDLE", ACCENT_CYAN))
                                    .child(div().text_xs().text_color(tokens.muted).child("OSC")),
                            )
                            .child(title_el(node, &tokens))
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .pt_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(tokens.muted)
                                            .child("Wave: Sine"),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.0))
                                            .bg(tokens.select)
                                            .text_xs()
                                            .text_color(rgb(ACCENT_CYAN))
                                            .child("GAIN 0.8"),
                                    ),
                            )
                            .into_any_element()
                    })
                    .node_renderer("turbo", |node, _w, cx| {
                        let tokens = Tokens::current(cx);
                        v_flex()
                            .gap_1()
                            .w(px(190.0))
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(header_tag("TURBO NODE", ACCENT_VIOLET))
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.0))
                                            .bg(rgb(ACCENT_VIOLET))
                                            .text_xs()
                                            .text_color(rgb(0xffffff))
                                            .child("v2.4"),
                                    ),
                            )
                            .child(title_el(node, &tokens))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(tokens.muted)
                                    .child("cargo build --release"),
                            )
                            .into_any_element()
                    })
                    .node_renderer("metrics", |node, _w, cx| {
                        let tokens = Tokens::current(cx);
                        v_flex()
                            .gap_1()
                            .w(px(190.0))
                            .child(header_tag("LIVE TELEMETRY", ACCENT_EMERALD))
                            .child(title_el(node, &tokens))
                            .child(
                                h_flex()
                                    .gap_3()
                                    .pt_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(ACCENT_EMERALD))
                                            .child("120 FPS"),
                                    )
                                    .child(
                                        div().text_xs().text_color(tokens.muted).child("0.4 ms"),
                                    ),
                            )
                            .into_any_element()
                    })
                    .node_renderer("preview", move |node, _w, cx| {
                        let tokens = Tokens::current(cx);
                        let (name, color) = SWATCH_PALETTE[sw_preview.get()];
                        v_flex()
                            .gap_1()
                            .w(px(175.0))
                            .child(header_tag("PREVIEW OUTPUT", color))
                            .child(title_el(node, &tokens))
                            .child(
                                div()
                                    .mt_1()
                                    .h(px(8.0))
                                    .w_full()
                                    .rounded(px(4.0))
                                    .bg(rgb(color)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(tokens.muted)
                                    .child(format!("Synced: {name}")),
                            )
                            .into_any_element()
                    })
            },
            cx,
        );
        Self { core, swatch_index }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        Some(
            h_flex()
                .gap_1()
                .child(tb(
                    "custom-nodes-swatch",
                    IconName::Palette,
                    "Cycle Accent",
                    "Cycle accent color swatch",
                    false,
                    Self::cycle_swatch,
                    cx,
                ))
                .child(tb(
                    "custom-nodes-flip-handles",
                    IconName::GitBranch,
                    "Flip Handles",
                    "Dynamically reposition Turbo Pipeline handles (Left/Right <-> Top/Bottom)",
                    false,
                    |this, cx| {
                        this.core.state.update(cx, |state, cx| {
                            if let Some(node) = state.get_node_mut(&"turbo-router".into()) {
                                for handle in &mut node.handles {
                                    handle.position = match handle.position {
                                        HandlePosition::Left => HandlePosition::Top,
                                        HandlePosition::Top => HandlePosition::Right,
                                        HandlePosition::Right => HandlePosition::Bottom,
                                        HandlePosition::Bottom => HandlePosition::Left,
                                    };
                                }
                            }
                            cx.notify();
                        });
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "custom-nodes-reset",
                    IconName::RotateCcw,
                    "Reset",
                    "Reset custom nodes graph",
                    false,
                    Self::reset,
                    cx,
                ))
                .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        self.core.status(cx)
    }

    fn keys(&self) -> &'static [KeyHelp] {
        STANDARD_KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.reset(cx);
    }
}
