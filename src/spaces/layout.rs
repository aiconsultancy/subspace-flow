//! Graph-driven hierarchical layout with cycle condensation and four orientations.

use std::collections::{HashMap, VecDeque};

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowPoint, FlowState,
    HandleDef, HandlePosition, HandleType, Minimap,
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
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, render_accent_node, sync_flow_theme,
};
use crate::inspector::render_inspector;

pub const ID: &str = "layout";

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayoutDirection {
    TopBottom,
    LeftRight,
    BottomTop,
    RightLeft,
}

struct NodeSpec {
    id: &'static str,
    label: &'static str,
    kind: &'static str,
    is_root: bool,
    is_leaf: bool,
}

const DAG_NODES: &[NodeSpec] = &[
    NodeSpec {
        id: "1",
        label: "API Request",
        kind: "input",
        is_root: true,
        is_leaf: false,
    },
    NodeSpec {
        id: "2",
        label: "Auth Check",
        kind: "stage",
        is_root: false,
        is_leaf: false,
    },
    NodeSpec {
        id: "3",
        label: "Rate Limiter",
        kind: "stage",
        is_root: false,
        is_leaf: false,
    },
    NodeSpec {
        id: "4",
        label: "Load Profile",
        kind: "worker",
        is_root: false,
        is_leaf: false,
    },
    NodeSpec {
        id: "5",
        label: "Query Cache",
        kind: "worker",
        is_root: false,
        is_leaf: false,
    },
    NodeSpec {
        id: "6",
        label: "Audit Log",
        kind: "sink",
        is_root: false,
        is_leaf: true,
    },
    NodeSpec {
        id: "7",
        label: "Aggregate",
        kind: "merge",
        is_root: false,
        is_leaf: false,
    },
    NodeSpec {
        id: "8",
        label: "JSON Response",
        kind: "output",
        is_root: false,
        is_leaf: true,
    },
];

const DAG_EDGES: &[(&str, &str, &str)] = &[
    ("e1-2", "1", "2"),
    ("e1-3", "1", "3"),
    ("e2-4", "2", "4"),
    ("e2-5", "2", "5"),
    ("e3-5", "3", "5"),
    ("e3-6", "3", "6"),
    ("e4-7", "4", "7"),
    ("e5-7", "5", "7"),
    ("e7-8", "7", "8"),
];

pub struct LayoutSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    direction: LayoutDirection,
    animated: bool,
    show_inspector: bool,
}

fn layout_nodes(nodes: &mut [FlowNode], edges: &[FlowEdge], direction: LayoutDirection) {
    let count = nodes.len();
    let indices: HashMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.clone(), index))
        .collect();
    let mut outgoing = vec![Vec::new(); count];
    let mut incoming = vec![Vec::new(); count];
    for edge in edges {
        let Some(&source) = indices.get(&edge.source) else {
            continue;
        };
        let Some(&target) = indices.get(&edge.target) else {
            continue;
        };
        outgoing[source].push(target);
        incoming[target].push(source);
    }
    // Iterative Kosaraju avoids both a reachability matrix and stack overflow on long chains.
    let mut visited = vec![false; count];
    let mut order = Vec::with_capacity(count);
    for root in 0..count {
        if visited[root] {
            continue;
        }
        visited[root] = true;
        let mut stack = vec![(root, 0)];
        while let Some((node, next)) = stack.last_mut() {
            if *next < outgoing[*node].len() {
                let child = outgoing[*node][*next];
                *next += 1;
                if !visited[child] {
                    visited[child] = true;
                    stack.push((child, 0));
                }
            } else {
                order.push(*node);
                stack.pop();
            }
        }
    }
    let mut component = vec![usize::MAX; count];
    let mut components = 0;
    for root in order.into_iter().rev() {
        if component[root] != usize::MAX {
            continue;
        }
        component[root] = components;
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            for &parent in &incoming[node] {
                if component[parent] == usize::MAX {
                    component[parent] = components;
                    stack.push(parent);
                }
            }
        }
        components += 1;
    }
    let mut dag = vec![Vec::new(); components];
    let mut indegree = vec![0usize; components];
    for (source, targets) in outgoing.iter().enumerate() {
        for &target in targets {
            let (source, target) = (component[source], component[target]);
            if source != target {
                dag[source].push(target);
                indegree[target] += 1;
            }
        }
    }
    let mut ranks = vec![0usize; components];
    let mut ready: VecDeque<_> = (0..components)
        .filter(|&node| indegree[node] == 0)
        .collect();
    while let Some(source) = ready.pop_front() {
        for &target in &dag[source] {
            ranks[target] = ranks[target].max(ranks[source] + 1);
            indegree[target] -= 1;
            if indegree[target] == 0 {
                ready.push_back(target);
            }
        }
    }
    let horizontal = match direction {
        LayoutDirection::LeftRight | LayoutDirection::RightLeft => true,
        LayoutDirection::TopBottom | LayoutDirection::BottomTop => false,
    };
    let reverse = match direction {
        LayoutDirection::BottomTop | LayoutDirection::RightLeft => true,
        LayoutDirection::TopBottom | LayoutDirection::LeftRight => false,
    };
    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    let size = |node: &FlowNode| {
        let width = node
            .width
            .or_else(|| node.measured_width.map(|value| value.as_f32()))
            .unwrap_or(165.0);
        let height = node
            .height
            .or_else(|| node.measured_height.map(|value| value.as_f32()))
            .unwrap_or(56.0);
        if horizontal {
            (width, height)
        } else {
            (height, width)
        }
    };
    let mut depths = vec![0.0f32; max_rank + 1];
    let mut widths = vec![0.0f32; max_rank + 1];
    for (index, node) in nodes.iter().enumerate() {
        let rank = ranks[component[index]];
        let (depth, width) = size(node);
        depths[rank] = depths[rank].max(depth);
        widths[rank] += width + 48.0;
    }
    let total_depth: f32 = depths.iter().sum::<f32>() + max_rank as f32 * 72.0;
    let max_width = widths.iter().copied().fold(0.0f32, f32::max);
    let mut offsets = vec![0.0; max_rank + 1];
    for rank in 1..=max_rank {
        offsets[rank] = offsets[rank - 1] + depths[rank - 1] + 72.0;
    }
    let mut slots: Vec<_> = widths
        .iter()
        .map(|width| 40.0 + (max_width - width) / 2.0)
        .collect();
    let (target, source) = match direction {
        LayoutDirection::TopBottom => (HandlePosition::Top, HandlePosition::Bottom),
        LayoutDirection::BottomTop => (HandlePosition::Bottom, HandlePosition::Top),
        LayoutDirection::LeftRight => (HandlePosition::Left, HandlePosition::Right),
        LayoutDirection::RightLeft => (HandlePosition::Right, HandlePosition::Left),
    };
    for (index, node) in nodes.iter_mut().enumerate() {
        let rank = ranks[component[index]];
        let (depth, width) = size(node);
        let position = 40.0
            + if reverse {
                total_depth - offsets[rank] - depth
            } else {
                offsets[rank]
            };
        node.position = if horizontal {
            FlowPoint::new(position, slots[rank])
        } else {
            FlowPoint::new(slots[rank], position)
        };
        slots[rank] += width + 48.0;
        for handle in &mut node.handles {
            handle.position = match handle.handle_type {
                HandleType::Source => source,
                HandleType::Target => target,
            };
        }
    }
}

impl LayoutSpace {
    fn handles_for(spec: &NodeSpec, direction: LayoutDirection) -> Vec<HandleDef> {
        let (target_pos, source_pos) = match direction {
            LayoutDirection::TopBottom => (HandlePosition::Top, HandlePosition::Bottom),
            LayoutDirection::LeftRight => (HandlePosition::Left, HandlePosition::Right),
            LayoutDirection::BottomTop => (HandlePosition::Bottom, HandlePosition::Top),
            LayoutDirection::RightLeft => (HandlePosition::Right, HandlePosition::Left),
        };
        let mut handles = Vec::new();
        if !spec.is_root {
            handles.push(HandleDef::target(target_pos));
        }
        if !spec.is_leaf {
            handles.push(HandleDef::source(source_pos));
        }
        handles
    }

    fn build_graph(direction: LayoutDirection, animated: bool) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut nodes = DAG_NODES
            .iter()
            .map(|spec| {
                FlowNode::new(spec.id, 0.0, 0.0)
                    .label(spec.label)
                    .node_type(spec.kind)
                    .size(165.0, 56.0)
                    .handles(Self::handles_for(spec, direction))
            })
            .collect::<Vec<_>>();

        let edges = DAG_EDGES
            .iter()
            .map(|(id, src, dst)| {
                FlowEdge::new(*id, *src, *dst)
                    .edge_type(EdgeType::SmoothStep {
                        border_radius: 12.0,
                        offset: 20.0,
                    })
                    .animated(animated)
                    .color(ACCENT_BLUE)
                    .stroke_width(2.0)
            })
            .collect::<Vec<_>>();

        layout_nodes(&mut nodes, &edges, direction);
        (nodes, edges)
    }

    fn apply_direction(&mut self, direction: LayoutDirection, cx: &mut Context<Self>) {
        self.direction = direction;
        self.state.update(cx, |state, cx| {
            state.push_undo();
            layout_nodes(&mut state.nodes, &state.edges, direction);
            state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            cx.notify();
        });
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for LayoutSpace {}

impl Focusable for LayoutSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for LayoutSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let dir_text = match self.direction {
            LayoutDirection::TopBottom => "Vertical (Top -> Bottom)",
            LayoutDirection::LeftRight => "Horizontal (Left -> Right)",
            LayoutDirection::BottomTop => "Vertical (Bottom -> Top)",
            LayoutDirection::RightLeft => "Horizontal (Right -> Left)",
        };
        let banner = info_banner(
            "Hierarchical Auto-Layout",
            &format!(
                "Current orientation: {dir_text}. Layout follows current connections; cycles share a rank. Edits are preserved."
            ),
            &tokens,
        );

        let mut root = h_flex()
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
            root = root.child(render_inspector(&self.state, &tokens, cx));
        }

        root
    }
}

impl Dashboard for LayoutSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Auto Layout";
    const DESCRIPTION: &'static str = "Graph-driven hierarchical layout in four orientations, preserving edits and handling cycles";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Hierarchical layout follows current connections in four orientations. Cycles share ranks and graph edits are preserved.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let direction = LayoutDirection::LeftRight;
        let animated = true;
        let (nodes, edges) = Self::build_graph(direction, animated);

        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .node_renderer("input", |node, _w, cx| {
                    render_accent_node(node, ACCENT_EMERALD, "ENTRY", None, cx)
                })
                .node_renderer("stage", |node, _w, cx| {
                    render_accent_node(node, ACCENT_BLUE, "MIDDLEWARE", None, cx)
                })
                .node_renderer("worker", |node, _w, cx| {
                    render_accent_node(node, ACCENT_VIOLET, "WORKER", None, cx)
                })
                .node_renderer("merge", |node, _w, cx| {
                    render_accent_node(node, ACCENT_AMBER, "JOIN", None, cx)
                })
                .node_renderer("sink", |node, _w, cx| {
                    render_accent_node(node, ACCENT_ROSE, "AUDIT", None, cx)
                })
                .node_renderer("output", |node, _w, cx| {
                    render_accent_node(node, ACCENT_EMERALD, "OUTPUT", None, cx)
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
            direction,
            animated,
            show_inspector: false,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let is_tb = self.direction == LayoutDirection::TopBottom;

        let tb_btn = action::toolbar_button(
            "layout-tb",
            IconName::ArrowDown,
            "Top to Bottom vertical layout",
            (Intent::Neutral, false),
            cx,
        )
        .label("Vertical (TB)")
        .latched(is_tb)
        .on_click(cx.listener(|this, _, _, cx| {
            this.apply_direction(LayoutDirection::TopBottom, cx);
        }));

        let lr_btn = action::toolbar_button(
            "layout-lr",
            IconName::ArrowRight,
            "Left to Right horizontal layout",
            (Intent::Neutral, false),
            cx,
        )
        .label("Horizontal (LR)")
        .latched(self.direction == LayoutDirection::LeftRight)
        .on_click(cx.listener(|this, _, _, cx| {
            this.apply_direction(LayoutDirection::LeftRight, cx);
        }));

        let bt_btn = action::toolbar_button(
            "layout-bt",
            IconName::ArrowUp,
            "Bottom to Top layout",
            (Intent::Neutral, false),
            cx,
        )
        .label("BT")
        .latched(self.direction == LayoutDirection::BottomTop)
        .on_click(cx.listener(|this, _, _, cx| {
            this.apply_direction(LayoutDirection::BottomTop, cx);
        }));
        let rl_btn = action::toolbar_button(
            "layout-rl",
            IconName::ArrowLeft,
            "Right to Left layout",
            (Intent::Neutral, false),
            cx,
        )
        .label("RL")
        .latched(self.direction == LayoutDirection::RightLeft)
        .on_click(cx.listener(|this, _, _, cx| {
            this.apply_direction(LayoutDirection::RightLeft, cx);
        }));

        let animate_btn = action::toolbar_button(
            "layout-animate",
            IconName::Play,
            "Toggle animated data flow along edges",
            (Intent::Neutral, false),
            cx,
        )
        .label("Animate")
        .latched(self.animated)
        .on_click(cx.listener(|this, _, _, cx| {
            this.animated = !this.animated;
            let animated = this.animated;
            this.state.update(cx, |state, cx| {
                for edge in &mut state.edges {
                    edge.animated = animated;
                }
                cx.notify();
            });
            cx.notify();
        }));

        let inspector_btn = action::toolbar_button(
            "layout-inspector",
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

        Some(
            h_flex()
                .gap_1()
                .child(tb_btn)
                .child(lr_btn)
                .child(bt_btn)
                .child(rl_btn)
                .child(animate_btn)
                .child(inspector_btn)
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
        self.apply_direction(self.direction, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_handles_large_chains_and_cycles_without_recursive_or_dense_traversal() {
        let mut nodes: Vec<_> = (0..10_000)
            .map(|index| FlowNode::new(format!("n{index}"), 0.0, 0.0))
            .collect();
        let mut edges: Vec<_> = (1..10_000)
            .map(|index| {
                FlowEdge::new(
                    format!("e{index}"),
                    format!("n{}", index - 1),
                    format!("n{index}"),
                )
            })
            .collect();
        layout_nodes(&mut nodes, &edges, LayoutDirection::LeftRight);
        assert!(
            nodes
                .windows(2)
                .all(|pair| pair[0].position.x < pair[1].position.x)
        );
        edges.push(FlowEdge::new("back", "n9999", "n9000"));
        layout_nodes(&mut nodes, &edges, LayoutDirection::LeftRight);
        assert!(
            nodes[9000..]
                .iter()
                .all(|node| node.position.x == nodes[9000].position.x)
        );
        assert!(nodes[8999].position.x < nodes[9000].position.x);
    }

    #[test]
    fn layout_uses_edited_graph_and_keeps_cycle_members_together() {
        let mut nodes = vec![
            FlowNode::new("a", 0.0, 0.0)
                .label("Edited")
                .size(300.0, 90.0),
            FlowNode::new("b", 0.0, 0.0),
            FlowNode::new("c", 0.0, 0.0),
            FlowNode::new("added", 0.0, 0.0),
        ];
        nodes[0].handles = vec![HandleDef::source(HandlePosition::Bottom).id("custom")];
        let edges = vec![
            FlowEdge::new("edited", "c", "a"),
            FlowEdge::new("cycle-1", "a", "b"),
            FlowEdge::new("cycle-2", "b", "a"),
            FlowEdge::new("added-edge", "b", "added"),
        ];
        for direction in [
            LayoutDirection::LeftRight,
            LayoutDirection::RightLeft,
            LayoutDirection::TopBottom,
            LayoutDirection::BottomTop,
        ] {
            layout_nodes(&mut nodes, &edges, direction);
            assert_eq!(nodes[0].label.as_ref(), "Edited");
            assert_eq!(nodes[0].handles[0].id.as_deref(), Some("custom"));
            assert_eq!(edges[0].id.as_ref(), "edited");
            let axis = |node: &FlowNode| match direction {
                LayoutDirection::LeftRight | LayoutDirection::RightLeft => node.position.x,
                LayoutDirection::TopBottom | LayoutDirection::BottomTop => node.position.y,
            };
            let forward = match direction {
                LayoutDirection::LeftRight | LayoutDirection::TopBottom => 1.0,
                LayoutDirection::RightLeft | LayoutDirection::BottomTop => -1.0,
            };
            assert!(forward * axis(&nodes[2]) < forward * axis(&nodes[0]));
            assert!(forward * axis(&nodes[0]) < forward * axis(&nodes[3]));
            assert_ne!(nodes[0].position, nodes[1].position);
        }
    }
}
