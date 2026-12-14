//! Connection Validation Space: recreates React Flow's "Validation" example
//! with strongly-typed ports (`JSON`, `Number`, `String`, `Boolean`), cycle
//! prevention via `FlowGraph::validate_connection`, and a live Validation Log.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_flow::{
    BackgroundPattern, Connection, EdgeType, FlowEdge, FlowNode, FlowState, MarkerType, Viewport,
};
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
    FlowSpaceCore, SRC_R, STANDARD_KEYS, TGT_L, build_nodes, node_display_label, tb,
};

pub const ID: &str = "validation";

const INITIAL_VP: Viewport = Viewport {
    x: 40.0,
    y: 80.0,
    zoom: 0.92,
};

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
    core: FlowSpaceCore,
    log: Rc<RefCell<Vec<LogEntry>>>,
}

impl ValidationSpace {
    fn validated_edge(
        id: String,
        src: impl Into<SharedString>,
        dst: impl Into<SharedString>,
        port_type: PortType,
    ) -> FlowEdge {
        FlowEdge::new(id, src, dst)
            .edge_type(EdgeType::SmoothStep {
                border_radius: 12.0,
                offset: 24.0,
            })
            .color(port_type.accent())
            .stroke_width(2.2)
            .animated(true)
            .particle(true)
            .label(format!("{} ✓", port_type.label()))
            .marker_end(MarkerType::ArrowClosed)
    }

    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = build_nodes(&[
            (
                "src-json",
                40.,
                45.,
                190.,
                74.,
                "API Payload",
                "port_json",
                &[SRC_R],
            ),
            (
                "src-num",
                40.,
                175.,
                190.,
                74.,
                "Latency Metric",
                "port_number",
                &[SRC_R],
            ),
            (
                "src-text",
                40.,
                305.,
                190.,
                74.,
                "Log Message",
                "port_text",
                &[SRC_R],
            ),
            (
                "src-bool",
                40.,
                435.,
                190.,
                74.,
                "Feature Flag",
                "port_bool",
                &[SRC_R],
            ),
            (
                "dst-json",
                430.,
                45.,
                205.,
                74.,
                "Schema Validator",
                "port_json",
                &[TGT_L, SRC_R],
            ),
            (
                "dst-num",
                430.,
                175.,
                205.,
                74.,
                "P99 Aggregator",
                "port_number",
                &[TGT_L, SRC_R],
            ),
            (
                "dst-text",
                430.,
                305.,
                205.,
                74.,
                "Regex Redactor",
                "port_text",
                &[TGT_L],
            ),
            (
                "dst-bool",
                430.,
                435.,
                205.,
                74.,
                "Circuit Breaker",
                "port_bool",
                &[TGT_L],
            ),
        ]);
        let edges = vec![
            Self::validated_edge("v-json".into(), "src-json", "dst-json", PortType::Json),
            Self::validated_edge("v-num".into(), "src-num", "dst-num", PortType::Number),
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
                "Cannot connect {} to {}",
                src_type.label(),
                dst_type.label()
            ));
        }
        if creates_cycle(state, &conn.source, &conn.target) {
            return Err("Cycle detected — DAG must remain acyclic".to_string());
        }
        Ok(src_type)
    }

    fn push_log(log: &RefCell<Vec<LogEntry>>, entry: LogEntry) {
        let mut entries = log.borrow_mut();
        entries.insert(0, entry);
        entries.truncate(8);
    }

    fn test_connection(&mut self, src: &str, dst: &str, cx: &mut Context<Self>) {
        let conn = Connection {
            source: src.to_string().into(),
            target: dst.to_string().into(),
            source_handle: None,
            target_handle: None,
        };
        let mut entry = None;
        self.core
            .state
            .update(cx, |state, cx| match Self::validate(&conn, state) {
                Ok(port_type) => {
                    if !state
                        .edges
                        .iter()
                        .any(|e| e.source == conn.source && e.target == conn.target)
                    {
                        state.push_undo();
                        state.edges.push(Self::validated_edge(
                            format!("v-{src}-{dst}"),
                            conn.source.clone(),
                            conn.target.clone(),
                            port_type,
                        ));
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
                        message: reason,
                    })
                }
            });
        if let Some(ev) = entry {
            Self::push_log(&self.log, ev);
        }
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let (nodes, edges) = Self::initial_graph();
        let mut log = self.log.borrow_mut();
        log.clear();
        log.push(LogEntry {
            allowed: true,
            message: "Strict port typing & cycle guard active".to_string(),
        });
        drop(log);
        self.core.reset_graph(nodes, edges, false, cx);
        self.core.state.update(cx, |s, cx| {
            s.set_viewport(INITIAL_VP);
            cx.notify();
        });
        cx.notify();
    }

    fn render_rules_panel(&self, tokens: &Tokens) -> AnyElement {
        let entries = self.log.borrow().clone();
        let log_col = v_flex().gap_1p5().children(entries.into_iter().map(|item| {
            let (color, glyph) = if item.allowed {
                (ACCENT_EMERALD, "✓")
            } else {
                (ACCENT_ROSE, "✗")
            };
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
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(tokens.fg)
                        .child(item.message),
                )
        }));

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
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(tokens.muted).child("VALIDATION RULES"))
                    .child(div().text_xs().text_color(tokens.fg).child("1. Matching port types only (JSON↔JSON, NUMBER↔NUMBER, STRING↔STRING, BOOLEAN↔BOOLEAN)"))
                    .child(div().text_xs().text_color(tokens.fg).child("2. No self-loops or cycles (strict DAG)")),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(tokens.muted).child("LIVE VALIDATION LOG"))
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
    let tokens = crate::flow_space::flow_tokens(cx);
    v_flex()
        .size_full()
        .px_3()
        .py_2()
        .gap_1()
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_l_4()
        .border_color(rgb(if node.selected {
            ACCENT_CYAN
        } else {
            port_type.accent()
        }))
        .shadow_sm()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.fg)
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
        self.core.focus.clone()
    }
}

impl Render for ValidationSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.core.render_canvas(
            Self::ID,
            "Connection Validation · Strict Typed Ports",
            "Drag between handles of matching types to connect, or click Test Valid / Test Invalid in the toolbar.",
            |tokens, _| Some(self.render_rules_panel(tokens)),
            cx,
        )
    }
}

impl Dashboard for ValidationSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Connection Rules";
    const DESCRIPTION: &'static str = "Typed port connection validation and cycle detection inspired by React Flow's Validation example";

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
        let log_for_val = log.clone();
        let core = FlowSpaceCore::new(
            nodes,
            edges,
            |s| s.set_viewport(INITIAL_VP),
            |mut graph, _| {
                graph = graph
                    .no_node_chrome()
                    .bg_pattern(BackgroundPattern::Dots)
                    .validate_connection(|conn, state| {
                        ValidationSpace::validate(conn, state).is_ok()
                    })
                    .on_connection_attempt(move |conn, state| {
                        let entry = match ValidationSpace::validate(conn, state) {
                            Ok(pt) => LogEntry {
                                allowed: true,
                                message: format!(
                                    "Allowed: {} → {} ({})",
                                    conn.source,
                                    conn.target,
                                    pt.label()
                                ),
                            },
                            Err(reason) => LogEntry {
                                allowed: false,
                                message: reason,
                            },
                        };
                        Self::push_log(&log_for_val, entry);
                    });
                for (kind, pt) in [
                    ("port_json", PortType::Json),
                    ("port_number", PortType::Number),
                    ("port_text", PortType::Text),
                    ("port_bool", PortType::Bool),
                ] {
                    graph = graph.node_renderer(kind, move |node, _w, cx| {
                        render_typed_port_node(node, pt, cx)
                    });
                }
                graph
            },
            cx,
        );
        Self { core, log }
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
                    "val-test-ok",
                    IconName::Check,
                    "Test Valid (STRING)",
                    "Test a valid STRING → STRING connection",
                    false,
                    |this, cx| this.test_connection("src-text", "dst-text", cx),
                    cx,
                ))
                .child(tb(
                    "val-test-bad",
                    IconName::X,
                    "Test Invalid (BOOL→JSON)",
                    "Test an invalid BOOLEAN → JSON mismatch",
                    false,
                    |this, cx| this.test_connection("src-bool", "dst-json", cx),
                    cx,
                ))
                .child(tb(
                    "val-reset",
                    IconName::RotateCcw,
                    "Reset",
                    "Reset validation demo",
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
