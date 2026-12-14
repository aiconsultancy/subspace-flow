//! Subflows & Grouping Space: recreates React Flow's Sub Flows / Nested
//! Group containers using z-index layering, visual group panels, child nodes,
//! and cross-group connections.

use gpui_flow::{BackgroundPattern, EdgeType, FlowEdge, FlowNode, HandleDef, HandlePosition};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div, px, rgb,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, FlowSpaceCore, SRC_B,
    SRC_R, STANDARD_KEYS, TGT_L, TGT_T, build_nodes, node_display_label, register_accent_renderers,
    tb,
};

pub const ID: &str = "subflows";

pub struct SubflowsSpace {
    core: FlowSpaceCore,
    next_child_num: usize,
}

impl SubflowsSpace {
    fn group_node(
        id: &str,
        (x, y, w, h): (f32, f32, f32, f32),
        label: &str,
        kind: &str,
        z: i32,
        parent: Option<&str>,
    ) -> FlowNode {
        let mut n = FlowNode::new(id, x, y)
            .label(label)
            .node_type(kind)
            .size(w, h)
            .z_index(z)
            .resizable(true);
        n.width = Some(w);
        n.height = Some(h);
        n.connectable = false;
        if let Some(p) = parent {
            n = n.parent(p);
        }
        n
    }

    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut group_a = Self::group_node(
            "group-a",
            (40.0, 40.0, 320.0, 310.0),
            "Group A · Ingestion Cluster",
            "group_blue",
            -10,
            None,
        );
        group_a.selected = true;
        let mut nodes = vec![
            group_a,
            Self::group_node(
                "group-b",
                (440.0, 40.0, 370.0, 350.0),
                "Group B · Compute Subflow",
                "group_violet",
                -10,
                None,
            ),
            Self::group_node(
                "group-b-inner",
                (468.0, 175.0, 314.0, 190.0),
                "Nested Sub-Group B.2",
                "group_emerald",
                -5,
                Some("group-b"),
            ),
        ];
        let children = build_nodes(&[
            (
                "a1",
                72.,
                96.,
                165.,
                56.,
                "HTTP Ingest",
                "child_blue",
                &[SRC_B, SRC_R],
            ),
            (
                "a2",
                72.,
                220.,
                185.,
                56.,
                "Schema Validator",
                "child_blue",
                &[TGT_T, SRC_R],
            ),
            (
                "b1",
                490.,
                92.,
                160.,
                56.,
                "Dispatcher",
                "child_violet",
                &[TGT_L, SRC_B],
            ),
            (
                "b2",
                490.,
                232.,
                150.,
                56.,
                "Worker Shard 1",
                "child_emerald",
                &[TGT_T, SRC_R],
            ),
            (
                "b3",
                665.,
                232.,
                150.,
                56.,
                "Worker Shard 2",
                "child_emerald",
                &[TGT_L, SRC_R],
            ),
            (
                "ext-out",
                880.,
                180.,
                185.,
                58.,
                "External Warehouse",
                "external",
                &[TGT_L],
            ),
        ]);
        let meta = [
            (1, Some("group-a")),
            (1, Some("group-a")),
            (1, Some("group-b")),
            (2, Some("group-b-inner")),
            (2, Some("group-b-inner")),
            (1, None),
        ];
        for (mut n, (z, parent)) in children.into_iter().zip(meta) {
            n = n.z_index(z);
            if let Some(p) = parent {
                n = n.parent(p);
            }
            nodes.push(n);
        }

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
        let y_offset = 296.0 + ((num - 3) as f32 * 68.0);
        self.core.state.update(cx, |state, cx| {
            state.push_undo();
            state.nodes.push(
                FlowNode::new(id.clone(), 570.0, y_offset)
                    .label(format!("Worker Shard {num}"))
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
        self.core.reset_graph(nodes, edges, true, cx);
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
        self.core.focus.clone()
    }
}

impl Render for SubflowsSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.core.render_canvas(
            Self::ID,
            "Subflows · Parent-Child Groups & Node Resizer",
            "Drag any group container to move its children together, or drag the bottom-right blue corner grip to resize it.",
            |_, _| None,
            cx,
        )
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
        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |mut graph, _| {
                graph = graph.card_nodes().bg_pattern(BackgroundPattern::Dots);
                for (kind, accent) in [
                    ("group_blue", ACCENT_BLUE),
                    ("group_violet", ACCENT_VIOLET),
                    ("group_emerald", ACCENT_EMERALD),
                ] {
                    graph = graph.node_renderer(kind, move |node, _w, cx| {
                        render_group_box(node, accent, cx)
                    });
                }
                register_accent_renderers(
                    graph,
                    &[
                        ("child_blue", ACCENT_BLUE, "GROUP A", None),
                        ("child_violet", ACCENT_VIOLET, "GROUP B", None),
                        ("child_emerald", ACCENT_EMERALD, "SUBFLOW B.2", None),
                        ("external", ACCENT_AMBER, "EXTERNAL", Some("Outside groups")),
                    ],
                )
            },
            cx,
        );
        Self {
            core,
            next_child_num: 3,
        }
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
                    "subflows-add-shard",
                    IconName::Plus,
                    "Add Shard",
                    "Add a worker shard inside Group B",
                    false,
                    Self::add_worker_shard,
                    cx,
                ))
                .child(tb(
                    "subflows-reset",
                    IconName::RotateCcw,
                    "Reset",
                    "Reset subflows graph",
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
