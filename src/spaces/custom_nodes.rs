//! Custom Nodes Space: recreates React Flow's Custom Node & Turbo Flow
//! examples with bespoke GPUI node renderers (color picker swatch, oscillator
//! synth node, live metric card, and dual-output router).

use std::cell::Cell;
use std::rc::Rc;

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, Minimap,
};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, node_display_label, sync_flow_theme,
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
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    swatch_index: Rc<Cell<usize>>,
}

impl CustomNodesSpace {
    fn initial_graph(swatch_color: u32) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = vec![
            FlowNode::new("color-picker", 40.0, 150.0)
                .label("Color Selector")
                .node_type("color_selector")
                .size(205.0, 92.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("oscillator", 320.0, 40.0)
                .label("Oscillator 440Hz")
                .node_type("synth")
                .size(210.0, 108.0)
                .drag_handle_height(30.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("turbo-router", 320.0, 220.0)
                .label("Turbo Pipeline")
                .node_type("turbo")
                .size(215.0, 92.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                    HandleDef::source(HandlePosition::Bottom),
                ]),
            FlowNode::new("metric-out", 620.0, 90.0)
                .label("Telemetry Monitor")
                .node_type("metrics")
                .size(215.0, 98.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("preview-out", 620.0, 260.0)
                .label("Theme Preview")
                .node_type("preview")
                .size(200.0, 86.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::target(HandlePosition::Top),
                ]),
        ];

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
        self.state.update(cx, |state, cx| {
            for edge in &mut state.edges {
                if edge.id.as_ref() == "e-color-osc"
                    || edge.id.as_ref() == "e-color-turbo"
                    || edge.id.as_ref() == "e-turbo-preview"
                {
                    edge.color = Some(color);
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.swatch_index.set(0);
        let (_, color) = SWATCH_PALETTE[0];
        let (nodes, edges) = Self::initial_graph(color);
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            cx.notify();
        });
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for CustomNodesSpace {}

impl Focusable for CustomNodesSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CustomNodesSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let (swatch_name, _) = SWATCH_PALETTE[self.swatch_index.get()];
        let banner = info_banner(
            "Custom Node Renderers",
            &format!(
                "Active swatch: {swatch_name}. Click 'Cycle Accent' in the toolbar to update custom nodes & edges live."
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

impl Dashboard for CustomNodesSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Custom Nodes";
    const DESCRIPTION: &'static str =
        "Custom GPUI node renderers inspired by React Flow's Color Selector and Turbo Flow examples";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Demonstrates rich custom GPUI elements rendered inside flow nodes with live accent updates and multi-port handles.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let swatch_index = Rc::new(Cell::new(0usize));
        let (_, initial_color) = SWATCH_PALETTE[0];
        let (nodes, edges) = Self::initial_graph(initial_color);

        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let swatch_for_picker = swatch_index.clone();
        let swatch_for_preview = swatch_index.clone();

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Cross)
                .node_renderer("color_selector", move |node, _w, cx| {
                    let tokens = Tokens::current(cx);
                    let idx = swatch_for_picker.get();
                    let (name, color) = SWATCH_PALETTE[idx];
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w(px(180.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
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
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .children(SWATCH_PALETTE.iter().enumerate().map(|(i, (_, c))| {
                                    let mut dot = div().size(px(16.0)).rounded(px(4.0)).bg(rgb(*c));
                                    if i == idx {
                                        dot = dot.border_2().border_color(tokens.fg_strong);
                                    }
                                    dot
                                })),
                        )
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
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w(px(185.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(tokens.surface)
                                .border_1()
                                .border_color(tokens.line)
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ACCENT_CYAN))
                                        .child("⋮⋮ DRAG HANDLE"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(tokens.muted)
                                        .child("OSC"),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(tokens.fg_strong)
                                .child(node_display_label(node)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .pt_1()
                                .child(div().text_xs().text_color(tokens.muted).child("Wave: Sine"))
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
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w(px(190.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ACCENT_VIOLET))
                                        .child("TURBO NODE"),
                                )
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
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(tokens.fg_strong)
                                .child(node_display_label(node)),
                        )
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
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w(px(190.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(ACCENT_EMERALD))
                                .child("LIVE TELEMETRY"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(tokens.fg_strong)
                                .child(node_display_label(node)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_3()
                                .pt_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(ACCENT_EMERALD))
                                        .child("120 FPS"),
                                )
                                .child(div().text_xs().text_color(tokens.muted).child("0.4 ms")),
                        )
                        .into_any_element()
                })
                .node_renderer("preview", move |node, _w, cx| {
                    let tokens = Tokens::current(cx);
                    let (name, color) = SWATCH_PALETTE[swatch_for_preview.get()];
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w(px(175.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(color))
                                .child("PREVIEW OUTPUT"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(tokens.fg_strong)
                                .child(node_display_label(node)),
                        )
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
        });

        let controls = cx.new(|_| {
            Controls::new(state.clone()).container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });
        let minimap = cx.new(|_| {
            Minimap::new(state.clone()).container_bounds(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });

        Self {
            focus: cx.focus_handle(),
            state,
            flow,
            controls,
            minimap,
            swatch_index,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let swatch_btn = action::toolbar_button(
            "custom-nodes-swatch",
            IconName::Palette,
            "Cycle accent color swatch",
            (Intent::Neutral, false),
            cx,
        )
        .label("Cycle Accent")
        .on_click(cx.listener(|this, _, _, cx| {
            this.cycle_swatch(cx);
        }));

        let flip_handles_btn = action::toolbar_button(
            "custom-nodes-flip-handles",
            IconName::GitBranch,
            "Dynamically reposition Turbo Pipeline handles (Left/Right <-> Top/Bottom)",
            (Intent::Neutral, false),
            cx,
        )
        .label("Flip Handles")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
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
        }));

        let reset_btn = action::toolbar_button(
            "custom-nodes-reset",
            IconName::RotateCcw,
            "Reset custom nodes graph",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset")
        .on_click(cx.listener(|this, _, _, cx| {
            this.reset(cx);
        }));

        Some(
            h_flex()
                .gap_1()
                .child(swatch_btn)
                .child(flip_handles_btn)
                .child(reset_btn)
                .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        Some(flow_status(&self.state, cx))
    }

    fn keys(&self) -> &'static [KeyHelp] {
        STANDARD_KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.reset(cx);
    }
}
