//! Overview Space: recreates React Flow's flagship overview example with
//! Input, Default, Output, Custom, and Annotation nodes, mixed edge types,
//! edge labels, minimap, controls, and background pattern switching.

use gpui_flow::{BackgroundPattern, EdgeType, FlowEdge, FlowNode, HandlePosition, HandleType};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, FlowSpaceCore, SRC_B, STANDARD_KEYS, TGT_L, TGT_T,
    build_nodes, next_pattern, pattern_label, register_accent_renderers, render_context_menu,
    render_node_toolbar, tb,
};

pub const ID: &str = "overview";

pub struct OverviewSpace {
    core: FlowSpaceCore,
    pattern: BackgroundPattern,
    show_inspector: bool,
}

impl OverviewSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = build_nodes(&[
            ("1", 260., 20., 165., 58., "Input Node", "input", &[SRC_B]),
            (
                "2",
                110.,
                145.,
                165.,
                58.,
                "Default Node",
                "default",
                &[
                    TGT_T,
                    SRC_B,
                    (
                        HandleType::Source,
                        HandlePosition::Right,
                        Some("sink"),
                        None,
                    ),
                ],
            ),
            (
                "3",
                410.,
                145.,
                185.,
                62.,
                "Custom Processor",
                "custom",
                &[
                    TGT_T,
                    SRC_B,
                    (
                        HandleType::Source,
                        HandlePosition::Right,
                        Some("note"),
                        None,
                    ),
                ],
            ),
            (
                "4",
                705.,
                144.,
                195.,
                64.,
                "Annotation Note",
                "annotation",
                &[TGT_L],
            ),
            (
                "5",
                100.,
                290.,
                185.,
                58.,
                "Smooth Step Output",
                "output",
                &[TGT_T],
            ),
            (
                "6",
                417.5,
                290.,
                170.,
                58.,
                "Bezier Output",
                "output",
                &[TGT_T],
            ),
            ("7", 260., 410., 165., 58., "Final Sink", "sink", &[TGT_T]),
        ]);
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
                .source_handle("note")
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
                .source_handle("sink")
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
        self.core.reset_graph(nodes, edges, true, cx);
        cx.notify();
    }
}

impl EventEmitter<DashboardEvent> for OverviewSpace {}

impl Focusable for OverviewSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for OverviewSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.core.render_with_inspector(
            Self::ID,
            "React Flow Overview",
            "Select a node and hold T to trace its connections. Shift-drag to select a group.",
            self.show_inspector,
            cx,
        )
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
        let pattern = BackgroundPattern::Dots;
        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |graph, _| {
                register_accent_renderers(
                    graph.card_nodes().bg_pattern(pattern),
                    &[
                        ("input", ACCENT_EMERALD, "INPUT", Some("Source handle")),
                        ("default", ACCENT_BLUE, "DEFAULT", Some("In → Out")),
                        ("custom", ACCENT_VIOLET, "CUSTOM", Some("Multi-handle")),
                        ("annotation", ACCENT_AMBER, "ANNOTATION", None),
                        ("output", ACCENT_VIOLET, "OUTPUT", Some("Target handle")),
                        ("sink", ACCENT_ROSE, "SINK", Some("Terminal")),
                    ],
                )
                .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
                .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
            },
            cx,
        );
        Self {
            core,
            pattern,
            show_inspector: false,
        }
    }

    fn render_toolbar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let compact = f32::from(window.viewport_size().width) < 1180.;
        let st = self.core.state.read(cx);
        let (sel_drag, pan_scroll, has_extents, has_focus) = (
            st.selection_on_drag,
            st.pan_on_scroll,
            st.node_extent.is_some(),
            st.focused_element.is_some(),
        );
        let scroll_lbl = if pan_scroll {
            "Scroll: Pan"
        } else {
            "Scroll: Zoom"
        };

        let mut bar = h_flex()
            .gap_1()
            .child(tb(
                "overview-pattern",
                IconName::LayoutGrid,
                pattern_label(self.pattern),
                "Cycle background pattern",
                false,
                |this, cx| {
                    this.pattern = next_pattern(this.pattern);
                    let p = this.pattern;
                    this.core.flow.update(cx, |g, cx| {
                        g.set_bg_pattern(p);
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "overview-animate",
                IconName::Play,
                "Animate",
                "Toggle animation on all edges",
                false,
                |this, cx| {
                    this.core.state.update(cx, |s, cx| {
                        let any_static = s.edges.iter().any(|e| !e.animated);
                        for e in &mut s.edges {
                            e.animated = any_static;
                        }
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "overview-box-select",
                IconName::LayoutGrid,
                "Select",
                "Drag to box-select without holding Shift",
                sel_drag,
                |this, cx| {
                    this.core.state.update(cx, |s, cx| {
                        s.selection_on_drag = !s.selection_on_drag;
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "overview-scroll-mode",
                IconName::Crosshair,
                scroll_lbl,
                "Switch scrolling between pan and zoom",
                !pan_scroll,
                |this, cx| {
                    this.core.state.update(cx, |s, cx| {
                        s.pan_on_scroll = !s.pan_on_scroll;
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "overview-extents",
                IconName::Maximize2,
                "Bounds",
                "Limit how far nodes and the canvas can move",
                has_extents,
                |this, cx| {
                    this.core.state.update(cx, |s, cx| {
                        if s.node_extent.is_some() {
                            s.node_extent = None;
                            s.translate_extent = None;
                        } else {
                            s.node_extent = Some(((-120.0, -80.0), (900.0, 560.0)));
                            s.translate_extent = Some(((-400.0, -300.0), (500.0, 350.0)));
                            s.clamp_viewport_extent();
                        }
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ));

        if !compact {
            bar = bar
                .child(tb(
                    "overview-focus-next",
                    IconName::Crosshair,
                    "Next",
                    "Cycle visible keyboard focus across nodes and edges (Tab / Shift+Tab)",
                    has_focus,
                    |this, cx| {
                        this.core.state.update(cx, |s, cx| {
                            s.focus_next_element(false);
                            cx.notify();
                        });
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "overview-ctx-menu",
                    IconName::Menu,
                    "Menu",
                    "Open node context menu (or right-click any node / canvas)",
                    false,
                    |this, cx| {
                        this.core.state.update(cx, |s, cx| {
                            let target = s
                                .selected_node_id()
                                .or_else(|| s.nodes.get(1).map(|n| n.id.clone()));
                            if let Some(id) = target
                                && let Some(node) = s.get_node(&id)
                            {
                                let (sx, sy) = s.viewport.flow_to_screen(node.position);
                                for n in &mut s.nodes {
                                    n.selected = n.id == id;
                                }
                                s.context_menu = Some(gpui_flow::ContextMenuState {
                                    screen_pos: (sx + 130.0, sy + 28.0),
                                    node_id: Some(id),
                                });
                                cx.notify();
                            }
                        });
                        cx.notify();
                    },
                    cx,
                ));
        }

        Some(
            bar.child(tb(
                "overview-inspector",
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
            .child(tb(
                "overview-fit",
                IconName::Maximize2,
                "Fit",
                "Fit graph in view",
                false,
                |this, cx| {
                    this.core.state.update(cx, |s, cx| {
                        let (w, h) = s
                            .canvas_size()
                            .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
                        s.fit_view_animated(DEFAULT_FIT_PADDING, w, h, 180);
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "overview-reset",
                IconName::RotateCcw,
                "Reset",
                "Reset overview graph",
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
