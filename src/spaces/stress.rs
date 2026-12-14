//! Stress Test Space: recreates React Flow's Stress Test example with
//! selectable graph sizes (100 / 400 / 1,000 nodes), viewport culling,
//! minimap, and a Shuffle Positions action.

use gpui_flow::{
    BackgroundPattern, EdgeType, FlowEdge, FlowNode, FlowPoint, HandleDef, HandlePosition,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    px, rgb,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, FlowSpaceCore, STANDARD_KEYS, render_accent_node, tb,
};

pub const ID: &str = "stress";

#[derive(Clone, Copy, PartialEq, Eq)]
enum GridScale {
    Small,
    Medium,
    Large,
}

impl GridScale {
    fn dims(self) -> (usize, usize) {
        match self {
            Self::Small => (10, 10),
            Self::Medium => (20, 20),
            Self::Large => (40, 25),
        }
    }

    fn count(self) -> usize {
        let (cols, rows) = self.dims();
        cols * rows
    }

    fn next(self) -> Self {
        match self {
            Self::Small => Self::Medium,
            Self::Medium => Self::Large,
            Self::Large => Self::Small,
        }
    }
}

pub struct StressSpace {
    core: FlowSpaceCore,
    scale: GridScale,
    shuffle_seed: u64,
    search_input: Entity<InputState>,
    _search_sub: Subscription,
}

impl StressSpace {
    fn build_grid(scale: GridScale) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let (cols, rows) = scale.dims();
        let mut nodes = Vec::with_capacity(cols * rows);
        let mut edges = Vec::with_capacity(cols * rows);

        for r in 0..rows {
            for c in 0..cols {
                let idx = r * cols + c;
                let id = format!("s-{idx}");
                let kind = ["cell_a", "cell_b", "cell_c"][(r + c) % 3];
                nodes.push(
                    FlowNode::new(id.clone(), c as f32 * 210.0, r as f32 * 96.0)
                        .label(format!("Node {idx}"))
                        .node_type(kind)
                        .size(145.0, 52.0)
                        .handles(vec![
                            HandleDef::target(HandlePosition::Left),
                            HandleDef::source(HandlePosition::Right),
                        ]),
                );
                if c + 1 < cols {
                    edges.push(
                        FlowEdge::new(format!("e-{idx}-h"), id, format!("s-{}", idx + 1))
                            .edge_type(EdgeType::Straight)
                            .color(ACCENT_BLUE)
                            .stroke_width(1.5),
                    );
                }
            }
        }
        (nodes, edges)
    }

    fn set_scale(&mut self, scale: GridScale, cx: &mut Context<Self>) {
        self.scale = scale;
        let (nodes, edges) = Self::build_grid(scale);
        self.core.reset_graph(nodes, edges, true, cx);
        cx.notify();
    }

    fn shuffle_positions(&mut self, cx: &mut Context<Self>) {
        self.shuffle_seed = self
            .shuffle_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        let mut seed = self.shuffle_seed;
        let (cols, rows) = self.scale.dims();
        let (max_x, max_y) = (cols as f32 * 210.0, rows as f32 * 96.0);

        self.core.state.update(cx, |state, cx| {
            state.push_undo();
            for node in &mut state.nodes {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let rx = ((seed >> 33) as f32) / (u32::MAX as f32);
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let ry = ((seed >> 33) as f32) / (u32::MAX as f32);
                node.position = FlowPoint::new(rx * max_x, ry * max_y);
            }
            cx.notify();
        });
        cx.notify();
    }

    fn focus_matching_node(&mut self, cx: &mut Context<Self>) {
        let query = self
            .search_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        if query.is_empty() {
            return;
        }
        self.core.state.update(cx, |state, cx| {
            let matched = state
                .nodes
                .iter()
                .find(|n| {
                    n.id.to_ascii_lowercase().contains(&query)
                        || n.label.to_ascii_lowercase().contains(&query)
                })
                .map(|n| n.id.clone());
            if let Some(id) = matched
                && state.focus_node_animated(&id, 1.15, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT, 320)
            {
                cx.notify();
            }
        });
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for StressSpace {}

impl Focusable for StressSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for StressSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let detail = format!(
            "Showing {} nodes. Pan, zoom, switch grid scale (100 / 400 / 1,000), or Shuffle Positions.",
            self.scale.count()
        );
        self.core.render_canvas(
            Self::ID,
            "Stress Test (Viewport Culling)",
            &detail,
            |_, _| None,
            cx,
        )
    }
}

impl Dashboard for StressSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Stress Test";
    const DESCRIPTION: &'static str = "Large-scale graph stress test (100 to 1,000 nodes) with viewport culling and position shuffling";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's Stress Test example to benchmark viewport culling, panning, zooming, and batch position updates.",
            ..Default::default()
        }
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scale = GridScale::Small;
        let (nodes, edges) = Self::build_grid(scale);
        let search_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Find node (e.g. 42)");
            input.set_value("42", window, cx);
            input
        });
        let search_sub = cx.subscribe(
            &search_input,
            |this, _, event: &InputEvent, cx| match event {
                InputEvent::PressEnter { .. } => this.focus_matching_node(cx),
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {}
            },
        );

        let core = FlowSpaceCore::new(
            nodes,
            edges,
            |s| {
                s.min_zoom = 0.1;
                s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            },
            |mut graph, state| {
                graph = graph.card_nodes().bg_pattern(BackgroundPattern::Dots);
                for (kind, accent, badge) in [
                    ("cell_a", ACCENT_BLUE, "BATCH A"),
                    ("cell_b", ACCENT_EMERALD, "BATCH B"),
                    ("cell_c", ACCENT_VIOLET, "BATCH C"),
                ] {
                    let st = state.clone();
                    graph = graph.node_renderer(kind, move |node, _w, cx| {
                        render_lod_node(node, accent, badge, st.read(cx).viewport.zoom, cx)
                    });
                }
                let st = state.clone();
                graph.default_renderer(move |node, _w, cx| {
                    render_lod_node(node, ACCENT_CYAN, "NODE", st.read(cx).viewport.zoom, cx)
                })
            },
            cx,
        );

        Self {
            core,
            scale,
            shuffle_seed: 0x517cc1b727220a95,
            search_input,
            _search_sub: search_sub,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        Some(
            h_flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .w(px(140.0))
                        .child(Input::new(&self.search_input).small()),
                )
                .child(tb(
                    "stress-jump",
                    IconName::Crosshair,
                    "Focus Node",
                    "Select and zoom directly to the matching node",
                    false,
                    Self::focus_matching_node,
                    cx,
                ))
                .child(tb(
                    "stress-scale",
                    IconName::Layers,
                    format!("Nodes: {}", self.scale.count()),
                    "Cycle node count (100 / 400 / 1000)",
                    false,
                    |this, cx| {
                        let next = this.scale.next();
                        this.set_scale(next, cx);
                    },
                    cx,
                ))
                .child(tb(
                    "stress-shuffle",
                    IconName::Shuffle,
                    "Shuffle",
                    "Randomize all node positions",
                    false,
                    Self::shuffle_positions,
                    cx,
                ))
                .child(tb(
                    "stress-reset",
                    IconName::RotateCcw,
                    "Reset Grid",
                    "Reset grid layout",
                    false,
                    |this, cx| this.set_scale(this.scale, cx),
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
        self.set_scale(self.scale, cx);
    }
}

/// Contextual Zoom (LOD): renders compact minimalist pills below 75% zoom and
/// full detail cards with flow coordinates at >= 75% zoom.
fn render_lod_node(node: &FlowNode, accent: u32, badge: &str, zoom: f32, cx: &App) -> AnyElement {
    if zoom < 0.75 {
        let tokens = Tokens::current(cx);
        h_flex()
            .size_full()
            .px_2()
            .rounded_lg()
            .bg(tokens.pane)
            .overflow_hidden()
            .items_center()
            .gap_1p5()
            .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(rgb(accent)))
            .child(
                div()
                    .text_xs()
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element()
    } else {
        let coords = format!(
            "({:.0}, {:.0}) · LOD full",
            node.position.x, node.position.y
        );
        render_accent_node(node, accent, badge, Some(&coords), cx)
    }
}
