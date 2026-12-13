//! Edge Types & Validation Space: recreates React Flow's Edge Types, Edge
//! Labels, and Connection Validation examples side by side.

use gpui_flow::{
    BackgroundPattern, ConnectionMode, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode,
    FlowPoint, FlowState, HandleDef, HandlePosition, MarkerType, Minimap,
};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, render_accent_node, render_edge_toolbar,
    sync_flow_theme,
};
use crate::inspector::render_inspector;

pub const ID: &str = "edge-types";

#[derive(Clone, Copy, PartialEq, Eq)]
enum EdgePreset {
    Mixed,
    Bezier,
    SimpleBezier,
    SmoothStep,
    Step,
    Straight,
}

impl EdgePreset {
    fn next(self) -> Self {
        match self {
            Self::Mixed => Self::Bezier,
            Self::Bezier => Self::SimpleBezier,
            Self::SimpleBezier => Self::SmoothStep,
            Self::SmoothStep => Self::Step,
            Self::Step => Self::Straight,
            Self::Straight => Self::Mixed,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Mixed => "Edges: All 5 Types",
            Self::Bezier => "Edges: Bezier",
            Self::SimpleBezier => "Edges: SimpleBezier",
            Self::SmoothStep => "Edges: SmoothStep",
            Self::Step => "Edges: Step 90°",
            Self::Straight => "Edges: Straight",
        }
    }
}

pub struct EdgeTypesSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    preset: EdgePreset,
    loose_mode: bool,
    show_inspector: bool,
}

impl EdgeTypesSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = vec![
            FlowNode::new("src-bezier", 40.0, 40.0)
                .label("Bezier Source")
                .node_type("source")
                .size(160.0, 56.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("dst-bezier", 370.0, 40.0)
                .label("Bezier Target")
                .node_type("target")
                .size(160.0, 56.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("src-step", 40.0, 155.0)
                .label("SmoothStep Source")
                .node_type("source")
                .size(175.0, 56.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("dst-step", 370.0, 200.0)
                .label("SmoothStep Target")
                .node_type("target")
                .size(175.0, 56.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("src-straight", 40.0, 290.0)
                .label("Straight Source")
                .node_type("source")
                .size(165.0, 56.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("dst-straight", 370.0, 320.0)
                .label("Straight Target")
                .node_type("target")
                .size(165.0, 56.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("validated-src", 630.0, 80.0)
                .label("Validated Source")
                .node_type("validated")
                .size(175.0, 58.0)
                .handles(vec![HandleDef::source(HandlePosition::Bottom)]),
            FlowNode::new("valid-target", 580.0, 260.0)
                .label("Valid Target (Max 1)")
                .node_type("target")
                .size(185.0, 58.0)
                .handles(vec![HandleDef::target(HandlePosition::Top).max_connections(1)]),
            FlowNode::new("blocked-target", 790.0, 260.0)
                .label("Blocked Target")
                .node_type("blocked")
                .size(165.0, 58.0)
                .handles(vec![HandleDef::target(HandlePosition::Top)]),
            // Floating Edges cluster — dynamically attaches to closest perimeter side
            FlowNode::new("float-hub", 260.0, 440.0)
                .label("Floating Hub")
                .node_type("validated")
                .size(160.0, 56.0),
            FlowNode::new("float-nw", 40.0, 420.0)
                .label("Orbit Node A")
                .node_type("source")
                .size(145.0, 52.0),
            FlowNode::new("float-se", 510.0, 460.0)
                .label("Orbit Node B")
                .node_type("target")
                .size(145.0, 52.0),
        ];

        let mut step_edge = FlowEdge::new("e-step", "src-step", "dst-step")
            .edge_type(EdgeType::SmoothStep {
                border_radius: 14.0,
                offset: 24.0,
            })
            .label("Editable · Drag Amber Waypoints")
            .animated(true)
            .particle(true)
            .marker_start(MarkerType::Diamond)
            .marker_end(MarkerType::ArrowClosed)
            .color(ACCENT_VIOLET)
            .stroke_width(2.5)
            .waypoints(vec![
                FlowPoint::new(262.0, 152.0),
                FlowPoint::new(318.0, 232.0),
            ]);
        step_edge.selected = true;

        let edges = vec![
            FlowEdge::new("e-bezier", "src-bezier", "dst-bezier")
                .edge_type(EdgeType::Bezier { curvature: 0.35 })
                .label("Bezier · Open Arrow")
                .animated(true)
                .marker_end(MarkerType::ArrowOpen)
                .color(ACCENT_BLUE)
                .stroke_width(2.5),
            step_edge,
            FlowEdge::new("e-straight", "src-straight", "dst-straight")
                .edge_type(EdgeType::Straight)
                .label("Straight · Diamond End")
                .dashed(true)
                .marker_end(MarkerType::Diamond)
                .color(ACCENT_EMERALD)
                .stroke_width(2.5),
            FlowEdge::new("e-valid", "validated-src", "valid-target")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .label("allowed")
                .animated(true)
                .color(ACCENT_CYAN)
                .stroke_width(2.0),
            FlowEdge::new("e-float-a", "float-hub", "float-nw")
                .edge_type(EdgeType::SimpleBezier)
                .floating(true)
                .animated(true)
                .label("SimpleBezier · floating")
                .color(ACCENT_AMBER)
                .stroke_width(2.2),
            FlowEdge::new("e-float-b", "float-hub", "float-se")
                .floating(true)
                .edge_type(EdgeType::Step { offset: 18.0 })
                .label("Step 90° · floating")
                .color(ACCENT_CYAN)
                .stroke_width(2.2),
        ];

        (nodes, edges)
    }

    fn cycle_preset(&mut self, cx: &mut Context<Self>) {
        let preset = self.preset.next();
        self.preset = preset;
        self.state.update(cx, |state, cx| {
            state.push_undo();
            for edge in &mut state.edges {
                edge.edge_type = match preset {
                    EdgePreset::Mixed => match edge.id.as_ref() {
                        "e-step" => EdgeType::SmoothStep {
                            border_radius: 12.0,
                            offset: 24.0,
                        },
                        "e-straight" => EdgeType::Straight,
                        _ => EdgeType::Bezier { curvature: 0.35 },
                    },
                    EdgePreset::Bezier => EdgeType::Bezier { curvature: 0.3 },
                    EdgePreset::SimpleBezier => EdgeType::SimpleBezier,
                    EdgePreset::SmoothStep => EdgeType::SmoothStep {
                        border_radius: 10.0,
                        offset: 22.0,
                    },
                    EdgePreset::Step => EdgeType::Step { offset: 22.0 },
                    EdgePreset::Straight => EdgeType::Straight,
                };
            }
            cx.notify();
        });
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.preset = EdgePreset::Mixed;
        let (nodes, edges) = Self::initial_graph();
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

impl EventEmitter<DashboardEvent> for EdgeTypesSpace {}

impl Focusable for EdgeTypesSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for EdgeTypesSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let banner = info_banner(
            "Edge Types, Floating, Reconnection & Drop-to-Delete",
            "Click any edge to edit its curve, pulse, and label in the Inspector; drag a blue ring to reconnect or drop on empty canvas to delete.",
            &tokens,
        );

        let mut layout = h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(canvas_shell(
                self.flow.clone(),
                self.controls.clone(),
                self.minimap.clone(),
                Some(banner),
                &tokens,
            ));

        if self.show_inspector {
            layout = layout.child(render_inspector(&self.state, &tokens, cx));
        }

        layout
    }
}

impl Dashboard for EdgeTypesSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Edge Types";
    const DESCRIPTION: &'static str =
        "Bezier, SmoothStep, and Straight edges with labels and connection validation rules";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's Edge Types, Edge Labels, and Connection Validation examples.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Lines)
                .validate_connection(|conn, flow_state| {
                    let Some(target) = flow_state.get_node(&conn.target) else {
                        return false;
                    };
                    target.node_type.as_deref() != Some("blocked")
                })
                .on_connect(|conn, flow_state| {
                    let id = format!("e-{}-{}", conn.source, conn.target);
                    flow_state.edges.push(
                        FlowEdge::new(id, conn.source.clone(), conn.target.clone())
                            .color(ACCENT_AMBER)
                            .stroke_width(2.0)
                            .label("custom"),
                    );
                })
                .node_renderer("source", |node, _w, cx| {
                    render_accent_node(node, ACCENT_BLUE, "SOURCE", None, cx)
                })
                .node_renderer("target", |node, _w, cx| {
                    render_accent_node(node, ACCENT_EMERALD, "TARGET", None, cx)
                })
                .node_renderer("validated", |node, _w, cx| {
                    render_accent_node(
                        node,
                        ACCENT_CYAN,
                        "VALIDATOR",
                        Some("Drag handle to test"),
                        cx,
                    )
                })
                .node_renderer("blocked", |node, _w, cx| {
                    render_accent_node(
                        node,
                        ACCENT_ROSE,
                        "REJECTED",
                        Some("Validation denies"),
                        cx,
                    )
                })
                .edge_toolbar(|edge, state, _w, cx| render_edge_toolbar(edge, state, cx))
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
            preset: EdgePreset::Mixed,
            loose_mode: false,
            show_inspector: true,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let preset_btn = action::toolbar_button(
            "edge-types-preset",
            IconName::GitBranch,
            "Cycle edge curve type",
            (Intent::Neutral, false),
            cx,
        )
        .label(self.preset.label())
        .on_click(cx.listener(|this, _, _, cx| {
            this.cycle_preset(cx);
        }));

        let mode_btn = action::toolbar_button(
            "edge-types-mode",
            IconName::Link,
            "Toggle Strict (Source->Target) vs Loose (any-to-any) connection mode",
            (Intent::Neutral, false),
            cx,
        )
        .label(if self.loose_mode {
            "Mode: Loose"
        } else {
            "Mode: Strict"
        })
        .latched(self.loose_mode)
        .on_click(cx.listener(|this, _, _, cx| {
            this.loose_mode = !this.loose_mode;
            let mode = if this.loose_mode {
                ConnectionMode::Loose
            } else {
                ConnectionMode::Strict
            };
            this.state.update(cx, |s, cx| {
                s.connection_mode = mode;
                cx.notify();
            });
            cx.notify();
        }));

        let blocked_hidden = self
            .state
            .read(cx)
            .get_node(&"blocked-target".into())
            .is_some_and(|n| n.hidden);
        let hide_btn = action::toolbar_button(
            "edge-types-hide-node",
            IconName::PanelRight,
            "Toggle hidden state on the Blocked Target node (React Flow Hidden Nodes)",
            (Intent::Neutral, false),
            cx,
        )
        .label(if blocked_hidden {
            "Show Blocked"
        } else {
            "Hide Blocked"
        })
        .latched(blocked_hidden)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |s, cx| {
                if let Some(node) = s.get_node_mut(&"blocked-target".into()) {
                    node.hidden = !node.hidden;
                }
                cx.notify();
            });
            cx.notify();
        }));

        let inspector_btn = action::toolbar_button(
            "edge-types-inspector",
            IconName::PanelRight,
            "Toggle edge & node properties inspector",
            (Intent::Neutral, false),
            cx,
        )
        .label("Inspector")
        .latched(self.show_inspector)
        .on_click(cx.listener(|this, _, _, cx| {
            this.show_inspector = !this.show_inspector;
            cx.notify();
        }));

        let reset_btn = action::toolbar_button(
            "edge-types-reset",
            IconName::RotateCcw,
            "Reset edge types example",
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
                .child(preset_btn)
                .child(mode_btn)
                .child(hide_btn)
                .child(inspector_btn)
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
