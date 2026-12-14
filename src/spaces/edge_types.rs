//! Edge Types & Validation Space: recreates React Flow's Edge Types, Edge
//! Labels, and Connection Validation examples side by side.

use gpui_flow::{
    BackgroundPattern, ConnectionMode, EdgeType, FlowEdge, FlowNode, FlowPoint, HandlePosition,
    HandleType, MarkerType,
};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    FlowSpaceCore, SRC_B, SRC_R, STANDARD_KEYS, TGT_L, TGT_T, build_nodes,
    register_accent_renderers, render_edge_toolbar, tb,
};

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
    core: FlowSpaceCore,
    preset: EdgePreset,
    loose_mode: bool,
    show_inspector: bool,
}

impl EdgeTypesSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = build_nodes(&[
            (
                "src-bezier",
                40.,
                40.,
                160.,
                56.,
                "Bezier Source",
                "source",
                &[SRC_R],
            ),
            (
                "dst-bezier",
                370.,
                40.,
                160.,
                56.,
                "Bezier Target",
                "target",
                &[TGT_L],
            ),
            (
                "src-step",
                40.,
                155.,
                175.,
                56.,
                "SmoothStep Source",
                "source",
                &[SRC_R],
            ),
            (
                "dst-step",
                370.,
                200.,
                175.,
                56.,
                "SmoothStep Target",
                "target",
                &[TGT_L],
            ),
            (
                "src-straight",
                40.,
                290.,
                165.,
                56.,
                "Straight Source",
                "source",
                &[SRC_R],
            ),
            (
                "dst-straight",
                370.,
                320.,
                165.,
                56.,
                "Straight Target",
                "target",
                &[TGT_L],
            ),
            (
                "validated-src",
                630.,
                80.,
                175.,
                58.,
                "Validated Source",
                "validated",
                &[SRC_B],
            ),
            (
                "valid-target",
                580.,
                260.,
                185.,
                58.,
                "Valid Target (Max 1)",
                "target",
                &[(HandleType::Target, HandlePosition::Top, None, Some(1))],
            ),
            (
                "blocked-target",
                790.,
                260.,
                165.,
                58.,
                "Blocked Target",
                "blocked",
                &[TGT_T],
            ),
            (
                "float-hub",
                260.,
                440.,
                160.,
                56.,
                "Floating Hub",
                "validated",
                &[],
            ),
            (
                "float-nw",
                40.,
                420.,
                145.,
                52.,
                "Orbit Node A",
                "source",
                &[],
            ),
            (
                "float-se",
                510.,
                460.,
                145.,
                52.,
                "Orbit Node B",
                "target",
                &[],
            ),
        ]);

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
        self.preset = self.preset.next();
        let preset = self.preset;
        self.core.state.update(cx, |state, cx| {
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
        self.core.reset_graph(nodes, edges, true, cx);
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for EdgeTypesSpace {}

impl Focusable for EdgeTypesSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for EdgeTypesSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.core.render_with_inspector(
            Self::ID,
            "Edge Types, Floating, Reconnection & Drop-to-Delete",
            "Click any edge to edit its curve, pulse, and label in the Inspector; drag a blue ring to reconnect or drop on empty canvas to delete.",
            self.show_inspector,
            cx,
        )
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
        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |graph, _| {
                register_accent_renderers(
                    graph
                        .card_nodes()
                        .bg_pattern(BackgroundPattern::Lines)
                        .validate_connection(|conn, flow_state| {
                            flow_state
                                .get_node(&conn.target)
                                .is_some_and(|t| t.node_type.as_deref() != Some("blocked"))
                        })
                        .on_connect(|_, edge_id, flow_state| {
                            if let Some(edge) = flow_state.get_edge_mut(edge_id) {
                                edge.color = Some(ACCENT_AMBER);
                                edge.stroke_width = Some(2.0);
                                edge.label = Some("custom".into());
                            }
                        }),
                    &[
                        ("source", ACCENT_BLUE, "SOURCE", None),
                        ("target", ACCENT_EMERALD, "TARGET", None),
                        (
                            "validated",
                            ACCENT_CYAN,
                            "VALIDATOR",
                            Some("Drag handle to test"),
                        ),
                        (
                            "blocked",
                            ACCENT_ROSE,
                            "REJECTED",
                            Some("Validation denies"),
                        ),
                    ],
                )
                .edge_toolbar(|edge, state, _w, cx| render_edge_toolbar(edge, state, cx))
            },
            cx,
        );
        Self {
            core,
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
        let blocked_hidden = self
            .core
            .state
            .read(cx)
            .get_node(&"blocked-target".into())
            .is_some_and(|n| n.hidden);
        let mode_lbl = if self.loose_mode {
            "Mode: Loose"
        } else {
            "Mode: Strict"
        };
        let hide_lbl = if blocked_hidden {
            "Show Blocked"
        } else {
            "Hide Blocked"
        };

        Some(
            h_flex()
                .gap_1()
                .child(tb(
                    "edge-types-preset",
                    IconName::GitBranch,
                    self.preset.label(),
                    "Cycle edge curve type",
                    false,
                    Self::cycle_preset,
                    cx,
                ))
                .child(tb(
                    "edge-types-mode",
                    IconName::Link,
                    mode_lbl,
                    "Toggle Strict (Source->Target) vs Loose (any-to-any) connection mode",
                    self.loose_mode,
                    |this, cx| {
                        this.loose_mode = !this.loose_mode;
                        let mode = if this.loose_mode {
                            ConnectionMode::Loose
                        } else {
                            ConnectionMode::Strict
                        };
                        this.core.state.update(cx, |s, cx| {
                            s.connection_mode = mode;
                            cx.notify();
                        });
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "edge-types-hide-node",
                    IconName::PanelRight,
                    hide_lbl,
                    "Toggle hidden state on the Blocked Target node (React Flow Hidden Nodes)",
                    blocked_hidden,
                    |this, cx| {
                        this.core.state.update(cx, |s, cx| {
                            if let Some(node) = s.get_node_mut(&"blocked-target".into()) {
                                node.hidden = !node.hidden;
                            }
                            cx.notify();
                        });
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "edge-types-inspector",
                    IconName::PanelRight,
                    "Inspector",
                    "Toggle edge & node properties inspector",
                    self.show_inspector,
                    |this, cx| {
                        this.show_inspector = !this.show_inspector;
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "edge-types-reset",
                    IconName::RotateCcw,
                    "Reset",
                    "Reset edge types example",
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
