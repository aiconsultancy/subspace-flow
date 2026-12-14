//! Graph-driven hierarchical layout with cycle condensation and four orientations.

use std::collections::{HashMap, VecDeque};

use gpui_flow::{
    BackgroundPattern, EdgeType, FlowEdge, FlowNode, FlowPoint, HandleDef, HandlePosition,
    HandleType,
};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, FlowSpaceCore, STANDARD_KEYS,
    register_accent_renderers, tb,
};

pub const ID: &str = "layout";

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayoutDirection {
    TopBottom,
    LeftRight,
    BottomTop,
    RightLeft,
}

const DAG_NODES: &[(&str, &str, &str, bool, bool)] = &[
    ("1", "API Request", "input", true, false),
    ("2", "Auth Check", "stage", false, false),
    ("3", "Rate Limiter", "stage", false, false),
    ("4", "Load Profile", "worker", false, false),
    ("5", "Query Cache", "worker", false, false),
    ("6", "Audit Log", "sink", false, true),
    ("7", "Aggregate", "merge", false, false),
    ("8", "JSON Response", "output", false, true),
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
    core: FlowSpaceCore,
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
    fn handles_for(is_root: bool, is_leaf: bool, direction: LayoutDirection) -> Vec<HandleDef> {
        let (target_pos, source_pos) = match direction {
            LayoutDirection::TopBottom => (HandlePosition::Top, HandlePosition::Bottom),
            LayoutDirection::LeftRight => (HandlePosition::Left, HandlePosition::Right),
            LayoutDirection::BottomTop => (HandlePosition::Bottom, HandlePosition::Top),
            LayoutDirection::RightLeft => (HandlePosition::Right, HandlePosition::Left),
        };
        let mut handles = Vec::new();
        if !is_root {
            handles.push(HandleDef::target(target_pos));
        }
        if !is_leaf {
            handles.push(HandleDef::source(source_pos));
        }
        handles
    }

    fn build_graph(direction: LayoutDirection, animated: bool) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut nodes = DAG_NODES
            .iter()
            .map(|&(id, label, kind, is_root, is_leaf)| {
                FlowNode::new(id, 0.0, 0.0)
                    .label(label)
                    .node_type(kind)
                    .size(165.0, 56.0)
                    .handles(Self::handles_for(is_root, is_leaf, direction))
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
        self.core.state.update(cx, |state, cx| {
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
        self.core.focus.clone()
    }
}

impl Render for LayoutSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dir_text = match self.direction {
            LayoutDirection::TopBottom => "Top to bottom",
            LayoutDirection::LeftRight => "Left to right",
            LayoutDirection::BottomTop => "Bottom to top",
            LayoutDirection::RightLeft => "Right to left",
        };
        let detail =
            format!("{dir_text} · follows connections · cycles share a rank · edits preserved");
        self.core.render_with_inspector(
            Self::ID,
            "Hierarchical Auto-Layout",
            &detail,
            self.show_inspector,
            cx,
        )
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
        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |graph, _| {
                register_accent_renderers(
                    graph.card_nodes().bg_pattern(BackgroundPattern::Dots),
                    &[
                        ("input", ACCENT_EMERALD, "ENTRY", None),
                        ("stage", ACCENT_BLUE, "MIDDLEWARE", None),
                        ("worker", ACCENT_VIOLET, "WORKER", None),
                        ("merge", ACCENT_AMBER, "JOIN", None),
                        ("sink", ACCENT_ROSE, "AUDIT", None),
                        ("output", ACCENT_EMERALD, "OUTPUT", None),
                    ],
                )
            },
            cx,
        );
        Self {
            core,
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
        let mut bar = h_flex().gap_1();
        for (dir, id, icon, tip) in [
            (
                LayoutDirection::TopBottom,
                "layout-tb",
                IconName::ArrowDown,
                "Top to Bottom vertical layout",
            ),
            (
                LayoutDirection::LeftRight,
                "layout-lr",
                IconName::ArrowRight,
                "Left to Right horizontal layout",
            ),
            (
                LayoutDirection::BottomTop,
                "layout-bt",
                IconName::ArrowUp,
                "Bottom to Top layout",
            ),
            (
                LayoutDirection::RightLeft,
                "layout-rl",
                IconName::ArrowLeft,
                "Right to Left layout",
            ),
        ] {
            bar = bar.child(
                action::toolbar_button(id, icon, tip, (Intent::Neutral, false), cx)
                    .latched(self.direction == dir)
                    .on_click(cx.listener(move |this, _, _, cx| this.apply_direction(dir, cx))),
            );
        }

        Some(
            bar.child(tb(
                "layout-animate",
                IconName::Play,
                "Animate",
                "Toggle animated data flow along edges",
                self.animated,
                |this, cx| {
                    this.animated = !this.animated;
                    let animated = this.animated;
                    this.core.state.update(cx, |s, cx| {
                        for e in &mut s.edges {
                            e.animated = animated;
                        }
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "layout-inspector",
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
