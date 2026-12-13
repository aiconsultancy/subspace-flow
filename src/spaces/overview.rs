//! Overview Space: recreates React Flow's flagship overview example with
//! Input, Default, Output, Custom, and Annotation nodes, mixed edge types,
//! edge labels, minimap, controls, and background pattern switching.

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, Minimap,
};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, next_pattern, node_display_label, pattern_label, render_accent_node,
    render_context_menu, render_node_toolbar, sync_flow_theme,
};
use crate::inspector::render_inspector;

pub const ID: &str = "overview";

pub struct OverviewSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    pattern: BackgroundPattern,
    show_inspector: bool,
}

impl OverviewSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = vec![
            FlowNode::new("1", 260.0, 20.0)
                .label("Input Node")
                .node_type("input")
                .size(165.0, 58.0)
                .handles(vec![HandleDef::source(HandlePosition::Bottom)]),
            FlowNode::new("2", 110.0, 145.0)
                .label("Default Node")
                .node_type("default")
                .size(165.0, 58.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top),
                    HandleDef::source(HandlePosition::Bottom),
                ]),
            FlowNode::new("3", 410.0, 145.0)
                .label("Custom Processor")
                .node_type("custom")
                .size(185.0, 62.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top),
                    HandleDef::source(HandlePosition::Bottom),
                    HandleDef::source(HandlePosition::Right),
                ]),
            FlowNode::new("4", 660.0, 145.0)
                .label("Annotation Note")
                .node_type("annotation")
                .size(195.0, 64.0)
                .handles(vec![HandleDef::target(HandlePosition::Left)]),
            FlowNode::new("5", 110.0, 290.0)
                .label("Smooth Step Output")
                .node_type("output")
                .size(185.0, 58.0)
                .handles(vec![HandleDef::target(HandlePosition::Top)]),
            FlowNode::new("6", 410.0, 290.0)
                .label("Bezier Output")
                .node_type("output")
                .size(170.0, 58.0)
                .handles(vec![HandleDef::target(HandlePosition::Top)]),
            FlowNode::new("7", 260.0, 410.0)
                .label("Final Sink")
                .node_type("sink")
                .size(165.0, 58.0)
                .handles(vec![HandleDef::target(HandlePosition::Top)]),
        ];

        let edges = vec![
            FlowEdge::new("e1-2", "1", "2")
                .label("bezier edge")
                .color(ACCENT_BLUE)
                .stroke_width(2.0),
            FlowEdge::new("e1-3", "1", "3")
                .label("animated flow")
                .animated(true)
                .color(ACCENT_EMERALD)
                .stroke_width(2.0),
            FlowEdge::new("e3-4", "3", "4")
                .edge_type(EdgeType::Straight)
                .label("dashed note")
                .dashed(true)
                .color(ACCENT_AMBER)
                .stroke_width(2.0),
            FlowEdge::new("e2-5", "2", "5")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 12.0,
                    offset: 20.0,
                })
                .label("smooth step")
                .animated(true)
                .color(ACCENT_VIOLET)
                .stroke_width(2.0),
            FlowEdge::new("e3-6", "3", "6")
                .edge_type(EdgeType::Bezier { curvature: 0.35 })
                .label("high curve")
                .color(ACCENT_BLUE)
                .stroke_width(2.0),
            FlowEdge::new("e2-7", "2", "7")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 8.0,
                    offset: 24.0,
                })
                .color(ACCENT_ROSE)
                .stroke_width(2.0),
        ];

        (nodes, edges)
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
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

    fn cycle_pattern(&mut self, cx: &mut Context<Self>) {
        let pattern = next_pattern(self.pattern);
        self.pattern = pattern;
        self.flow.update(cx, |graph, cx| {
            graph.set_bg_pattern(pattern);
            cx.notify();
        });
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for OverviewSpace {}

impl Focusable for OverviewSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for OverviewSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let banner = info_banner(
            "React Flow Overview",
            "Drag nodes, connect handles, Shift+Drag to box-select, Cmd+Z to undo.",
            &tokens,
        );

        let mut layout = h_flex()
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
            layout = layout.child(render_inspector(&self.state, &tokens, cx));
        }

        layout
    }
}

impl Dashboard for OverviewSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Overview";
    const DESCRIPTION: &'static str =
        "React Flow overview demo: mixed node types, edge styles, labels, controls, and minimap";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Flagship overview example demonstrating nodes, edges, labels, background patterns, minimap, and viewport controls.",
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

        let pattern = BackgroundPattern::Dots;
        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(pattern)
                .node_renderer("input", |node, _w, cx| {
                    render_accent_node(node, ACCENT_EMERALD, "INPUT", Some("Source handle"), cx)
                })
                .node_renderer("default", |node, _w, cx| {
                    render_accent_node(node, ACCENT_BLUE, "DEFAULT", Some("In -> Out"), cx)
                })
                .node_renderer("custom", |node, _w, cx| {
                    render_accent_node(node, ACCENT_VIOLET, "CUSTOM", Some("Multi-handle"), cx)
                })
                .node_renderer("annotation", |node, _w, cx| {
                    let tokens = Tokens::current(cx);
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(ACCENT_AMBER))
                                .child("ANNOTATION"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(tokens.fg)
                                .child(node_display_label(node)),
                        )
                        .into_any_element()
                })
                .node_renderer("output", |node, _w, cx| {
                    render_accent_node(node, ACCENT_VIOLET, "OUTPUT", Some("Target handle"), cx)
                })
                .node_renderer("sink", |node, _w, cx| {
                    render_accent_node(node, ACCENT_ROSE, "SINK", Some("Terminal"), cx)
                })
                .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
                .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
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
            pattern,
            show_inspector: false,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pattern_btn = action::toolbar_button(
            "overview-pattern",
            IconName::LayoutGrid,
            "Cycle background pattern",
            (Intent::Neutral, false),
            cx,
        )
        .label(pattern_label(self.pattern))
        .on_click(cx.listener(|this, _, _, cx| {
            this.cycle_pattern(cx);
        }));

        let fit_btn = action::toolbar_button(
            "overview-fit",
            IconName::Maximize2,
            "Fit graph in view",
            (Intent::Neutral, false),
            cx,
        )
        .label("Fit View")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.fit_view_animated(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT, 280);
                cx.notify();
            });
            cx.notify();
        }));

        let animate_btn = action::toolbar_button(
            "overview-animate",
            IconName::Play,
            "Toggle animation on all edges",
            (Intent::Neutral, false),
            cx,
        )
        .label("Toggle Animate")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                let any_static = state.edges.iter().any(|edge| !edge.animated);
                for edge in &mut state.edges {
                    edge.animated = any_static;
                }
                cx.notify();
            });
            cx.notify();
        }));

        let inspector_btn = action::toolbar_button(
            "overview-inspector",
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

        let reset_btn = action::toolbar_button(
            "overview-reset",
            IconName::RotateCcw,
            "Reset overview graph",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset")
        .on_click(cx.listener(|this, _, _, cx| {
            this.reset(cx);
        }));

        let selection_on_drag = self.state.read(cx).selection_on_drag;
        let box_select_btn = action::toolbar_button(
            "overview-box-select",
            IconName::LayoutGrid,
            "Toggle selectionOnDrag (left-drag on canvas draws selection rectangle without Shift)",
            (Intent::Neutral, false),
            cx,
        )
        .label("Box Select")
        .latched(selection_on_drag)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.selection_on_drag = !state.selection_on_drag;
                cx.notify();
            });
            cx.notify();
        }));

        let pan_on_scroll = self.state.read(cx).pan_on_scroll;
        let scroll_btn = action::toolbar_button(
            "overview-scroll-mode",
            IconName::Crosshair,
            "Toggle panOnScroll (plain scroll pans vs plain scroll zooms)",
            (Intent::Neutral, false),
            cx,
        )
        .label(if pan_on_scroll {
            "Scroll: Pan"
        } else {
            "Scroll: Zoom"
        })
        .latched(!pan_on_scroll)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.pan_on_scroll = !state.pan_on_scroll;
                cx.notify();
            });
            cx.notify();
        }));

        let has_extents = self.state.read(cx).node_extent.is_some();
        let extent_btn = action::toolbar_button(
            "overview-extents",
            IconName::Maximize2,
            "Toggle translateExtent & nodeExtent coordinate clamping bounds",
            (Intent::Neutral, false),
            cx,
        )
        .label("Extents")
        .latched(has_extents)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                if state.node_extent.is_some() {
                    state.node_extent = None;
                    state.translate_extent = None;
                } else {
                    state.node_extent = Some(((-120.0, -80.0), (900.0, 560.0)));
                    state.translate_extent = Some(((-400.0, -300.0), (500.0, 350.0)));
                    state.clamp_viewport_extent();
                }
                cx.notify();
            });
            cx.notify();
        }));

        let focus_next_btn = action::toolbar_button(
            "overview-focus-next",
            IconName::Crosshair,
            "Cycle visible keyboard focus across nodes and edges (Tab / Shift+Tab)",
            (Intent::Neutral, false),
            cx,
        )
        .label("Focus Next")
        .latched(self.state.read(cx).focused_element.is_some())
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.focus_next_element(false);
                cx.notify();
            });
            cx.notify();
        }));

        let menu_btn = action::toolbar_button(
            "overview-ctx-menu",
            IconName::Menu,
            "Open node context menu (or right-click any node / canvas)",
            (Intent::Neutral, false),
            cx,
        )
        .label("Context Menu")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                let target_id = state
                    .selected_node_id()
                    .or_else(|| state.nodes.get(1).map(|n| n.id.clone()));
                if let Some(id) = target_id
                    && let Some(node) = state.get_node(&id)
                {
                    let (sx, sy) = state.viewport.flow_to_screen(node.position);
                    for n in &mut state.nodes {
                        n.selected = n.id == id;
                    }
                    state.context_menu = Some(gpui_flow::ContextMenuState {
                        screen_pos: (sx + 130.0, sy + 28.0),
                        node_id: Some(id),
                    });
                    cx.notify();
                }
            });
            cx.notify();
        }));

        Some(
            h_flex()
                .gap_1()
                .child(pattern_btn)
                .child(animate_btn)
                .child(box_select_btn)
                .child(scroll_btn)
                .child(extent_btn)
                .child(focus_next_btn)
                .child(menu_btn)
                .child(inspector_btn)
                .child(fit_btn)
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
