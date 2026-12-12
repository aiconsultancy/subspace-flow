//! Connection Validation Space: recreates React Flow's "Validation" example
//! with strongly-typed ports (`JSON`, `Number`, `String`, `Boolean`), cycle
//! prevention via `FlowGraph::validate_connection`, and a live Validation Log.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_flow::{
    BackgroundPattern, Connection, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState,
    HandleDef, HandlePosition, MarkerType, Minimap, Viewport,
};
use gpui_kit::component::{h_flex, v_flex};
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
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, node_display_label, sync_flow_theme,
};

pub const ID: &str = "validation";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PortType {
    Json,
    Number,
    Text,
    Bool,
}

impl PortType {
    fn from_node_type(node_type: Option<&str>) -> Self {
        match node_type {
            Some("port_json") => Self::Json,
            Some("port_number") => Self::Number,
            Some("port_bool") => Self::Bool,
            _ => Self::Text,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Number => "NUMBER",
            Self::Text => "STRING",
            Self::Bool => "BOOLEAN",
        }
    }

    fn accent(self) -> u32 {
        match self {
            Self::Json => ACCENT_VIOLET,
            Self::Number => ACCENT_BLUE,
            Self::Text => ACCENT_EMERALD,
            Self::Bool => ACCENT_AMBER,
        }
    }
}

#[derive(Clone)]
struct LogEntry {
    allowed: bool,
    message: String,
}

pub struct ValidationSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    log: Rc<RefCell<Vec<LogEntry>>>,
}

impl ValidationSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = vec![
            FlowNode::new("src-json", 40.0, 45.0)
                .label("API Payload")
                .node_type("port_json")
                .size(190.0, 74.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("src-num", 40.0, 175.0)
                .label("Latency Metric")
                .node_type("port_number")
                .size(190.0, 74.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("src-text", 40.0, 305.0)
                .label("Log Message")
                .node_type("port_text")
                .size(190.0, 74.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("src-bool", 40.0, 435.0)
                .label("Feature Flag")
                .node_type("port_bool")
                .size(190.0, 74.0)
                .handles(vec![HandleDef::source(HandlePosition::Right)]),
            FlowNode::new("dst-json", 430.0, 45.0)
                .label("Schema Validator")
                .node_type("port_json")
                .size(205.0, 74.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("dst-num", 430.0, 175.0)
                .label("P99 Aggregator")
                .node_type("port_number")
                .size(205.0, 74.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("dst-text", 430.0, 305.0)
                .label("Regex Redactor")
                .node_type("port_text")
                .size(205.0, 74.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("dst-bool", 430.0, 435.0)
                .label("Circuit Breaker")
                .node_type("port_bool")
                .size(205.0, 74.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
        ];

        let edges = vec![
            FlowEdge::new("v-json", "src-json", "dst-json")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 12.0,
                    offset: 24.0,
                })
                .color(ACCENT_VIOLET)
                .stroke_width(2.2)
                .animated(true)
                .particle(true)
                .label("JSON ✓")
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("v-num", "src-num", "dst-num")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 12.0,
                    offset: 24.0,
                })
                .color(ACCENT_BLUE)
                .stroke_width(2.2)
                .animated(true)
                .particle(true)
                .label("NUMBER ✓")
                .marker_end(MarkerType::ArrowClosed),
        ];

        (nodes, edges)
    }

    fn validate(conn: &Connection, state: &FlowState) -> Result<PortType, String> {
        if conn.source == conn.target {
            return Err("Self-connections are blocked".to_string());
        }
        let (Some(src), Some(dst)) = (state.get_node(&conn.source), state.get_node(&conn.target))
        else {
            return Err("Missing source or target node".to_string());
        };
        let src_type = PortType::from_node_type(src.node_type.as_deref());
        let dst_type = PortType::from_node_type(dst.node_type.as_deref());
        if src_type != dst_type {
            return Err(format!(
                "Type mismatch: {} → {} blocked",
                src_type.label(),
                dst_type.label()
            ));
        }
        if creates_cycle(state, &conn.source, &conn.target) {
            return Err("Cycle detected — DAG must remain acyclic".to_string());
        }
        Ok(src_type)
    }

    fn test_connection(&mut self, src: &str, dst: &str, cx: &mut Context<Self>) {
        let conn = Connection {
            source: src.to_string().into(),
            target: dst.to_string().into(),
            source_handle: None,
            target_handle: None,
        };
        let mut entry: Option<LogEntry> = None;
        self.state.update(cx, |state, cx| {
            match Self::validate(&conn, state) {
                Ok(port_type) => {
                    let already = state
                        .edges
                        .iter()
                        .any(|e| e.source == conn.source && e.target == conn.target);
                    if !already {
                        state.push_undo();
                        state.edges.push(
                            FlowEdge::new(
                                format!("v-{src}-{dst}"),
                                conn.source.clone(),
                                conn.target.clone(),
                            )
                            .edge_type(EdgeType::SmoothStep {
                                border_radius: 12.0,
                                offset: 24.0,
                            })
                            .color(port_type.accent())
                            .stroke_width(2.2)
                            .animated(true)
                            .particle(true)
                            .label(format!("{} ✓", port_type.label()))
                            .marker_end(MarkerType::ArrowClosed),
                        );
                        cx.notify();
                    }
                    entry = Some(LogEntry {
                        allowed: true,
                        message: format!("Allowed: {src} → {dst} ({})", port_type.label()),
                    });
                }
                Err(reason) => {
                    entry = Some(LogEntry {
                        allowed: false,
                        message: format!("Rejected {src} → {dst}: {reason}"),
                    });
                }
            }
        });
        if let Some(ev) = entry {
            let mut log = self.log.borrow_mut();
            log.insert(0, ev);
            log.truncate(8);
        }
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let (nodes, edges) = Self::initial_graph();
        self.log.borrow_mut().clear();
        self.log.borrow_mut().push(LogEntry {
            allowed: true,
            message: "Strict port typing & cycle guard active".to_string(),
        });
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.set_viewport(Viewport {
                x: 40.0,
                y: 80.0,
                zoom: 0.92,
            });
            cx.notify();
        });
        cx.notify();
    }

    fn render_rules_panel(&self, tokens: &Tokens) -> AnyElement {
        let entries = self.log.borrow().clone();
        let mut log_col = v_flex().gap_1p5();
        for item in entries {
            let color = if item.allowed {
                ACCENT_EMERALD
            } else {
                ACCENT_ROSE
            };
            let glyph = if item.allowed { "✓" } else { "✗" };
            log_col = log_col.child(
                h_flex()
                    .items_start()
                    .gap_1p5()
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .bg(tokens.bg)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(color))
                            .child(glyph),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.fg)
                            .child(item.message),
                    ),
            );
        }

        v_flex()
            .w(px(292.0))
            .h_full()
            .p_3()
            .gap_3()
            .bg(tokens.pane)
            .border_l_1()
            .border_color(tokens.line)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.muted)
                            .child("VALIDATION RULES"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.fg)
                            .child("1. Matching port types only (JSON↔JSON, NUMBER↔NUMBER, STRING↔STRING, BOOLEAN↔BOOLEAN)"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.fg)
                            .child("2. No self-loops or cycles (strict DAG)"),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.muted)
                            .child("LIVE VALIDATION LOG"),
                    )
                    .child(log_col),
            )
            .into_any_element()
    }
}

fn creates_cycle(state: &FlowState, src: &gpui_flow::NodeId, dst: &gpui_flow::NodeId) -> bool {
    let mut visited = vec![dst.clone()];
    let mut stack = vec![dst.clone()];
    while let Some(curr) = stack.pop() {
        for edge in &state.edges {
            if edge.source == curr {
                if edge.target == *src {
                    return true;
                }
                if !visited.contains(&edge.target) {
                    visited.push(edge.target.clone());
                    stack.push(edge.target.clone());
                }
            }
        }
    }
    false
}

fn render_typed_port_node(node: &FlowNode, port_type: PortType, cx: &App) -> AnyElement {
    let tokens = Tokens::current(cx);
    let accent = port_type.accent();
    v_flex()
        .size_full()
        .px_3()
        .py_2()
        .gap_1()
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_l_4()
        .border_color(if node.selected {
            rgb(ACCENT_CYAN)
        } else {
            rgb(accent)
        })
        .shadow_sm()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(accent))
                .child(port_type.label()),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(tokens.fg_strong)
                .child(node_display_label(node)),
        )
        .into_any_element()
}

impl EventEmitter<DashboardEvent> for ValidationSpace {}

impl Focusable for ValidationSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ValidationSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let banner = info_banner(
            "Connection Validation · Strict Typed Ports",
            "Drag between handles of matching types to connect, or click Test Valid / Test Invalid in the toolbar.",
            &tokens,
        );
        let canvas = canvas_shell(
            self.flow.clone(),
            self.controls.clone(),
            self.minimap.clone(),
            Some(banner),
            &tokens,
        );

        h_flex()
            .size_full()
            .child(div().flex_1().h_full().child(canvas))
            .child(self.render_rules_panel(&tokens))
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.focus)
    }
}

impl Dashboard for ValidationSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Connection Rules";
    const DESCRIPTION: &'static str =
        "Typed port connection validation and cycle detection inspired by React Flow's Validation example";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's Validation example with strongly-typed ports, DAG cycle guards, and a live connection validation log.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let log = Rc::new(RefCell::new(vec![LogEntry {
            allowed: true,
            message: "Strict port typing & cycle guard active".to_string(),
        }]));

        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.set_viewport(Viewport {
                x: 40.0,
                y: 80.0,
                zoom: 0.92,
            });
            flow_state
        });

        let log_for_val = log.clone();
        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .no_node_chrome()
                .bg_pattern(BackgroundPattern::Dots)
                .validate_connection(move |conn, state| {
                    let ok = ValidationSpace::validate(conn, state);
                    let entry = match ok {
                        Ok(pt) => LogEntry {
                            allowed: true,
                            message: format!(
                                "Allowed: {} → {} ({})",
                                conn.source,
                                conn.target,
                                pt.label()
                            ),
                        },
                        Err(ref reason) => LogEntry {
                            allowed: false,
                            message: format!(
                                "Rejected {} → {}: {reason}",
                                conn.source, conn.target
                            ),
                        },
                    };
                    let mut entries = log_for_val.borrow_mut();
                    entries.insert(0, entry);
                    entries.truncate(8);
                    ok.is_ok()
                })
                .node_renderer("port_json", |node, _w, cx| {
                    render_typed_port_node(node, PortType::Json, cx)
                })
                .node_renderer("port_number", |node, _w, cx| {
                    render_typed_port_node(node, PortType::Number, cx)
                })
                .node_renderer("port_text", |node, _w, cx| {
                    render_typed_port_node(node, PortType::Text, cx)
                })
                .node_renderer("port_bool", |node, _w, cx| {
                    render_typed_port_node(node, PortType::Bool, cx)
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
            log,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let valid_btn = action::toolbar_button(
            "val-test-ok",
            IconName::Check,
            "Test a valid STRING → STRING connection",
            (Intent::Neutral, false),
            cx,
        )
        .label("Test Valid (STRING)")
        .on_click(cx.listener(|this, _, _, cx| {
            this.test_connection("src-text", "dst-text", cx);
        }));

        let invalid_btn = action::toolbar_button(
            "val-test-bad",
            IconName::X,
            "Test an invalid BOOLEAN → JSON mismatch",
            (Intent::Neutral, false),
            cx,
        )
        .label("Test Invalid (BOOL→JSON)")
        .on_click(cx.listener(|this, _, _, cx| {
            this.test_connection("src-bool", "dst-json", cx);
        }));

        let reset_btn = action::toolbar_button(
            "val-reset",
            IconName::RotateCcw,
            "Reset validation demo",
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
                .child(valid_btn)
                .child(invalid_btn)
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
