//! Mind Map Space: recreates React Flow's Mind Map example — a branching
//! topic tree where users can select any topic and spawn child branches.

use gpui_flow::{BackgroundPattern, FlowEdge, FlowNode, HandleDef, HandlePosition, NodeId};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div, px, rgb,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    FlowSpaceCore, STANDARD_KEYS, node_display_label, tb,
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
    core: FlowSpaceCore,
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

        // (id, x, y, w, h, label, kind, go_left, has_out)
        let branch_specs = [
            (
                "r1",
                700.,
                90.,
                160.,
                48.,
                "GPUI Rendering",
                "branch_blue",
                false,
                true,
            ),
            (
                "r1-a",
                940.,
                40.,
                155.,
                44.,
                "Viewport Culling",
                "branch_blue",
                false,
                false,
            ),
            (
                "r1-b",
                940.,
                125.,
                140.,
                44.,
                "Bezier Paths",
                "branch_blue",
                false,
                false,
            ),
            (
                "r2",
                700.,
                240.,
                145.,
                48.,
                "Interactions",
                "branch_emerald",
                false,
                true,
            ),
            (
                "r2-a",
                940.,
                210.,
                135.,
                44.,
                "Pan & Zoom",
                "branch_emerald",
                false,
                false,
            ),
            (
                "r2-b",
                940.,
                280.,
                135.,
                44.,
                "Box Select",
                "branch_emerald",
                false,
                false,
            ),
            (
                "r3",
                700.,
                385.,
                150.,
                48.,
                "History Stack",
                "branch_violet",
                false,
                false,
            ),
            (
                "l1",
                150.,
                130.,
                155.,
                48.,
                "Subspace Shell",
                "branch_amber",
                true,
                true,
            ),
            (
                "l1-a",
                -85.,
                90.,
                145.,
                44.,
                "Theme Tokens",
                "branch_amber",
                true,
                false,
            ),
            (
                "l1-b",
                -85.,
                165.,
                150.,
                44.,
                "Space Switcher",
                "branch_amber",
                true,
                false,
            ),
            (
                "l2",
                150.,
                325.,
                165.,
                48.,
                "React Flow Parity",
                "branch_rose",
                true,
                true,
            ),
            (
                "l2-a",
                -85.,
                325.,
                160.,
                44.,
                "8 Example Spaces",
                "branch_rose",
                true,
                false,
            ),
        ];

        let mut nodes = vec![root];
        for (id, x, y, w, h, label, kind, left, has_out) in branch_specs {
            let (in_side, out_side) = if left {
                (HandlePosition::Right, HandlePosition::Left)
            } else {
                (HandlePosition::Left, HandlePosition::Right)
            };
            let mut handles = vec![HandleDef::target(in_side)];
            if has_out {
                handles.push(HandleDef::source(out_side));
            }
            nodes.push(
                FlowNode::new(id, x, y)
                    .label(label)
                    .node_type(kind)
                    .size(w, h)
                    .handles(handles),
            );
        }

        let edges = [
            ("e-root-r1", "root", "r1", None, ACCENT_BLUE, 2.5),
            ("e-r1-a", "r1", "r1-a", None, ACCENT_BLUE, 2.0),
            ("e-r1-b", "r1", "r1-b", None, ACCENT_BLUE, 2.0),
            ("e-root-r2", "root", "r2", None, ACCENT_EMERALD, 2.5),
            ("e-r2-a", "r2", "r2-a", None, ACCENT_EMERALD, 2.0),
            ("e-r2-b", "r2", "r2-b", None, ACCENT_EMERALD, 2.0),
            ("e-root-r3", "root", "r3", None, ACCENT_VIOLET, 2.5),
            ("e-root-l1", "root", "l1", Some("left"), ACCENT_AMBER, 2.5),
            ("e-l1-a", "l1", "l1-a", None, ACCENT_AMBER, 2.0),
            ("e-l1-b", "l1", "l1-b", None, ACCENT_AMBER, 2.0),
            ("e-root-l2", "root", "l2", Some("left"), ACCENT_ROSE, 2.5),
            ("e-l2-a", "l2", "l2-a", None, ACCENT_ROSE, 2.0),
        ]
        .into_iter()
        .map(|(id, src, dst, sh, color, w)| {
            let mut e = FlowEdge::new(id, src, dst).color(color).stroke_width(w);
            if let Some(h) = sh {
                e = e.source_handle(h);
            }
            e
        })
        .collect();

        (nodes, edges)
    }

    fn add_child_branch(&mut self, cx: &mut Context<Self>) {
        let seq = self.next_branch;
        self.next_branch += 1;
        let (branch_type, color) = BRANCH_COLORS[seq % BRANCH_COLORS.len()];

        self.core.state.update(cx, |state, cx| {
            let Some(parent) = state
                .nodes
                .iter()
                .find(|n| n.selected)
                .or_else(|| state.nodes.first())
                .cloned()
            else {
                return;
            };
            let go_left = parent.position.x < 380.0;
            let dx = if go_left { -230.0 } else { 230.0 };
            let dy = ((seq % 5) as f32 - 2.0) * 58.0;
            let child_id = format!("idea-{seq}");
            let (in_side, out_side) = if go_left {
                (HandlePosition::Right, HandlePosition::Left)
            } else {
                (HandlePosition::Left, HandlePosition::Right)
            };

            state.push_undo();
            state.nodes.push(
                FlowNode::new(
                    child_id.clone(),
                    parent.position.x + dx,
                    parent.position.y + dy,
                )
                .label(format!("New Idea #{seq}"))
                .node_type(branch_type)
                .size(145.0, 44.0)
                .handles(vec![
                    HandleDef::target(in_side),
                    HandleDef::source(out_side),
                ]),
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
        self.core.reset_graph(nodes, edges, true, cx);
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
                .child(if collapsed {
                    format!("+{descendants}")
                } else {
                    "−".into()
                }),
        );
    }
    row.into_any_element()
}

impl EventEmitter<DashboardEvent> for MindMapSpace {}

impl Focusable for MindMapSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for MindMapSpace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_id = self.core.state.read(cx).selected_node_id();
        if selected_id != self.synced_node_id {
            self.synced_node_id = selected_id.clone();
            let current_label = selected_id
                .as_ref()
                .and_then(|id| self.core.state.read(cx).get_node(id))
                .map(|node| node.label.to_string())
                .unwrap_or_default();
            self.label_input
                .update(cx, |input, cx| input.set_value(current_label, window, cx));
        }
        self.core.render_canvas(
            Self::ID,
            "Mind Map · Live Inline Topic Editor",
            "Select any node to rename it live in the toolbar input, or click 'Add Branch' to grow the tree.",
            |_, _| None,
            cx,
        )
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
        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |mut graph, state| {
                graph = graph.bg_pattern(BackgroundPattern::Dots).node_renderer(
                    "root",
                    |node, _w, _cx| {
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
                    },
                );
                for &(name, color) in BRANCH_COLORS {
                    let st = state.clone();
                    graph = graph.node_renderer(name, move |node, _w, cx| {
                        let fs = st.read(cx);
                        render_pill_branch(
                            node,
                            color,
                            fs.is_node_collapsed(&node.id),
                            fs.descendant_count(&node.id),
                            cx,
                        )
                    });
                }
                graph
            },
            cx,
        );

        let label_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Rename selected topic...");
            input.set_value("Subspace Flow", window, cx);
            input
        });
        let st_input = core.state.clone();
        let input_sub =
            cx.subscribe(
                &label_input,
                move |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        let text = input.read(cx).value().to_string();
                        let Some(target_id) = this.synced_node_id.clone() else {
                            return;
                        };
                        st_input.update(cx, |s, cx| {
                            if s.set_node_label(&target_id, text) {
                                cx.notify();
                            }
                        });
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
                },
            );

        Self {
            core,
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
        let selected_collapsed = {
            let s = self.core.state.read(cx);
            s.selected_node_id()
                .is_some_and(|id| s.is_node_collapsed(&id))
        };
        let (icon, lbl) = if selected_collapsed {
            (IconName::Plus, "Expand Subtree")
        } else {
            (IconName::Minus, "Collapse Subtree")
        };

        Some(
            h_flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(210.0))
                        .child(Input::new(&self.label_input).small()),
                )
                .child(tb(
                    "mindmap-add",
                    IconName::Plus,
                    "Add Branch",
                    "Add a child branch to the selected node",
                    false,
                    Self::add_child_branch,
                    cx,
                ))
                .child(tb(
                    "mindmap-collapse",
                    icon,
                    lbl,
                    "Collapse or expand downstream descendants of the selected topic",
                    selected_collapsed,
                    |this, cx| {
                        this.core.state.update(cx, |state, cx| {
                            let target = state
                                .selected_node_id()
                                .filter(|id| state.descendant_count(id) > 0)
                                .or_else(|| {
                                    state
                                        .nodes
                                        .iter()
                                        .find(|n| {
                                            n.id.as_ref() != "root"
                                                && state.descendant_count(&n.id) > 0
                                        })
                                        .map(|n| n.id.clone())
                                });
                            if let Some(id) = target {
                                state.toggle_subtree_collapse(&id);
                                cx.notify();
                            }
                        });
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "mindmap-expand-all",
                    IconName::Maximize2,
                    "Expand All",
                    "Expand all collapsed subtrees",
                    false,
                    |this, cx| {
                        this.core.state.update(cx, |s, cx| {
                            s.expand_all_subtrees();
                            cx.notify();
                        });
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "mindmap-reset",
                    IconName::RotateCcw,
                    "Reset",
                    "Reset mind map",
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
