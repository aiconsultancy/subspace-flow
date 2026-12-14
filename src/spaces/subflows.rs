//! Subflows & Grouping Space: recreates React Flow's Sub Flows / Nested
//! Group containers using z-index layering, visual group panels, child nodes,
//! and cross-group connections.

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
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, node_display_label, render_accent_node, sync_flow_theme,
};

pub const ID: &str = "subflows";

pub struct SubflowsSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    next_child_num: usize,
}

impl SubflowsSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut group_a = FlowNode::new("group-a", 40.0, 40.0)
            .label("Group A · Ingestion Cluster")
            .node_type("group_blue")
            .size(320.0, 310.0)
            .z_index(-10)
            .resizable(true);
        group_a.width = Some(320.0);
        group_a.height = Some(310.0);
        group_a.selected = true;
        group_a.connectable = false;

        let mut group_b = FlowNode::new("group-b", 440.0, 40.0)
            .label("Group B · Compute Subflow")
            .node_type("group_violet")
            .size(370.0, 350.0)
            .z_index(-10)
            .resizable(true);
        group_b.width = Some(370.0);
        group_b.height = Some(350.0);
        group_b.connectable = false;

        let mut group_b_inner = FlowNode::new("group-b-inner", 468.0, 175.0)
            .label("Nested Sub-Group B.2")
            .node_type("group_emerald")
            .size(314.0, 190.0)
            .z_index(-5)
            .parent("group-b")
            .resizable(true);
        group_b_inner.width = Some(314.0);
        group_b_inner.height = Some(190.0);
        group_b_inner.connectable = false;

        let nodes = vec![
            group_a,
            group_b,
            group_b_inner,
            // Children of Group A
            FlowNode::new("a1", 72.0, 96.0)
                .label("HTTP Ingest")
                .node_type("child_blue")
                .size(165.0, 56.0)
                .z_index(1)
                .parent("group-a")
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("a2", 72.0, 220.0)
                .label("Schema Validator")
                .node_type("child_blue")
                .size(185.0, 56.0)
                .z_index(1)
                .parent("group-a")
                .handles(vec![
                    HandleDef::target(HandlePosition::Top),
                    HandleDef::source(HandlePosition::Right),
                ]),
            // Children of Group B
            FlowNode::new("b1", 490.0, 92.0)
                .label("Dispatcher")
                .node_type("child_violet")
                .size(160.0, 56.0)
                .z_index(1)
                .parent("group-b")
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Bottom),
                ]),
            FlowNode::new("b2", 490.0, 232.0)
                .label("Worker Shard 1")
                .node_type("child_emerald")
                .size(150.0, 56.0)
                .z_index(2)
                .parent("group-b-inner")
                .handles(vec![
                    HandleDef::target(HandlePosition::Top),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("b3", 665.0, 232.0)
                .label("Worker Shard 2")
                .node_type("child_emerald")
                .size(150.0, 56.0)
                .z_index(2)
                .parent("group-b-inner")
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            // External Sink outside groups
            FlowNode::new("ext-out", 880.0, 180.0)
                .label("External Warehouse")
                .node_type("external")
                .size(185.0, 58.0)
                .z_index(1)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
        ];

        let edges = vec![
            FlowEdge::new("e-a1-a2", "a1", "a2")
                .color(ACCENT_BLUE)
                .stroke_width(2.0),
            FlowEdge::new("e-a1-b1", "a1", "b1")
                .label("cross-group")
                .animated(true)
                .color(ACCENT_CYAN)
                .stroke_width(2.0),
            FlowEdge::new("e-a2-b2", "a2", "b2")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .label("validated")
                .animated(true)
                .color(ACCENT_EMERALD)
                .stroke_width(2.0),
            FlowEdge::new("e-b1-b2", "b1", "b2")
                .color(ACCENT_VIOLET)
                .stroke_width(2.0),
            FlowEdge::new("e-b2-b3", "b2", "b3")
                .color(ACCENT_EMERALD)
                .stroke_width(2.0),
            FlowEdge::new("e-b3-out", "b3", "ext-out")
                .label("export")
                .color(ACCENT_AMBER)
                .stroke_width(2.0),
        ];

        (nodes, edges)
    }

    fn add_worker_shard(&mut self, cx: &mut Context<Self>) {
        let num = self.next_child_num;
        self.next_child_num += 1;
        let id = format!("b-extra-{num}");
        let label = format!("Worker Shard {num}");
        let y_offset = 296.0 + ((num - 3) as f32 * 68.0);

        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.nodes.push(
                FlowNode::new(id.clone(), 570.0, y_offset)
                    .label(label)
                    .node_type("child_emerald")
                    .size(155.0, 56.0)
                    .z_index(2)
                    .parent("group-b-inner")
                    .handles(vec![
                        HandleDef::target(HandlePosition::Top),
                        HandleDef::source(HandlePosition::Right),
                    ]),
            );
            state.rebuild_lookup();
            state.edges.push(
                FlowEdge::new(format!("e-b1-{id}"), "b1", id.clone())
                    .color(ACCENT_EMERALD)
                    .stroke_width(2.0),
            );
            state.edges.push(
                FlowEdge::new(format!("e-{id}-out"), id, "ext-out")
                    .color(ACCENT_AMBER)
                    .stroke_width(2.0),
            );
            cx.notify();
        });
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.next_child_num = 3;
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

fn render_group_box(node: &FlowNode, accent: u32, cx: &App) -> AnyElement {
    let tokens = Tokens::current(cx);
    div()
        .size_full()
        .rounded(px(8.0))
        .border_1()
        .border_color(rgb(accent))
        .bg(tokens.surface.opacity(0.45))
        .p(px(10.0))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(accent))
                .child(node_display_label(node)),
        )
        .into_any_element()
}

impl EventEmitter<DashboardEvent> for SubflowsSpace {}

impl Focusable for SubflowsSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SubflowsSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let banner = info_banner(
            "Subflows · Parent-Child Groups & Node Resizer",
            "Drag any group container to move its children together, or drag the bottom-right blue corner grip to resize it.",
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

impl Dashboard for SubflowsSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Subflows";
    const DESCRIPTION: &'static str =
        "Nested subflow group containers with layered z-index and cross-group edges";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's Sub Flows / Grouping example with parent containers, nested groups, and external connections.",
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
                .card_nodes()
                .bg_pattern(BackgroundPattern::Dots)
                .node_renderer("group_blue", |node, _w, cx| {
                    render_group_box(node, ACCENT_BLUE, cx)
                })
                .node_renderer("group_violet", |node, _w, cx| {
                    render_group_box(node, ACCENT_VIOLET, cx)
                })
                .node_renderer("group_emerald", |node, _w, cx| {
                    render_group_box(node, ACCENT_EMERALD, cx)
                })
                .node_renderer("child_blue", |node, _w, cx| {
                    render_accent_node(node, ACCENT_BLUE, "GROUP A", None, cx)
                })
                .node_renderer("child_violet", |node, _w, cx| {
                    render_accent_node(node, ACCENT_VIOLET, "GROUP B", None, cx)
                })
                .node_renderer("child_emerald", |node, _w, cx| {
                    render_accent_node(node, ACCENT_EMERALD, "SUBFLOW B.2", None, cx)
                })
                .node_renderer("external", |node, _w, cx| {
                    render_accent_node(node, ACCENT_AMBER, "EXTERNAL", Some("Outside groups"), cx)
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
            next_child_num: 3,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let add_btn = action::toolbar_button(
            "subflows-add-shard",
            IconName::Plus,
            "Add a worker shard inside Group B",
            (Intent::Neutral, false),
            cx,
        )
        .label("Add Shard")
        .on_click(cx.listener(|this, _, _, cx| {
            this.add_worker_shard(cx);
        }));

        let reset_btn = action::toolbar_button(
            "subflows-reset",
            IconName::RotateCcw,
            "Reset subflows graph",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset")
        .on_click(cx.listener(|this, _, _, cx| {
            this.reset(cx);
        }));

        Some(h_flex().gap_1().child(add_btn).child(reset_btn).into_any_element())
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
