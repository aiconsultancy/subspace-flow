//! Flow Builder & Save/Restore Space: recreates React Flow's Drag & Drop
//! Node Palette and Save & Restore (JSON serialization) examples, plus
//! Snap-to-Grid and Undo/Redo controls.

use gpui_flow::{
    BackgroundPattern, Controls, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, HandleType, Minimap, Viewport,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};
use serde::{Deserialize, Serialize};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, render_accent_node, render_context_menu,
    render_node_toolbar, sync_flow_theme,
};

pub const ID: &str = "builder";

#[derive(Clone, Copy)]
enum PaletteTemplate {
    Trigger,
    Transform,
    Condition,
    Filter,
    Output,
}

impl PaletteTemplate {
    const ALL: &[Self] = &[
        Self::Trigger,
        Self::Transform,
        Self::Condition,
        Self::Filter,
        Self::Output,
    ];

    fn id_prefix(self) -> &'static str {
        match self {
            Self::Trigger => "trigger",
            Self::Transform => "transform",
            Self::Condition => "condition",
            Self::Filter => "filter",
            Self::Output => "output",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Trigger => "Webhook Trigger",
            Self::Transform => "Map Transform",
            Self::Condition => "Branch Condition",
            Self::Filter => "Stream Filter",
            Self::Output => "HTTP Sink",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Trigger => "Source-only entry point",
            Self::Transform => "Transforms JSON payload",
            Self::Condition => "True / False split",
            Self::Filter => "Drops unmatched events",
            Self::Output => "Target-only terminal",
        }
    }

    fn accent(self) -> u32 {
        match self {
            Self::Trigger => ACCENT_AMBER,
            Self::Transform => ACCENT_BLUE,
            Self::Condition => ACCENT_VIOLET,
            Self::Filter => ACCENT_CYAN,
            Self::Output => ACCENT_EMERALD,
        }
    }

    fn handles(self) -> Vec<HandleDef> {
        match self {
            Self::Trigger => vec![HandleDef::source(HandlePosition::Right)],
            Self::Transform | Self::Filter => vec![
                HandleDef::target(HandlePosition::Left),
                HandleDef::source(HandlePosition::Right),
            ],
            Self::Condition => vec![
                HandleDef::target(HandlePosition::Left),
                HandleDef::source(HandlePosition::Right),
                HandleDef::source(HandlePosition::Bottom),
            ],
            Self::Output => vec![HandleDef::target(HandlePosition::Left)],
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SavedNode {
    id: String,
    label: String,
    node_type: Option<String>,
    x: f32,
    y: f32,
}

#[derive(Serialize, Deserialize)]
struct SavedEdge {
    id: String,
    source: String,
    target: String,
    color: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct SavedFlow {
    nodes: Vec<SavedNode>,
    edges: Vec<SavedEdge>,
    viewport_x: f32,
    viewport_y: f32,
    viewport_zoom: f32,
}

pub struct BuilderSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    snap_to_grid: bool,
    helper_lines_enabled: bool,
    proximity_connect: bool,
    next_id: usize,
    saved_snapshot: Option<String>,
    toast_message: SharedString,
}

impl BuilderSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut transform = FlowNode::new("n-2", 320.0, 140.0)
            .label("Map Transform")
            .node_type("transform")
            .size(165.0, 58.0)
            .handles(PaletteTemplate::Transform.handles());
        transform.selected = true;

        let nodes = vec![
            FlowNode::new("n-1", 60.0, 140.0)
                .label("Webhook Trigger")
                .node_type("trigger")
                .size(170.0, 58.0)
                .handles(PaletteTemplate::Trigger.handles()),
            transform,
            FlowNode::new("n-3", 580.0, 140.0)
                .label("HTTP Sink")
                .node_type("output")
                .size(150.0, 58.0)
                .handles(PaletteTemplate::Output.handles()),
        ];

        let edges = vec![
            FlowEdge::new("e-1-2", "n-1", "n-2")
                .color(ACCENT_AMBER)
                .stroke_width(2.0),
            FlowEdge::new("e-2-3", "n-2", "n-3")
                .color(ACCENT_BLUE)
                .stroke_width(2.0),
        ];

        (nodes, edges)
    }

    fn add_node(&mut self, template: PaletteTemplate, cx: &mut Context<Self>) {
        let seq = self.next_id;
        self.next_id += 1;
        let id = format!("{}-{seq}", template.id_prefix());
        let label = format!("{} #{seq}", template.title());
        let col = (seq % 4) as f32;
        let row = ((seq / 4) % 4) as f32;
        let x = 120.0 + col * 210.0;
        let y = 80.0 + row * 110.0;

        let mut auto_wired = false;
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.nodes.push(
                FlowNode::new(id.clone(), x, y)
                    .label(label)
                    .node_type(template.id_prefix())
                    .size(175.0, 58.0)
                    .handles(template.handles()),
            );
            state.rebuild_lookup();
            if let Some(radius) = state.proximity_connect_radius
                && let Some((src, dst)) = state.find_proximity_candidate(&id.into(), radius)
            {
                let edge_id = format!("e-prox-{src}-{dst}");
                state.edges.push(
                    FlowEdge::new(edge_id, src, dst)
                        .color(ACCENT_EMERALD)
                        .stroke_width(2.2)
                        .animated(true),
                );
                auto_wired = true;
            }
            cx.notify();
        });
        self.toast_message = if auto_wired {
            format!("Added {} #{seq} — auto-connected via Proximity", template.title()).into()
        } else {
            format!("Added {} #{seq}", template.title()).into()
        };
        cx.notify();
    }

    fn toggle_snap(&mut self, cx: &mut Context<Self>) {
        self.snap_to_grid = !self.snap_to_grid;
        let snap = self.snap_to_grid;
        self.state.update(cx, |state, cx| {
            state.snap_to_grid = snap;
            cx.notify();
        });
        self.toast_message = if snap {
            "Snap-to-grid enabled (20px)".into()
        } else {
            "Snap-to-grid disabled".into()
        };
        cx.notify();
    }

    fn save_snapshot(&mut self, cx: &mut Context<Self>) {
        let snapshot = {
            let state = self.state.read(cx);
            let saved = SavedFlow {
                nodes: state
                    .nodes
                    .iter()
                    .map(|node| SavedNode {
                        id: node.id.to_string(),
                        label: node.label.to_string(),
                        node_type: node.node_type.as_ref().map(|t| t.to_string()),
                        x: node.position.x,
                        y: node.position.y,
                    })
                    .collect(),
                edges: state
                    .edges
                    .iter()
                    .map(|edge| SavedEdge {
                        id: edge.id.to_string(),
                        source: edge.source.to_string(),
                        target: edge.target.to_string(),
                        color: edge.color,
                    })
                    .collect(),
                viewport_x: state.viewport.x,
                viewport_y: state.viewport.y,
                viewport_zoom: state.viewport.zoom,
            };
            serde_json::to_string(&saved).ok()
        };

        if let Some(json) = snapshot {
            let bytes = json.len();
            self.saved_snapshot = Some(json);
            self.toast_message = format!("Saved JSON snapshot ({bytes} bytes)").into();
            cx.notify();
        }
    }

    fn restore_snapshot(&mut self, cx: &mut Context<Self>) {
        let Some(ref json) = self.saved_snapshot else {
            self.toast_message = "No saved snapshot yet — click Save first".into();
            cx.notify();
            return;
        };
        let Ok(saved) = serde_json::from_str::<SavedFlow>(json) else {
            self.toast_message = "Failed to decode saved snapshot".into();
            cx.notify();
            return;
        };

        let SavedFlow {
            nodes,
            edges,
            viewport_x,
            viewport_y,
            viewport_zoom,
        } = saved;

        let restored_nodes = nodes
            .into_iter()
            .map(|item| {
                let SavedNode {
                    id,
                    label,
                    node_type,
                    x,
                    y,
                } = item;
                let handles = match node_type.as_deref() {
                    Some("trigger") => PaletteTemplate::Trigger.handles(),
                    Some("condition") => PaletteTemplate::Condition.handles(),
                    Some("output") => PaletteTemplate::Output.handles(),
                    _ => PaletteTemplate::Transform.handles(),
                };
                let mut node = FlowNode::new(id, x, y)
                    .label(label)
                    .size(170.0, 58.0)
                    .handles(handles);
                if let Some(kind) = node_type {
                    node = node.node_type(kind);
                }
                node
            })
            .collect();

        let restored_edges = edges
            .into_iter()
            .map(|item| {
                let SavedEdge {
                    id,
                    source,
                    target,
                    color,
                } = item;
                let mut edge = FlowEdge::new(id, source, target).stroke_width(2.0);
                if let Some(c) = color {
                    edge = edge.color(c);
                }
                edge
            })
            .collect();

        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(restored_nodes);
            state.set_edges(restored_edges);
            state.set_viewport(Viewport {
                x: viewport_x,
                y: viewport_y,
                zoom: viewport_zoom,
            });
            cx.notify();
        });
        self.toast_message = "Restored graph & viewport from JSON snapshot".into();
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.next_id = 4;
        let (nodes, edges) = Self::initial_graph();
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            cx.notify();
        });
        self.toast_message = "Reset pipeline builder".into();
        cx.notify();
    }

    fn render_palette(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let items = PaletteTemplate::ALL.iter().enumerate().map(|(i, tpl)| {
            let tpl = *tpl;
            div()
                .id(("palette-item", i))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(6.0))
                .bg(tokens.pane)
                .border_1()
                .border_color(tokens.line)
                .hover(|style| style.bg(tokens.button_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.add_node(tpl, cx);
                }))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(4.0)).h(px(26.0)).rounded(px(2.0)).bg(rgb(tpl.accent())))
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(tokens.fg_strong)
                                        .child(tpl.title()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(tokens.muted)
                                        .child(tpl.subtitle()),
                                ),
                        ),
                )
        });

        v_flex()
            .w(px(220.0))
            .h_full()
            .bg(tokens.sidebar)
            .border_r_1()
            .border_color(tokens.sidebar_line)
            .p(px(12.0))
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child("NODE PALETTE"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(tokens.muted)
                    .pb_1()
                    .child("Click a template or drag any handle onto empty canvas to spawn & auto-wire a node."),
            )
            .children(items)
            .child(
                div()
                    .mt_auto()
                    .pt_2()
                    .border_t_1()
                    .border_color(tokens.line)
                    .text_xs()
                    .text_color(tokens.muted)
                    .child(self.toast_message.clone()),
            )
            .into_any_element()
    }
}

impl EventEmitter<DashboardEvent> for BuilderSpace {}

impl Focusable for BuilderSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for BuilderSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let banner = info_banner(
            "Flow Builder — Edge-Drop Spawn, Fit Selection & Save/Restore",
            "Drag any handle onto empty canvas to spawn & wire a new node, use Fit Sel to zoom to selection, or Save/Restore JSON snapshots.",
            &tokens,
        );

        h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(self.render_palette(&tokens, cx))
            .child(canvas_shell(
                self.flow.clone(),
                self.controls.clone(),
                self.minimap.clone(),
                Some(banner),
                &tokens,
            ))
    }
}

impl Dashboard for BuilderSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Flow Builder";
    const DESCRIPTION: &'static str =
        "Interactive node palette, snap-to-grid, undo/redo, and JSON save & restore";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Combines React Flow's Drag & Drop palette and Save & Restore examples with snap-to-grid and undo/redo.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.snap_grid = (20.0, 20.0);
            flow_state.proximity_connect_radius = Some(140.0);
            flow_state.easy_connect = true;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Cross)
                .node_renderer("trigger", |node, _w, cx| {
                    render_accent_node(node, ACCENT_AMBER, "TRIGGER", None, cx)
                })
                .node_renderer("transform", |node, _w, cx| {
                    render_accent_node(node, ACCENT_BLUE, "TRANSFORM", None, cx)
                })
                .node_renderer("condition", |node, _w, cx| {
                    render_accent_node(node, ACCENT_VIOLET, "CONDITION", None, cx)
                })
                .node_renderer("filter", |node, _w, cx| {
                    render_accent_node(node, ACCENT_CYAN, "FILTER", None, cx)
                })
                .node_renderer("output", |node, _w, cx| {
                    render_accent_node(node, ACCENT_EMERALD, "OUTPUT", None, cx)
                })
                .default_renderer(|node, _w, cx| {
                    render_accent_node(node, ACCENT_ROSE, "NODE", None, cx)
                })
                .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
                .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
                .viewport_portal(|viewport, _w, cx| {
                    let tokens = Tokens::current(cx);
                    let (px_x, px_y) = viewport.flow_to_screen(gpui_flow::FlowPoint::new(60.0, 68.0));
                    div()
                        .absolute()
                        .left(px(px_x))
                        .top(px(px_y))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(5.0))
                        .bg(tokens.pane)
                        .border_1()
                        .border_color(rgb(ACCENT_CYAN))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(ACCENT_CYAN))
                        .child("ViewportPortal (60, 68) · Easy Connect ON")
                        .into_any_element()
                })
                .on_connect_end_on_pane(|drop, flow_state| {
                    flow_state.push_undo();
                    let next_idx = flow_state.nodes.len() + 1;
                    let new_id: SharedString = format!("drop-{next_idx}").into();
                    for n in &mut flow_state.nodes {
                        n.selected = false;
                    }
                    let mut node = FlowNode::new(
                        new_id.clone(),
                        drop.flow_position.x - 82.0,
                        drop.flow_position.y - 29.0,
                    )
                    .label(format!("Drop Node {next_idx}"))
                    .node_type("transform")
                    .size(165.0, 58.0)
                    .handles(PaletteTemplate::Transform.handles());
                    node.selected = true;
                    flow_state.nodes.push(node);
                    flow_state.rebuild_lookup();

                    let (source, target) = match drop.from_type {
                        HandleType::Source => (drop.from_node.clone(), new_id.clone()),
                        HandleType::Target => (new_id.clone(), drop.from_node.clone()),
                    };
                    let edge_id = format!("e-drop-{source}-{target}");
                    flow_state.edges.push(
                        FlowEdge::new(edge_id, source, target)
                            .color(ACCENT_EMERALD)
                            .stroke_width(2.2)
                            .animated(true)
                            .label("dropped"),
                    );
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
            snap_to_grid: false,
            helper_lines_enabled: true,
            proximity_connect: true,
            next_id: 4,
            saved_snapshot: None,
            toast_message: "Ready — click any template to add".into(),
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let snap_btn = action::toolbar_button(
            "builder-snap",
            IconName::LayoutGrid,
            "Toggle 20px snap to grid",
            (Intent::Neutral, false),
            cx,
        )
        .label("Snap Grid")
        .latched(self.snap_to_grid)
        .on_click(cx.listener(|this, _, _, cx| {
            this.toggle_snap(cx);
        }));

        let save_btn = action::toolbar_button(
            "builder-save",
            IconName::Save,
            "Save graph and viewport to JSON snapshot",
            (Intent::Neutral, false),
            cx,
        )
        .label("Save JSON")
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_snapshot(cx);
        }));

        let restore_btn = action::toolbar_button(
            "builder-restore",
            IconName::Undo2,
            "Restore graph and viewport from saved JSON snapshot",
            (Intent::Neutral, false),
            cx,
        )
        .label("Restore")
        .on_click(cx.listener(|this, _, _, cx| {
            this.restore_snapshot(cx);
        }));

        let undo_depth = self.state.read(cx).undo_depth();
        let redo_depth = self.state.read(cx).redo_depth();
        let undo_label = if undo_depth > 0 {
            format!("Undo ({undo_depth})")
        } else {
            "Undo".to_string()
        };
        let redo_label = if redo_depth > 0 {
            format!("Redo ({redo_depth})")
        } else {
            "Redo".to_string()
        };

        let undo_btn = action::toolbar_button(
            "builder-undo",
            IconName::RotateCcw,
            "Undo last graph edit",
            (Intent::Neutral, false),
            cx,
        )
        .label(undo_label)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.undo();
                cx.notify();
            });
            cx.notify();
        }));

        let redo_btn = action::toolbar_button(
            "builder-redo",
            IconName::RotateCw,
            "Redo last undone edit",
            (Intent::Neutral, false),
            cx,
        )
        .label(redo_label)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.redo();
                cx.notify();
            });
            cx.notify();
        }));

        let copy_btn = action::toolbar_button(
            "builder-copy",
            IconName::Copy,
            "Copy selected nodes & internal edges (Cmd+C)",
            (Intent::Neutral, false),
            cx,
        )
        .label("Copy")
        .on_click(cx.listener(|this, _, _, cx| {
            let count = this.state.update(cx, |state, _| state.copy_selected());
            this.toast_message = if count > 0 {
                format!("Copied {count} node(s) — press Cmd+V or Paste").into()
            } else {
                "Select one or more nodes first to copy".into()
            };
            cx.notify();
        }));

        let paste_btn = action::toolbar_button(
            "builder-paste",
            IconName::Clipboard,
            "Paste copied nodes & internal edges (Cmd+V)",
            (Intent::Neutral, false),
            cx,
        )
        .label("Paste")
        .on_click(cx.listener(|this, _, _, cx| {
            let count = this.state.update(cx, |state, cx| {
                let pasted = state.paste_clipboard();
                if pasted > 0 {
                    cx.notify();
                }
                pasted
            });
            this.toast_message = if count > 0 {
                format!("Pasted {count} node(s) — use Arrow keys to nudge").into()
            } else {
                "Clipboard empty — select nodes and press Cmd+C".into()
            };
            cx.notify();
        }));

        let guides_btn = action::toolbar_button(
            "builder-guides",
            IconName::Crosshair,
            "Toggle smart alignment helper lines while dragging nodes",
            (Intent::Neutral, false),
            cx,
        )
        .label("Guides")
        .latched(self.helper_lines_enabled)
        .on_click(cx.listener(|this, _, _, cx| {
            this.helper_lines_enabled = !this.helper_lines_enabled;
            let enabled = this.helper_lines_enabled;
            this.state.update(cx, |state, cx| {
                state.snap_helper_lines = enabled;
                if enabled {
                    if let Some(selected_id) = state.selected_node_id()
                        && let Some(node) = state.get_node(&selected_id)
                    {
                        let (sx, sy, guides) = state.compute_helper_snap(
                            std::slice::from_ref(&selected_id),
                            &selected_id,
                            node.position.x,
                            node.position.y,
                            24.0,
                        );
                        if let Some(n) = state.get_node_mut(&selected_id) {
                            n.position.x = sx;
                            n.position.y = sy;
                        }
                        state.helper_lines = guides;
                    }
                } else {
                    state.helper_lines = gpui_flow::HelperLines::default();
                }
                cx.notify();
            });
            this.toast_message = if enabled {
                "Smart alignment guides ON — drag any node to snap".into()
            } else {
                "Smart alignment guides OFF".into()
            };
            cx.notify();
        }));

        let proximity_btn = action::toolbar_button(
            "builder-proximity",
            IconName::Link,
            "Auto-connect dragged nodes to their closest neighbor within 140px",
            (Intent::Neutral, false),
            cx,
        )
        .label("Proximity")
        .latched(self.proximity_connect)
        .on_click(cx.listener(|this, _, _, cx| {
            this.proximity_connect = !this.proximity_connect;
            let enabled = this.proximity_connect;
            this.state.update(cx, |state, cx| {
                state.proximity_connect_radius = if enabled { Some(140.0) } else { None };
                if !enabled {
                    state.proximity_preview = None;
                }
                cx.notify();
            });
            this.toast_message = if enabled {
                "Proximity auto-connect ON — drag any node near another to wire it".into()
            } else {
                "Proximity auto-connect OFF".into()
            };
            cx.notify();
        }));

        let align_btn = action::toolbar_button(
            "builder-align-row",
            IconName::Columns2,
            "Align selected nodes (or all nodes) into an evenly spaced horizontal row",
            (Intent::Neutral, false),
            cx,
        )
        .label("Align Row")
        .on_click(cx.listener(|this, _, _, cx| {
            let count = this.state.update(cx, |state, cx| {
                let selected_count = state.nodes.iter().filter(|n| n.selected).count();
                if selected_count < 2 {
                    state.select_all();
                }
                let aligned = state.align_selected_top();
                state.distribute_selected_horizontally();
                cx.notify();
                aligned
            });
            this.toast_message = format!("Aligned & distributed {count} nodes evenly").into();
            cx.notify();
        }));

        let fit_sel_btn = action::toolbar_button(
            "builder-fit-selection",
            IconName::Maximize2,
            "Zoom viewport to frame only the currently selected nodes",
            (Intent::Neutral, false),
            cx,
        )
        .label("Fit Sel")
        .on_click(cx.listener(|this, _, _, cx| {
            let fitted = this.state.update(cx, |state, cx| {
                let ok =
                    state.fit_selection_animated(80.0, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT, 320);
                if ok {
                    cx.notify();
                }
                ok
            });
            this.toast_message = if fitted {
                "Framed selected node(s) in viewport".into()
            } else {
                "Select one or more nodes first to fit selection".into()
            };
            cx.notify();
        }));

        let export_svg_btn = action::toolbar_button(
            "builder-export-svg",
            IconName::Download,
            "Export current graph as a standalone SVG file",
            (Intent::Neutral, false),
            cx,
        )
        .label("Export SVG")
        .on_click(cx.listener(|this, _, _, cx| {
            let svg = this.state.read(cx).export_svg(true);
            let out_path = "/tmp/subspace-flow-builder.svg";
            this.toast_message = match std::fs::write(out_path, svg.as_bytes()) {
                Ok(()) => format!("Exported SVG ({} bytes) → {out_path}", svg.len()).into(),
                Err(err) => format!("SVG export failed: {err}").into(),
            };
            cx.notify();
        }));

        let export_png_btn = action::toolbar_button(
            "builder-export-png",
            IconName::Download,
            "Export current graph as a standalone PNG image",
            (Intent::Neutral, false),
            cx,
        )
        .label("PNG")
        .on_click(cx.listener(|this, _, _, cx| {
            let png = this.state.read(cx).export_png(true);
            let out_path = "/tmp/subspace-flow-builder.png";
            this.toast_message = match std::fs::write(out_path, &png) {
                Ok(()) => format!("Exported PNG ({} bytes) → {out_path}", png.len()).into(),
                Err(err) => format!("PNG export failed: {err}").into(),
            };
            cx.notify();
        }));

        Some(
            h_flex()
                .gap_1()
                .child(snap_btn)
                .child(guides_btn)
                .child(proximity_btn)
                .child(align_btn)
                .child(fit_sel_btn)
                .child(export_svg_btn)
                .child(export_png_btn)
                .child(copy_btn)
                .child(paste_btn)
                .child(save_btn)
                .child(restore_btn)
                .child(undo_btn)
                .child(redo_btn)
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
