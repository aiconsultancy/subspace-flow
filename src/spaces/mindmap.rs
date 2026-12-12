//! Mind Map Space: recreates React Flow's Mind Map example — a branching
//! topic tree where users can select any topic and spawn child branches.

use gpui_flow::{
    BackgroundPattern, Controls, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, Minimap, NodeId,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, node_display_label, sync_flow_theme,
};

pub const ID: &str = "mindmap";

const BRANCH_COLORS: &[(&str, u32)] = &[
    ("branch_blue", ACCENT_BLUE),
    ("branch_emerald", ACCENT_EMERALD),
    ("branch_violet", ACCENT_VIOLET),
    ("branch_amber", ACCENT_AMBER),
    ("branch_rose", ACCENT_ROSE),
    ("branch_cyan", ACCENT_CYAN),
];

pub struct MindMapSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    next_branch: usize,
    label_input: Entity<InputState>,
    synced_node_id: Option<NodeId>,
    _input_sub: Subscription,
}

impl MindMapSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut root = FlowNode::new("root", 420.0, 230.0)
            .label("Subspace Flow")
            .node_type("root")
            .size(170.0, 56.0)
            .handles(vec![
                HandleDef::source(HandlePosition::Right).id("right"),
                HandleDef::source(HandlePosition::Left).id("left"),
            ]);
        root.selected = true;

        let nodes = vec![
            root,
            // Right branches
            FlowNode::new("r1", 700.0, 90.0)
                .label("GPUI Rendering")
                .node_type("branch_blue")
                .size(160.0, 48.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("r1-a", 940.0, 40.0)
                .label("Viewport Culling")
                .node_type("branch_blue")
                .size(155.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("r1-b", 940.0, 125.0)
                .label("Bezier Paths")
                .node_type("branch_blue")
                .size(140.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("r2", 700.0, 240.0)
                .label("Interactions")
                .node_type("branch_emerald")
                .size(145.0, 48.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("r2-a", 940.0, 210.0)
                .label("Pan & Zoom")
                .node_type("branch_emerald")
                .size(135.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("r2-b", 940.0, 280.0)
                .label("Box Select")
                .node_type("branch_emerald")
                .size(135.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("r3", 700.0, 385.0)
                .label("History Stack")
                .node_type("branch_violet")
                .size(150.0, 48.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            // Left branches
            FlowNode::new("l1", 150.0, 130.0)
                .label("Subspace Shell")
                .node_type("branch_amber")
                .size(155.0, 48.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Right),
                    HandleDef::source(HandlePosition::Left),
                ]),
            FlowNode::new("l1-a", -85.0, 90.0)
                .label("Theme Tokens")
                .node_type("branch_amber")
                .size(145.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Right)]),
            FlowNode::new("l1-b", -85.0, 165.0)
                .label("Space Switcher")
                .node_type("branch_amber")
                .size(150.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Right)]),
            FlowNode::new("l2", 150.0, 325.0)
                .label("React Flow Parity")
                .node_type("branch_rose")
                .size(165.0, 48.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Right),
                    HandleDef::source(HandlePosition::Left),
                ]),
            FlowNode::new("l2-a", -85.0, 325.0)
                .label("8 Example Spaces")
                .node_type("branch_rose")
                .size(160.0, 44.0)
                .handles(vec![HandleDef::target(HandlePosition::Right)]),
        ];

        let edges = vec![
            FlowEdge::new("e-root-r1", "root", "r1")
                .color(ACCENT_BLUE)
                .stroke_width(2.5),
            FlowEdge::new("e-r1-a", "r1", "r1-a")
                .color(ACCENT_BLUE)
                .stroke_width(2.0),
            FlowEdge::new("e-r1-b", "r1", "r1-b")
                .color(ACCENT_BLUE)
                .stroke_width(2.0),
            FlowEdge::new("e-root-r2", "root", "r2")
                .color(ACCENT_EMERALD)
                .stroke_width(2.5),
            FlowEdge::new("e-r2-a", "r2", "r2-a")
                .color(ACCENT_EMERALD)
                .stroke_width(2.0),
            FlowEdge::new("e-r2-b", "r2", "r2-b")
                .color(ACCENT_EMERALD)
                .stroke_width(2.0),
            FlowEdge::new("e-root-r3", "root", "r3")
                .color(ACCENT_VIOLET)
                .stroke_width(2.5),
            FlowEdge::new("e-root-l1", "root", "l1")
                .source_handle("left")
                .color(ACCENT_AMBER)
                .stroke_width(2.5),
            FlowEdge::new("e-l1-a", "l1", "l1-a")
                .color(ACCENT_AMBER)
                .stroke_width(2.0),
            FlowEdge::new("e-l1-b", "l1", "l1-b")
                .color(ACCENT_AMBER)
                .stroke_width(2.0),
            FlowEdge::new("e-root-l2", "root", "l2")
                .source_handle("left")
                .color(ACCENT_ROSE)
                .stroke_width(2.5),
            FlowEdge::new("e-l2-a", "l2", "l2-a")
                .color(ACCENT_ROSE)
                .stroke_width(2.0),
        ];

        (nodes, edges)
    }

    fn add_child_branch(&mut self, cx: &mut Context<Self>) {
        let seq = self.next_branch;
        self.next_branch += 1;
        let (branch_type, color) = BRANCH_COLORS[seq % BRANCH_COLORS.len()];

        self.state.update(cx, |state, cx| {
            let parent = state
                .nodes
                .iter()
                .find(|node| node.selected)
                .or_else(|| state.nodes.first())
                .cloned();
            let Some(parent) = parent else {
                return;
            };

            let go_left = parent.position.x < 380.0;
            let dx = if go_left { -230.0 } else { 230.0 };
            let dy = ((seq % 5) as f32 - 2.0) * 58.0;
            let child_id = format!("idea-{seq}");
            let child_handles = if go_left {
                vec![
                    HandleDef::target(HandlePosition::Right),
                    HandleDef::source(HandlePosition::Left),
                ]
            } else {
                vec![
                    HandleDef::target(HandlePosition::Left),
                    HandleDef::source(HandlePosition::Right),
                ]
            };

            state.push_undo();
            state.nodes.push(
                FlowNode::new(child_id.clone(), parent.position.x + dx, parent.position.y + dy)
                    .label(format!("New Idea #{seq}"))
                    .node_type(branch_type)
                    .size(145.0, 44.0)
                    .handles(child_handles),
            );
            state.rebuild_lookup();
            state.edges.push(
                FlowEdge::new(format!("e-{}-{child_id}", parent.id), parent.id, child_id)
                    .color(color)
                    .stroke_width(2.0),
            );
            cx.notify();
        });
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.next_branch = 1;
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

fn render_pill_branch(
    node: &FlowNode,
    accent: u32,
    collapsed: bool,
    descendants: usize,
    cx: &App,
) -> AnyElement {
    let tokens = Tokens::current(cx);
    let mut row = h_flex()
        .gap_2()
        .items_center()
        .child(div().size(px(8.0)).rounded_full().bg(rgb(accent)))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens.fg_strong)
                .child(node_display_label(node)),
        );
    if descendants > 0 {
        let badge_text = if collapsed {
            format!("+{descendants}")
        } else {
            "−".to_string()
        };
        row = row.child(
            div()
                .px_1p5()
                .py_0p5()
                .rounded_full()
                .bg(if collapsed {
                    rgb(accent).into()
                } else {
                    tokens.bg
                })
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(if collapsed {
                    rgb(0xffffff).into()
                } else {
                    tokens.muted
                })
                .child(badge_text),
        );
    }
    row.into_any_element()
}

impl EventEmitter<DashboardEvent> for MindMapSpace {}

impl Focusable for MindMapSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for MindMapSpace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);

        // Sync GPUI Kit InputState when the selected node changes
        let selected_id = self.state.read(cx).selected_node_id();
        if selected_id != self.synced_node_id {
            self.synced_node_id = selected_id.clone();
            let current_label = selected_id
                .as_ref()
                .and_then(|id| self.state.read(cx).get_node(id))
                .map(|node| node.label.to_string())
                .unwrap_or_default();
            self.label_input.update(cx, |input, cx| {
                input.set_value(current_label, window, cx);
            });
        }

        let banner = info_banner(
            "Mind Map · Live Inline Topic Editor",
            "Select any node to rename it live in the toolbar input, or click 'Add Branch' to grow the tree.",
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

impl Dashboard for MindMapSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Mind Map";
    const DESCRIPTION: &'static str =
        "Branching mind map tree inspired by React Flow's Mind Map example";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Recreates React Flow's Mind Map example with bidirectional branching from a central topic node.",
            ..Default::default()
        }
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let label_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Rename selected topic...");
            input.set_value("Subspace Flow", window, cx);
            input
        });

        let state_for_input = state.clone();
        let input_sub = cx.subscribe(&label_input, move |this, input, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    let Some(target_id) = this.synced_node_id.clone() else {
                        return;
                    };
                    state_for_input.update(cx, |flow_state, cx| {
                        if flow_state.set_node_label(&target_id, text) {
                            cx.notify();
                        }
                    });
                    cx.notify();
                }
                InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
            }
        });

        let flow = cx.new(|cx| {
            let mut graph = FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .node_renderer("root", |node, _w, _cx| {
                    div()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .bg(rgb(ACCENT_VIOLET))
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .child(node_display_label(node))
                        .into_any_element()
                });
            for &(name, color) in BRANCH_COLORS {
                let state_for_branch = state.clone();
                graph = graph.node_renderer(name, move |node, _w, cx| {
                    let flow_state = state_for_branch.read(cx);
                    let collapsed = flow_state.is_node_collapsed(&node.id);
                    let descendants = flow_state.descendant_count(&node.id);
                    render_pill_branch(node, color, collapsed, descendants, cx)
                });
            }
            graph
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
            next_branch: 1,
            label_input,
            synced_node_id: Some("root".into()),
            _input_sub: input_sub,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let add_btn = action::toolbar_button(
            "mindmap-add",
            IconName::Plus,
            "Add a child branch to the selected node",
            (Intent::Neutral, false),
            cx,
        )
        .label("Add Branch")
        .on_click(cx.listener(|this, _, _, cx| {
            this.add_child_branch(cx);
        }));

        let reset_btn = action::toolbar_button(
            "mindmap-reset",
            IconName::RotateCcw,
            "Reset mind map",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset")
        .on_click(cx.listener(|this, _, _, cx| {
            this.reset(cx);
        }));

        let selected_collapsed = self
            .state
            .read(cx)
            .selected_node_id()
            .map(|id| self.state.read(cx).is_node_collapsed(&id))
            .unwrap_or(false);

        let collapse_btn = action::toolbar_button(
            "mindmap-collapse",
            if selected_collapsed {
                IconName::Plus
            } else {
                IconName::Minus
            },
            "Collapse or expand downstream descendants of the selected topic",
            (Intent::Neutral, false),
            cx,
        )
        .label(if selected_collapsed {
            "Expand Subtree"
        } else {
            "Collapse Subtree"
        })
        .latched(selected_collapsed)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                let target = state
                    .selected_node_id()
                    .filter(|id| state.descendant_count(id) > 0)
                    .or_else(|| {
                        state
                            .nodes
                            .iter()
                            .find(|n| n.id.as_ref() != "root" && state.descendant_count(&n.id) > 0)
                            .map(|n| n.id.clone())
                    });
                if let Some(id) = target {
                    state.toggle_subtree_collapse(&id);
                    cx.notify();
                }
            });
            cx.notify();
        }));

        let expand_all_btn = action::toolbar_button(
            "mindmap-expand-all",
            IconName::Maximize2,
            "Expand all collapsed subtrees",
            (Intent::Neutral, false),
            cx,
        )
        .label("Expand All")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.expand_all_subtrees();
                cx.notify();
            });
            cx.notify();
        }));

        let label_editor = div()
            .w(px(210.0))
            .child(Input::new(&self.label_input).small());

        Some(
            h_flex()
                .items_center()
                .gap_2()
                .child(label_editor)
                .child(add_btn)
                .child(collapse_btn)
                .child(expand_all_btn)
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
