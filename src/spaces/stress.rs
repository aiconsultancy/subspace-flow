//! Stress Test Space: recreates React Flow's Stress Test example with
//! selectable graph sizes (100 / 400 / 1,000 nodes), viewport culling,
//! minimap, and a Shuffle Positions action.

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowPoint, FlowState,
    HandleDef, HandlePosition, Minimap,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div, px,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, render_accent_node, sync_flow_theme,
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
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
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
                let x = c as f32 * 210.0;
                let y = r as f32 * 96.0;
                let kind = match (r + c) % 3 {
                    0 => "cell_a",
                    1 => "cell_b",
                    _ => "cell_c",
                };

                nodes.push(
                    FlowNode::new(id.clone(), x, y)
                        .label(format!("Node {idx}"))
                        .node_type(kind)
                        .size(145.0, 52.0)
                        .handles(vec![
                            HandleDef::target(HandlePosition::Left),
                            HandleDef::source(HandlePosition::Right),
                        ]),
                );

                if c + 1 < cols {
                    let next_id = format!("s-{}", idx + 1);
                    edges.push(
                        FlowEdge::new(format!("e-{idx}-h"), id.clone(), next_id)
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
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            cx.notify();
        });
        cx.notify();
    }

    fn shuffle_positions(&mut self, cx: &mut Context<Self>) {
        self.shuffle_seed = self.shuffle_seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut seed = self.shuffle_seed;
        let (cols, rows) = self.scale.dims();
        let max_x = (cols as f32) * 210.0;
        let max_y = (rows as f32) * 96.0;

        self.state.update(cx, |state, cx| {
            state.push_undo();
            for node in &mut state.nodes {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let rx = ((seed >> 33) as f32) / (u32::MAX as f32);
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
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
        self.state.update(cx, |state, cx| {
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
        self.focus.clone()
    }
}

impl Render for StressSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let count = self.scale.count();
        let banner = info_banner(
            "Stress Test (Viewport Culling)",
            &format!("Showing {count} nodes. Pan, zoom, switch grid scale (100 / 400 / 1,000), or Shuffle Positions."),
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

impl Dashboard for StressSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Stress Test";
    const DESCRIPTION: &'static str =
        "Large-scale graph stress test (100 to 1,000 nodes) with viewport culling and position shuffling";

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
        let search_sub = cx.subscribe(&search_input, |this, _, event: &InputEvent, cx| {
            match event {
                InputEvent::PressEnter { .. } => this.focus_matching_node(cx),
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {}
            }
        });

        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.1;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let st_a = state.clone();
        let st_b = state.clone();
        let st_c = state.clone();
        let st_d = state.clone();
        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .card_nodes()
                .bg_pattern(BackgroundPattern::Dots)
                .node_renderer("cell_a", move |node, _w, cx| {
                    render_lod_node(node, ACCENT_BLUE, "BATCH A", st_a.read(cx).viewport.zoom, cx)
                })
                .node_renderer("cell_b", move |node, _w, cx| {
                    render_lod_node(
                        node,
                        ACCENT_EMERALD,
                        "BATCH B",
                        st_b.read(cx).viewport.zoom,
                        cx,
                    )
                })
                .node_renderer("cell_c", move |node, _w, cx| {
                    render_lod_node(
                        node,
                        ACCENT_VIOLET,
                        "BATCH C",
                        st_c.read(cx).viewport.zoom,
                        cx,
                    )
                })
                .default_renderer(move |node, _w, cx| {
                    render_lod_node(node, ACCENT_CYAN, "NODE", st_d.read(cx).viewport.zoom, cx)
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
        let count_label = format!("Nodes: {}", self.scale.count());
        let scale_btn = action::toolbar_button(
            "stress-scale",
            IconName::Layers,
            "Cycle node count (100 / 400 / 1000)",
            (Intent::Neutral, false),
            cx,
        )
        .label(count_label)
        .on_click(cx.listener(|this, _, _, cx| {
            let next = this.scale.next();
            this.set_scale(next, cx);
        }));

        let shuffle_btn = action::toolbar_button(
            "stress-shuffle",
            IconName::Shuffle,
            "Randomize all node positions",
            (Intent::Neutral, false),
            cx,
        )
        .label("Shuffle")
        .on_click(cx.listener(|this, _, _, cx| {
            this.shuffle_positions(cx);
        }));

        let reset_btn = action::toolbar_button(
            "stress-reset",
            IconName::RotateCcw,
            "Reset grid layout",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset Grid")
        .on_click(cx.listener(|this, _, _, cx| {
            this.set_scale(this.scale, cx);
        }));

        let search_box = div()
            .w(px(140.0))
            .child(Input::new(&self.search_input).small());

        let jump_btn = action::toolbar_button(
            "stress-jump",
            IconName::Crosshair,
            "Select and zoom directly to the matching node",
            (Intent::Neutral, false),
            cx,
        )
        .label("Focus Node")
        .on_click(cx.listener(|this, _, _, cx| {
            this.focus_matching_node(cx);
        }));

        Some(
            h_flex()
                .items_center()
                .gap_1()
                .child(search_box)
                .child(jump_btn)
                .child(scale_btn)
                .child(shuffle_btn)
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
        self.set_scale(self.scale, cx);
    }
}

/// Contextual Zoom (LOD): renders compact minimalist pills below 75% zoom and
/// full detail cards with flow coordinates at >= 75% zoom.
fn render_lod_node(
    node: &FlowNode,
    accent: u32,
    badge: &str,
    zoom: f32,
    cx: &App,
) -> AnyElement {
    if zoom < 0.75 {
        let tokens = subspace_framework::dashboard::Tokens::current(cx);
        gpui_kit::div()
            .size_full()
            .px_2()
            .rounded_lg()
            .bg(tokens.pane)
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                gpui_kit::div()
                    .w(gpui_kit::px(6.0))
                    .h(gpui_kit::px(6.0))
                    .rounded_full()
                    .bg(gpui_kit::rgb(accent)),
            )
            .child(
                gpui_kit::div()
                    .text_xs()
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element()
    } else {
        let coords = format!("({:.0}, {:.0}) · LOD full", node.position.x, node.position.y);
        render_accent_node(node, accent, badge, Some(&coords), cx)
    }
}
