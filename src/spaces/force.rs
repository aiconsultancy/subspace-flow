//! Force Layout Space: recreates React Flow's d3-force & Node Collisions
//! examples with a live force-directed physics loop, floating animated edges,
//! and AABB collision resolution.

use gpui_flow::{BackgroundPattern, FlowEdge, FlowNode, FlowPoint, ForceLayoutConfig, Viewport};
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
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, FlowSpaceCore, STANDARD_KEYS,
    register_accent_renderers, render_accent_node, tb,
};

pub const ID: &str = "force";

const INITIAL_VP: Viewport = Viewport {
    x: 40.0,
    y: 20.0,
    zoom: 0.92,
};

pub struct ForceSpace {
    core: FlowSpaceCore,
    running: bool,
    config: ForceLayoutConfig,
    next_id: usize,
    seed: u64,
}

impl ForceSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = [
            ("gateway", "API Gateway", "core", 470.0, 290.0),
            ("auth", "Auth Service", "service", 455.0, 265.0),
            ("users", "Users DB", "data", 495.0, 275.0),
            ("orders", "Orders API", "service", 460.0, 315.0),
            ("billing", "Billing Engine", "service", 505.0, 310.0),
            ("search", "Search Index", "data", 440.0, 295.0),
            ("cache", "Redis Cache", "infra", 485.0, 255.0),
            ("queue", "Event Bus", "infra", 475.0, 330.0),
            ("notify", "Notifications", "edge", 515.0, 290.0),
            ("metrics", "Telemetry", "edge", 445.0, 325.0),
        ]
        .into_iter()
        .map(|(id, label, kind, x, y)| {
            FlowNode::new(id, x, y)
                .label(label)
                .node_type(kind)
                .size(150.0, 54.0)
        })
        .collect();

        let edges = [
            ("gateway", "auth", ACCENT_BLUE),
            ("gateway", "orders", ACCENT_BLUE),
            ("gateway", "search", ACCENT_CYAN),
            ("auth", "users", ACCENT_EMERALD),
            ("auth", "cache", ACCENT_AMBER),
            ("orders", "billing", ACCENT_VIOLET),
            ("orders", "queue", ACCENT_ROSE),
            ("billing", "queue", ACCENT_VIOLET),
            ("queue", "notify", ACCENT_ROSE),
            ("queue", "metrics", ACCENT_AMBER),
            ("search", "cache", ACCENT_CYAN),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (src, dst, color))| {
            FlowEdge::new(format!("fe-{i}"), src, dst)
                .floating(true)
                .animated(true)
                .color(color)
                .stroke_width(2.0)
        })
        .collect();

        (nodes, edges)
    }

    fn scatter(&mut self, cx: &mut Context<Self>) {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut s = self.seed;
        self.core.state.update(cx, |state, cx| {
            state.push_undo();
            for node in &mut state.nodes {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                let rx = (((s >> 33) as f32) / (u32::MAX as f32) - 0.5) * 140.0;
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                let ry = (((s >> 33) as f32) / (u32::MAX as f32) - 0.5) * 110.0;
                node.position = FlowPoint::new(480.0 + rx, 300.0 + ry);
            }
            cx.notify();
        });
        self.running = true;
        cx.notify();
    }

    fn add_node(&mut self, cx: &mut Context<Self>) {
        let seq = self.next_id;
        self.next_id += 1;
        let id = format!("svc-{seq}");
        self.core.state.update(cx, |state, cx| {
            let Some(anchor) = state
                .selected_node_id()
                .or_else(|| state.nodes.first().map(|n| n.id.clone()))
            else {
                return;
            };
            let pos = state
                .get_node(&anchor)
                .map(|n| FlowPoint::new(n.position.x + 24.0, n.position.y + 24.0))
                .unwrap_or_else(|| FlowPoint::new(480.0, 300.0));
            state.push_undo();
            state.nodes.push(
                FlowNode::new(id.clone(), pos.x, pos.y)
                    .label(format!("Worker #{seq}"))
                    .node_type("service")
                    .size(145.0, 54.0),
            );
            state.rebuild_lookup();
            state.edges.push(
                FlowEdge::new(format!("fe-add-{seq}"), anchor, id)
                    .floating(true)
                    .animated(true)
                    .color(ACCENT_EMERALD)
                    .stroke_width(2.0),
            );
            cx.notify();
        });
        self.running = true;
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.next_id = 1;
        let (nodes, edges) = Self::initial_graph();
        self.core.reset_graph(nodes, edges, false, cx);
        self.core.state.update(cx, |s, cx| {
            s.set_viewport(INITIAL_VP);
            cx.notify();
        });
        self.running = true;
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for ForceSpace {}

impl Focusable for ForceSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for ForceSpace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.running {
            let config = self.config;
            let disp = self.core.state.update(cx, |state, cx| {
                let d = state.apply_force_step(&config);
                if d > 0.35 {
                    cx.notify();
                }
                d
            });
            if disp > 0.35 {
                let weak = cx.entity().downgrade();
                window.on_next_frame(move |_, cx| {
                    let _ = weak.update(cx, |_, cx| cx.notify());
                });
            }
        }
        let detail = if self.running {
            "Simulation active — drag any node to watch neighbors react organically, or click Scatter."
        } else {
            "Simulation paused — click Simulate to resume force-directed physics & collision avoidance."
        };
        self.core.render_canvas(
            Self::ID,
            "Force-Directed & Collision-Free Layout",
            detail,
            |_, _| None,
            cx,
        )
    }
}

impl Dashboard for ForceSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Force Layout";
    const DESCRIPTION: &'static str =
        "Live force-directed physics layout with AABB collision resolution and floating edges";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's d3-force and Node Collisions examples with live spring/repulsion physics and non-overlapping node separation.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let core = FlowSpaceCore::new(
            nodes,
            edges,
            |s| s.set_viewport(INITIAL_VP),
            |graph, _| {
                register_accent_renderers(
                    graph.card_nodes().bg_pattern(BackgroundPattern::Dots),
                    &[
                        ("core", ACCENT_BLUE, "GATEWAY", None),
                        ("service", ACCENT_VIOLET, "SERVICE", None),
                        ("data", ACCENT_EMERALD, "DATA", None),
                        ("infra", ACCENT_AMBER, "INFRA", None),
                        ("edge", ACCENT_ROSE, "EDGE", None),
                    ],
                )
                .default_renderer(|node, _w, cx| {
                    render_accent_node(node, ACCENT_CYAN, "NODE", None, cx)
                })
            },
            cx,
        );
        Self {
            core,
            running: true,
            config: ForceLayoutConfig {
                repulsion: 120_000.0,
                spring_length: 250.0,
                spring_strength: 0.04,
                center_gravity: 0.012,
                center: (520.0, 310.0),
                max_step: 26.0,
                collision_padding: 36.0,
            },
            next_id: 1,
            seed: 0x9e3779b97f4a7c15,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (icon, lbl) = if self.running {
            (IconName::Pause, "Pause")
        } else {
            (IconName::Play, "Simulate")
        };
        Some(
            h_flex()
                .gap_1()
                .child(tb(
                    "force-toggle",
                    icon,
                    lbl,
                    "Start or pause force-directed physics simulation",
                    self.running,
                    |this, cx| {
                        this.running = !this.running;
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "force-scatter",
                    IconName::Shuffle,
                    "Scatter",
                    "Scatter nodes into an overlapping cluster and re-settle",
                    false,
                    Self::scatter,
                    cx,
                ))
                .child(tb(
                    "force-add",
                    IconName::Plus,
                    "Add Node",
                    "Add a new connected worker node",
                    false,
                    Self::add_node,
                    cx,
                ))
                .child(tb(
                    "force-fit",
                    IconName::Maximize2,
                    "Fit View",
                    "Fit settled graph in view",
                    false,
                    |this, cx| {
                        this.core.state.update(cx, |s, cx| {
                            s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
                            cx.notify();
                        });
                        cx.notify();
                    },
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
