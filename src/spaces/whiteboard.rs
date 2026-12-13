//! Whiteboard Space (Excalidraw-style): freeform diagramming canvas built on
//! `gpui-flow` with geometric shape nodes (Rectangle, Rounded Rect, Ellipse,
//! Diamond, Free-standing Text), color swatches, constrained resizing, and
//! drag-to-connect arrows.

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, HandleType, MarkerType, Minimap, NodeShape,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder,
    Point, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    px, rgb, rgba,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, render_context_menu, render_node_toolbar,
    sync_flow_theme,
};

use crate::spaces::whiteboard_excalidraw::{export_to_excalidraw, import_from_excalidraw};
use crate::spaces::whiteboard_mermaid::{export_to_mermaid, import_from_mermaid};

pub const ID: &str = "whiteboard";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportFormat {
    Mermaid,
    Excalidraw,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewMode {
    Canvas,
    ViewAsMermaid,
    ViewAsExcalidraw,
}

const SHAPE_PALETTE: &[(NodeShape, &str, &str, &str)] = &[
    (NodeShape::Rectangle, "rect", "Rectangle", "Sharp 90° box"),
    (
        NodeShape::RoundedRect,
        "rounded",
        "Rounded Box",
        "Soft corner card",
    ),
    (NodeShape::Ellipse, "ellipse", "Ellipse", "Oval / terminator"),
    (NodeShape::Diamond, "diamond", "Diamond", "Decision / branch"),
    (NodeShape::Text, "text", "Text Note", "Free-standing label"),
];

const SWATCHES: &[(&str, u32)] = &[
    ("Blue", ACCENT_BLUE),
    ("Emerald", ACCENT_EMERALD),
    ("Violet", ACCENT_VIOLET),
    ("Amber", ACCENT_AMBER),
    ("Rose", ACCENT_ROSE),
    ("Cyan", ACCENT_CYAN),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConnectorStyle {
    SmoothStep,
    Bezier,
    Straight,
}

impl ConnectorStyle {
    fn next(self) -> Self {
        match self {
            Self::SmoothStep => Self::Bezier,
            Self::Bezier => Self::Straight,
            Self::Straight => Self::SmoothStep,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::SmoothStep => "Arrow: Step",
            Self::Bezier => "Arrow: Curve",
            Self::Straight => "Arrow: Straight",
        }
    }

    fn edge_type(self) -> EdgeType {
        match self {
            Self::SmoothStep => EdgeType::SmoothStep {
                border_radius: 10.0,
                offset: 20.0,
            },
            Self::Bezier => EdgeType::Bezier { curvature: 0.3 },
            Self::Straight => EdgeType::Straight,
        }
    }
}

pub struct WhiteboardSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    preview_state: Entity<FlowState>,
    preview_flow: Entity<FlowGraph>,
    preview_controls: Entity<Controls>,
    preview_minimap: Entity<Minimap>,
    preview_mode: PreviewMode,
    active_shape: NodeShape,
    active_color: u32,
    connector_style: ConnectorStyle,
    snap_to_grid: bool,
    helper_lines_enabled: bool,
    show_export_panel: bool,
    export_format: ExportFormat,
    next_id: usize,
    toast_message: SharedString,
}

impl WhiteboardSpace {
    fn shape_handles(shape: NodeShape) -> Vec<HandleDef> {
        if shape == NodeShape::Text {
            return Vec::new();
        }
        vec![
            HandleDef::target(HandlePosition::Left).id("in-left"),
            HandleDef::source(HandlePosition::Right).id("out-right"),
            HandleDef::target(HandlePosition::Top).id("in-top"),
            HandleDef::source(HandlePosition::Bottom).id("out-bottom"),
        ]
    }

    fn default_size(shape: NodeShape) -> (f32, f32) {
        match shape {
            NodeShape::Rectangle => (160.0, 68.0),
            NodeShape::RoundedRect => (170.0, 68.0),
            NodeShape::Ellipse => (160.0, 74.0),
            NodeShape::Diamond => (154.0, 96.0),
            NodeShape::Text => (210.0, 38.0),
        }
    }

    fn make_shape_node(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        shape: NodeShape,
        x: f32,
        y: f32,
        color: u32,
    ) -> FlowNode {
        let (w, h) = Self::default_size(shape);
        FlowNode::new(id, x, y)
            .label(label)
            .node_type("shape")
            .shape(shape)
            .stroke_color(color)
            .fill_color(color)
            .size(w, h)
            .min_size(84.0, 36.0)
            .max_size(420.0, 260.0)
            .resizable(true)
            .handles(Self::shape_handles(shape))
    }

    pub(crate) fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let title = Self::make_shape_node(
            "wb-title",
            "Auth & Request Flow — Freeform Whiteboard",
            NodeShape::Text,
            60.0,
            24.0,
            ACCENT_BLUE,
        )
        .size(340.0, 36.0);

        let client = Self::make_shape_node(
            "wb-client",
            "Client App",
            NodeShape::Ellipse,
            40.0,
            152.0,
            ACCENT_BLUE,
        )
        .size(140.0, 64.0);

        let gateway = Self::make_shape_node(
            "wb-gateway",
            "API Gateway",
            NodeShape::RoundedRect,
            270.0,
            154.0,
            ACCENT_VIOLET,
        )
        .size(150.0, 62.0);

        let mut decision = Self::make_shape_node(
            "wb-auth",
            "Valid JWT?",
            NodeShape::Diamond,
            510.0,
            140.0,
            ACCENT_AMBER,
        )
        .size(144.0, 88.0);
        decision.selected = true;

        let service = Self::make_shape_node(
            "wb-service",
            "Core Service",
            NodeShape::Rectangle,
            745.0,
            88.0,
            ACCENT_EMERALD,
        )
        .size(146.0, 60.0);

        let reject = Self::make_shape_node(
            "wb-reject",
            "401 Reject",
            NodeShape::Rectangle,
            745.0,
            222.0,
            ACCENT_ROSE,
        )
        .size(146.0, 60.0);

        let db = Self::make_shape_node(
            "wb-db",
            "Postgres DB",
            NodeShape::Ellipse,
            975.0,
            86.0,
            ACCENT_CYAN,
        )
        .size(140.0, 64.0);

        let note = Self::make_shape_node(
            "wb-note",
            "Tip: drag any shape corner to resize",
            NodeShape::Text,
            520.0,
            280.0,
            ACCENT_AMBER,
        )
        .size(240.0, 34.0);

        let nodes = vec![title, client, gateway, decision, service, reject, db, note];

        let edges = vec![
            FlowEdge::new("wb-e1", "wb-client", "wb-gateway")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .label("HTTPS")
                .color(ACCENT_BLUE)
                .stroke_width(2.2)
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("wb-e2", "wb-gateway", "wb-auth")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .label("verify")
                .color(ACCENT_VIOLET)
                .stroke_width(2.2)
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("wb-e3", "wb-auth", "wb-service")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .label("yes")
                .color(ACCENT_EMERALD)
                .stroke_width(2.2)
                .animated(true)
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("wb-e4", "wb-auth", "wb-reject")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .label("no")
                .color(ACCENT_ROSE)
                .dashed(true)
                .stroke_width(2.0)
                .marker_end(MarkerType::ArrowClosed),
            FlowEdge::new("wb-e5", "wb-service", "wb-db")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .label("query")
                .color(ACCENT_CYAN)
                .stroke_width(2.2)
                .marker_end(MarkerType::ArrowClosed),
        ];

        (nodes, edges)
    }

    fn spawn_shape(&mut self, shape: NodeShape, cx: &mut Context<Self>) {
        self.active_shape = shape;
        let id_num = self.next_id;
        self.next_id += 1;
        let color = self.active_color;
        let title = SHAPE_PALETTE
            .iter()
            .find(|(s, _, _, _)| *s == shape)
            .map(|(_, _, label, _)| *label)
            .unwrap_or("Shape");

        let offset_x = 180.0 + ((id_num % 4) as f32) * 195.0;
        let offset_y = 330.0 + (((id_num / 4) % 3) as f32) * 105.0;

        let mut node = Self::make_shape_node(
            format!("wb-{id_num}"),
            format!("{title} {id_num}"),
            shape,
            offset_x,
            offset_y,
            color,
        );
        node.selected = true;

        self.state.update(cx, |state, cx| {
            state.push_undo();
            for existing in &mut state.nodes {
                existing.selected = false;
            }
            state.nodes.push(node);
            state.rebuild_lookup();
            cx.notify();
        });
        self.toast_message = format!("Added {title} {id_num}").into();
        cx.notify();
    }

    fn apply_color_to_selected(&mut self, color: u32, name: &str, cx: &mut Context<Self>) {
        self.active_color = color;
        let updated = self.state.update(cx, |state, cx| {
            let mut count = 0usize;
            for node in &mut state.nodes {
                if node.selected {
                    node.stroke_color = Some(color);
                    node.fill_color = Some(color);
                    count += 1;
                }
            }
            if count > 0 {
                cx.notify();
            }
            count
        });
        self.toast_message = if updated > 0 {
            format!("Recolored {updated} shape(s) to {name}").into()
        } else {
            format!("Active shape color: {name}").into()
        };
        cx.notify();
    }

    fn set_preview_mode(&mut self, mode: PreviewMode, cx: &mut Context<Self>) {
        self.preview_mode = mode;
        match mode {
            PreviewMode::Canvas => {
                self.toast_message = "Editing live Whiteboard canvas".into();
            }
            PreviewMode::ViewAsMermaid => {
                self.export_format = ExportFormat::Mermaid;
                self.show_export_panel = true;
                let (orig_count, imported) = {
                    let snapshot = self.state.read(cx);
                    let exp = export_to_mermaid(&snapshot.nodes, &snapshot.edges);
                    (snapshot.nodes.len(), import_from_mermaid(&exp.source))
                };
                let kept = imported.nodes.len();
                let edges = imported.edges.len();
                self.preview_state.update(cx, |s, cx| {
                    s.set_nodes(imported.nodes);
                    s.set_edges(imported.edges);
                    s.interactive = false;
                    s.fit_view(32.0, DEFAULT_FIT_WIDTH - 300.0, DEFAULT_FIT_HEIGHT);
                    cx.notify();
                });
                self.toast_message = format!(
                    "Lossy preview · View as Mermaid ({kept}/{orig_count} nodes, {edges} edges)"
                )
                .into();
            }
            PreviewMode::ViewAsExcalidraw => {
                self.export_format = ExportFormat::Excalidraw;
                self.show_export_panel = true;
                let (orig_count, imported) = {
                    let snapshot = self.state.read(cx);
                    let exp = export_to_excalidraw(&snapshot.nodes, &snapshot.edges);
                    (snapshot.nodes.len(), import_from_excalidraw(&exp.json))
                };
                let kept = imported.nodes.len();
                let edges = imported.edges.len();
                self.preview_state.update(cx, |s, cx| {
                    s.set_nodes(imported.nodes);
                    s.set_edges(imported.edges);
                    s.interactive = false;
                    s.fit_view(32.0, DEFAULT_FIT_WIDTH - 300.0, DEFAULT_FIT_HEIGHT);
                    cx.notify();
                });
                self.toast_message = format!(
                    "Lossy preview · View as Excalidraw ({kept}/{orig_count} nodes, {edges} edges)"
                )
                .into();
            }
        }
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.preview_mode = PreviewMode::Canvas;
        let (nodes, edges) = Self::initial_graph();
        self.next_id = 1;
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.fit_view(48.0, DEFAULT_FIT_WIDTH - 120.0, DEFAULT_FIT_HEIGHT);
            cx.notify();
        });
        self.toast_message = "Reset whiteboard to starter diagram".into();
        cx.notify();
    }

    fn render_palette(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let shape_items = SHAPE_PALETTE.iter().map(|&(shape, id_slug, label, desc)| {
            let active = self.active_shape == shape;
            let border = if active {
                rgb(self.active_color).into()
            } else {
                tokens.line
            };
            div()
                .id(SharedString::from(format!("wb-shape-{id_slug}")))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(7.0))
                .bg(if active { tokens.button_on } else { tokens.pane })
                .border_1()
                .border_color(border)
                .hover(|s| s.bg(tokens.button_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.spawn_shape(shape, cx);
                }))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(shape_glyph(shape, self.active_color))
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(tokens.fg_strong)
                                        .child(label),
                                )
                                .child(div().text_xs().text_color(tokens.muted).child(desc)),
                        ),
                )
        });

        let swatch_row = h_flex().gap_1p5().children(SWATCHES.iter().enumerate().map(
            |(idx, &(name, color))| {
                let active = self.active_color == color;
                let mut dot = div()
                    .id(("wb-swatch", idx))
                    .cursor_pointer()
                    .size(px(22.0))
                    .rounded(px(6.0))
                    .bg(rgb(color))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_color_to_selected(color, name, cx);
                    }));
                if active {
                    dot = dot.border_2().border_color(tokens.fg_strong);
                }
                dot
            },
        ));

        let selected_info = {
            let snapshot = self.state.read(cx);
            snapshot.nodes.iter().find(|n| n.selected).cloned()
        };

        let selected_card: AnyElement = if let Some(node) = selected_info {
            let nid = node.id.clone();
            let keep_ar = node.keep_aspect_ratio;
            let w = node
                .width
                .or_else(|| node.measured_width.map(|p| p.as_f32()))
                .unwrap_or(160.0);
            let h = node
                .height
                .or_else(|| node.measured_height.map(|p| p.as_f32()))
                .unwrap_or(68.0);
            let shape_name = match node.shape {
                Some(NodeShape::Rectangle) => "Rectangle",
                Some(NodeShape::RoundedRect) => "Rounded Box",
                Some(NodeShape::Ellipse) => "Ellipse",
                Some(NodeShape::Diamond) => "Diamond",
                Some(NodeShape::Text) => "Text Note",
                None => "Node",
            };
            let state_ar = self.state.clone();
            v_flex()
                .gap_1p5()
                .p(px(8.0))
                .rounded(px(7.0))
                .bg(tokens.pane)
                .border_1()
                .border_color(tokens.line)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_strong)
                        .child(format!("{shape_name} · {:.0}×{:.0}", w, h)),
                )
                .child(
                    div()
                        .id("wb-lock-ar")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .bg(if keep_ar {
                            tokens.button_on
                        } else {
                            tokens.sidebar
                        })
                        .border_1()
                        .border_color(if keep_ar {
                            rgb(ACCENT_BLUE).into()
                        } else {
                            tokens.line
                        })
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tokens.fg_strong)
                        .child(if keep_ar {
                            "Aspect Ratio: Locked"
                        } else {
                            "Aspect Ratio: Free"
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            state_ar.update(cx, |s, cx| {
                                if let Some(n) = s.get_node_mut(&nid) {
                                    n.keep_aspect_ratio = !n.keep_aspect_ratio;
                                }
                                cx.notify();
                            });
                            this.toast_message = if !keep_ar {
                                "Locked resize aspect ratio on selected shape".into()
                            } else {
                                "Unlocked free resize on selected shape".into()
                            };
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child("Select any shape to recolor or lock its resize aspect ratio.")
                .into_any_element()
        };

        v_flex()
            .w(px(214.0))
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
                    .text_color(tokens.muted)
                    .child("SHAPES"),
            )
            .children(shape_items)
            .child(
                div()
                    .pt_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child("COLOR"),
            )
            .child(swatch_row)
            .child(
                div()
                    .pt_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child("SELECTED"),
            )
            .child(selected_card)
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

    fn render_export_panel(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let snapshot = self.state.read(cx);
        let (title, ext, file_path, source_text, losses) = match self.export_format {
            ExportFormat::Mermaid => {
                let exp = export_to_mermaid(&snapshot.nodes, &snapshot.edges);
                (
                    "MERMAID EXPORT",
                    ".mmd",
                    "/tmp/subspace-flow-whiteboard.mmd",
                    exp.source,
                    exp.losses,
                )
            }
            ExportFormat::Excalidraw => {
                let exp = export_to_excalidraw(&snapshot.nodes, &snapshot.edges);
                (
                    "EXCALIDRAW EXPORT",
                    ".excalidraw",
                    "/tmp/subspace-flow-whiteboard.excalidraw",
                    exp.json,
                    exp.losses,
                )
            }
        };
        let loss_count = losses.len();
        let format = self.export_format;
        let source_for_save = source_text.clone();
        let source_for_import = source_text.clone();
        let preview_text: String = source_text.lines().take(24).collect::<Vec<_>>().join("\n");

        let tab_mmd = div()
            .id("wb-tab-mmd")
            .cursor_pointer()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(5.0))
            .bg(if format == ExportFormat::Mermaid {
                tokens.button_on
            } else {
                tokens.pane
            })
            .border_1()
            .border_color(if format == ExportFormat::Mermaid {
                rgb(ACCENT_BLUE).into()
            } else {
                tokens.line
            })
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.fg_strong)
            .child("Mermaid")
            .on_click(cx.listener(|this, _, _, cx| {
                this.export_format = ExportFormat::Mermaid;
                cx.notify();
            }));

        let tab_exc = div()
            .id("wb-tab-exc")
            .cursor_pointer()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(5.0))
            .bg(if format == ExportFormat::Excalidraw {
                tokens.button_on
            } else {
                tokens.pane
            })
            .border_1()
            .border_color(if format == ExportFormat::Excalidraw {
                rgb(ACCENT_BLUE).into()
            } else {
                tokens.line
            })
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.fg_strong)
            .child("Excalidraw")
            .on_click(cx.listener(|this, _, _, cx| {
                this.export_format = ExportFormat::Excalidraw;
                cx.notify();
            }));

        let loss_rows = losses.iter().map(|loss| {
            h_flex()
                .gap_1p5()
                .items_start()
                .child(
                    div()
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(rgba((ACCENT_AMBER << 8) | 0x26))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ACCENT_AMBER))
                        .child(loss.category),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(tokens.muted)
                        .child(loss.message.clone()),
                )
        });

        let save_btn = div()
            .id("wb-save-export")
            .cursor_pointer()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(5.0))
            .bg(tokens.pane)
            .border_1()
            .border_color(rgb(ACCENT_BLUE))
            .hover(|s| s.bg(tokens.button_hover))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.fg_strong)
            .child(format!("Save {ext}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toast_message = match std::fs::write(file_path, source_for_save.as_bytes()) {
                    Ok(()) => format!("Saved ({} bytes) → {file_path}", source_for_save.len()).into(),
                    Err(err) => format!("Save failed: {err}").into(),
                };
                cx.notify();
            }));

        let import_btn = div()
            .id("wb-import-export")
            .cursor_pointer()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(5.0))
            .bg(tokens.pane)
            .border_1()
            .border_color(rgb(ACCENT_AMBER))
            .hover(|s| s.bg(tokens.button_hover))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.fg_strong)
            .child("Round-Trip Import")
            .on_click(cx.listener(move |this, _, _, cx| {
                let (nodes, edges, skipped, name) = match format {
                    ExportFormat::Mermaid => {
                        let imp = import_from_mermaid(&source_for_import);
                        (imp.nodes, imp.edges, imp.losses.len(), "Mermaid")
                    }
                    ExportFormat::Excalidraw => {
                        let imp = import_from_excalidraw(&source_for_import);
                        (imp.nodes, imp.edges, imp.losses.len(), "Excalidraw")
                    }
                };
                let n = nodes.len();
                let e = edges.len();
                this.state.update(cx, |state, cx| {
                    state.push_undo();
                    state.set_nodes(nodes);
                    state.set_edges(edges);
                    state.fit_view(48.0, DEFAULT_FIT_WIDTH - 480.0, DEFAULT_FIT_HEIGHT);
                    cx.notify();
                });
                this.toast_message = format!(
                    "Re-imported {name} ({n} shapes, {e} edges, {skipped} notes) — Cmd+Z to restore"
                )
                .into();
                cx.notify();
            }));

        v_flex()
            .w(px(292.0))
            .h_full()
            .bg(tokens.sidebar)
            .border_l_1()
            .border_color(tokens.sidebar_line)
            .p(px(12.0))
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_strong)
                            .child(title),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(rgba((ACCENT_AMBER << 8) | 0x26))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENT_AMBER))
                            .child(format!("{loss_count} lossy items")),
                    ),
            )
            .child(h_flex().gap_1().child(tab_mmd).child(tab_exc))
            .child(h_flex().gap_1p5().child(save_btn).child(import_btn))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child("WHAT IS LOST IN THIS FORMAT"),
            )
            .child(
                v_flex()
                    .gap_1()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(tokens.pane)
                    .border_1()
                    .border_color(tokens.line)
                    .children(loss_rows),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child(format!("GENERATED SOURCE ({ext})")),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(tokens.pane)
                    .border_1()
                    .border_color(tokens.line)
                    .text_xs()
                    .text_color(tokens.fg_strong)
                    .child(preview_text),
            )
            .into_any_element()
    }
}

fn shape_glyph(shape: NodeShape, color: u32) -> AnyElement {
    let tint = rgba((color << 8) | 0x2c);
    let border = rgb(color);
    match shape {
        NodeShape::Rectangle => div()
            .w(px(18.0))
            .h(px(14.0))
            .bg(tint)
            .border_1()
            .border_color(border)
            .into_any_element(),
        NodeShape::RoundedRect => div()
            .w(px(18.0))
            .h(px(14.0))
            .rounded(px(4.0))
            .bg(tint)
            .border_1()
            .border_color(border)
            .into_any_element(),
        NodeShape::Ellipse => div()
            .w(px(18.0))
            .h(px(14.0))
            .rounded_full()
            .bg(tint)
            .border_1()
            .border_color(border)
            .into_any_element(),
        NodeShape::Diamond => div()
            .w(px(18.0))
            .h(px(16.0))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<_>, (), window: &mut Window, _cx: &mut App| {
                        paint_diamond(bounds, color, 1.5, window);
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        NodeShape::Text => div()
            .w(px(18.0))
            .h(px(14.0))
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(border)
            .child("T")
            .into_any_element(),
    }
}

fn paint_diamond(bounds: Bounds<gpui_kit::Pixels>, color: u32, stroke_w: f32, window: &mut Window) {
    let x = bounds.origin.x;
    let y = bounds.origin.y;
    let w = bounds.size.width;
    let h = bounds.size.height;
    let top = Point::new(x + w * 0.5, y + px(1.5));
    let right = Point::new(x + w - px(1.5), y + h * 0.5);
    let bottom = Point::new(x + w * 0.5, y + h - px(1.5));
    let left = Point::new(x + px(1.5), y + h * 0.5);

    let mut fill_path = PathBuilder::fill();
    fill_path.move_to(top);
    fill_path.line_to(right);
    fill_path.line_to(bottom);
    fill_path.line_to(left);
    fill_path.close();
    if let Ok(path) = fill_path.build() {
        window.paint_path(path, rgba((color << 8) | 0x26));
    }

    let mut stroke_path = PathBuilder::stroke(px(stroke_w));
    stroke_path.move_to(top);
    stroke_path.line_to(right);
    stroke_path.line_to(bottom);
    stroke_path.line_to(left);
    stroke_path.line_to(top);
    if let Ok(path) = stroke_path.build() {
        window.paint_path(path, rgb(color));
    }
}

pub fn render_shape_node(node: &FlowNode, cx: &App) -> AnyElement {
    let tokens = Tokens::current(cx);
    let shape = node.shape.unwrap_or(NodeShape::RoundedRect);
    let color = node.stroke_color.unwrap_or(ACCENT_BLUE);
    let w = node.width.unwrap_or(160.0);
    let h = node.height.unwrap_or(68.0);
    let fill_bg = rgba((color << 8) | 0x24);
    let selected = node.selected;
    let border_color = if selected {
        rgb(ACCENT_BLUE)
    } else {
        rgb(color)
    };
    let border_w = if selected { 2.5 } else { 1.75 };
    let diamond_color = if selected { ACCENT_BLUE } else { color };

    match shape {
        NodeShape::Text => div()
            .w(px(w))
            .h(px(h))
            .flex()
            .items_center()
            .px(px(6.0))
            .rounded(px(4.0))
            .when(node.selected, |el| {
                el.border_1()
                    .border_color(rgb(ACCENT_BLUE))
                    .bg(rgba((ACCENT_BLUE << 8) | 0x14))
            })
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element(),
        NodeShape::Diamond => div()
            .relative()
            .w(px(w))
            .h(px(h))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        |_, _, _| (),
                        move |bounds: Bounds<_>, (), window: &mut Window, _cx: &mut App| {
                            paint_diamond(bounds, diamond_color, border_w, window);
                        },
                    )
                    .size_full(),
                ),
            )
            .child(
                div()
                    .px(px(16.0))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element(),
        NodeShape::Ellipse => div()
            .w(px(w))
            .h(px(h))
            .rounded_full()
            .bg(fill_bg)
            .border_2()
            .border_color(border_color)
            .flex()
            .items_center()
            .justify_center()
            .px(px(14.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element(),
        NodeShape::Rectangle => div()
            .w(px(w))
            .h(px(h))
            .bg(fill_bg)
            .border_2()
            .border_color(border_color)
            .flex()
            .items_center()
            .justify_center()
            .px(px(12.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element(),
        NodeShape::RoundedRect => div()
            .w(px(w))
            .h(px(h))
            .rounded(px(12.0))
            .bg(fill_bg)
            .border_2()
            .border_color(border_color)
            .flex()
            .items_center()
            .justify_center()
            .px(px(12.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child(node.label.clone()),
            )
            .into_any_element(),
    }
}

trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }
}

impl<T> WhenExt for T {}

impl EventEmitter<DashboardEvent> for WhiteboardSpace {}

impl Focusable for WhiteboardSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for WhiteboardSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let _ = sync_flow_theme(
            &self.preview_flow,
            &self.preview_controls,
            &self.preview_minimap,
            cx,
        );

        let (active_flow, active_controls, active_minimap, banner) = match self.preview_mode {
            PreviewMode::Canvas => (
                self.flow.clone(),
                self.controls.clone(),
                self.minimap.clone(),
                info_banner(
                    "Whiteboard — Freeform Shapes, Resize & Connect",
                    "Add rectangles, rounded boxes, ellipses, diamonds, or free-standing text; use View as Mermaid / View as Excalidraw to inspect lossy round-trips before exporting.",
                    &tokens,
                ),
            ),
            PreviewMode::ViewAsMermaid => (
                self.preview_flow.clone(),
                self.preview_controls.clone(),
                self.preview_minimap.clone(),
                info_banner(
                    "NATIVE ROUND-TRIP PREVIEW — Mermaid (differs from Mermaid.js renderer)",
                    "Re-imported in gpui-flow. Verified with Mermaid CLI 11.17: destination Mermaid.js renders monochrome dark fills, Dagre curved splines, and 1:1 circles for ((...)). Original canvas is untouched.",
                    &tokens,
                ),
            ),
            PreviewMode::ViewAsExcalidraw => (
                self.preview_flow.clone(),
                self.preview_controls.clone(),
                self.preview_minimap.clone(),
                info_banner(
                    "NATIVE ROUND-TRIP PREVIEW — Excalidraw v2 (differs from Excalidraw.com renderer)",
                    "Re-imported in gpui-flow from spec-complete .excalidraw v2 JSON. Destination Excalidraw.com renders hand-drawn roughjs strokes (roughness: 1, hachure fill) & Virgil font. Original canvas is untouched.",
                    &tokens,
                ),
            ),
        };

        let mut layout = h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(self.render_palette(&tokens, cx))
            .child(canvas_shell(
                active_flow,
                active_controls,
                active_minimap,
                Some(banner),
                &tokens,
            ));

        if self.show_export_panel {
            layout = layout.child(self.render_export_panel(&tokens, cx));
        }

        layout
    }
}

impl Dashboard for WhiteboardSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Whiteboard";
    const DESCRIPTION: &'static str =
        "Excalidraw-style freeform whiteboard with geometric shapes, text notes, resizing, and arrows";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Freeform shape diagramming canvas with Rectangle, Rounded Box, Ellipse, Diamond, and Text nodes.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.snap_grid = (20.0, 20.0);
            flow_state.snap_helper_lines = true;
            flow_state.fit_view(48.0, DEFAULT_FIT_WIDTH - 120.0, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .no_node_chrome()
                .node_renderer("shape", |node, _w, cx| render_shape_node(node, cx))
                .default_renderer(|node, _w, cx| render_shape_node(node, cx))
                .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
                .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
                .on_connect_end_on_pane(|drop, flow_state| {
                    flow_state.push_undo();
                    let next_idx = flow_state.nodes.len() + 1;
                    let new_id: SharedString = format!("wb-drop-{next_idx}").into();
                    for n in &mut flow_state.nodes {
                        n.selected = false;
                    }
                    let mut node = Self::make_shape_node(
                        new_id.clone(),
                        format!("Step {next_idx}"),
                        NodeShape::RoundedRect,
                        drop.flow_position.x - 85.0,
                        drop.flow_position.y - 34.0,
                        ACCENT_BLUE,
                    );
                    node.selected = true;
                    flow_state.nodes.push(node);
                    flow_state.rebuild_lookup();

                    let (source, target) = match drop.from_type {
                        HandleType::Source => (drop.from_node.clone(), new_id.clone()),
                        HandleType::Target => (new_id.clone(), drop.from_node.clone()),
                    };
                    flow_state.edges.push(
                        FlowEdge::new(format!("wb-e-drop-{next_idx}"), source, target)
                            .edge_type(EdgeType::SmoothStep {
                                border_radius: 10.0,
                                offset: 20.0,
                            })
                            .color(ACCENT_BLUE)
                            .stroke_width(2.2)
                            .marker_end(MarkerType::ArrowClosed),
                    );
                })
        });

        let controls = cx.new(|_| {
            Controls::new(state.clone()).container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });
        let minimap = cx.new(|_| {
            Minimap::new(state.clone()).container_bounds(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });

        let preview_state = cx.new(|_| {
            let mut ps = FlowState::new(Vec::new(), Vec::new());
            ps.min_zoom = 0.25;
            ps.interactive = false;
            ps
        });
        let preview_flow = cx.new(|cx| {
            FlowGraph::new(preview_state.clone(), cx)
                .bg_pattern(BackgroundPattern::Cross)
                .no_node_chrome()
                .node_renderer("shape", |node, _w, cx| render_shape_node(node, cx))
                .default_renderer(|node, _w, cx| render_shape_node(node, cx))
        });
        let preview_controls = cx.new(|_| {
            Controls::new(preview_state.clone())
                .container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });
        let preview_minimap = cx.new(|_| {
            Minimap::new(preview_state.clone())
                .container_bounds(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });

        let mut space = Self {
            focus: cx.focus_handle(),
            state,
            flow,
            controls,
            minimap,
            preview_state,
            preview_flow,
            preview_controls,
            preview_minimap,
            preview_mode: PreviewMode::Canvas,
            active_shape: NodeShape::RoundedRect,
            active_color: ACCENT_BLUE,
            connector_style: ConnectorStyle::SmoothStep,
            snap_to_grid: false,
            helper_lines_enabled: true,
            show_export_panel: true,
            export_format: ExportFormat::Excalidraw,
            next_id: 1,
            toast_message: "Ready — click any shape or drag handles to connect".into(),
        };

        if let Ok(mode) = std::env::var("CAPTURE_WHITEBOARD_VIEW") {
            match mode.as_str() {
                "mermaid" => space.set_preview_mode(PreviewMode::ViewAsMermaid, cx),
                "excalidraw" => space.set_preview_mode(PreviewMode::ViewAsExcalidraw, cx),
                _ => {}
            }
        }

        space
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let view_canvas_btn = action::toolbar_button(
            "wb-view-canvas",
            IconName::LayoutGrid,
            "Edit the live native Whiteboard canvas",
            (Intent::Neutral, false),
            cx,
        )
        .label("Canvas")
        .latched(self.preview_mode == PreviewMode::Canvas)
        .on_click(cx.listener(|this, _, _, cx| {
            this.set_preview_mode(PreviewMode::Canvas, cx);
        }));

        let view_mmd_btn = action::toolbar_button(
            "wb-view-mermaid",
            IconName::FileText,
            "Preview what this diagram looks like after a lossy round-trip through Mermaid",
            (Intent::Neutral, false),
            cx,
        )
        .label("View as Mermaid")
        .latched(self.preview_mode == PreviewMode::ViewAsMermaid)
        .on_click(cx.listener(|this, _, _, cx| {
            this.set_preview_mode(PreviewMode::ViewAsMermaid, cx);
        }));

        let view_exc_btn = action::toolbar_button(
            "wb-view-excalidraw",
            IconName::Copy,
            "Preview what this diagram looks like after a lossy round-trip through Excalidraw",
            (Intent::Neutral, false),
            cx,
        )
        .label("View as Excalidraw")
        .latched(self.preview_mode == PreviewMode::ViewAsExcalidraw)
        .on_click(cx.listener(|this, _, _, cx| {
            this.set_preview_mode(PreviewMode::ViewAsExcalidraw, cx);
        }));

        let style_btn = action::toolbar_button(
            "wb-edge-style",
            IconName::GitBranch,
            "Cycle connector arrow style (Step / Curve / Straight)",
            (Intent::Neutral, false),
            cx,
        )
        .label(self.connector_style.label())
        .on_click(cx.listener(|this, _, _, cx| {
            this.connector_style = this.connector_style.next();
            let edge_type = this.connector_style.edge_type();
            this.state.update(cx, |state, cx| {
                state.push_undo();
                for edge in &mut state.edges {
                    edge.edge_type = edge_type;
                }
                cx.notify();
            });
            this.toast_message = format!("Switched connectors to {}", this.connector_style.label()).into();
            cx.notify();
        }));

        let snap_btn = action::toolbar_button(
            "wb-snap",
            IconName::LayoutGrid,
            "Toggle 20px snap-to-grid for shapes",
            (Intent::Neutral, false),
            cx,
        )
        .label("Snap Grid")
        .latched(self.snap_to_grid)
        .on_click(cx.listener(|this, _, _, cx| {
            this.snap_to_grid = !this.snap_to_grid;
            let enabled = this.snap_to_grid;
            this.state.update(cx, |s, cx| {
                s.snap_to_grid = enabled;
                cx.notify();
            });
            cx.notify();
        }));

        let guides_btn = action::toolbar_button(
            "wb-guides",
            IconName::Crosshair,
            "Toggle smart alignment helper lines",
            (Intent::Neutral, false),
            cx,
        )
        .label("Guides")
        .latched(self.helper_lines_enabled)
        .on_click(cx.listener(|this, _, _, cx| {
            this.helper_lines_enabled = !this.helper_lines_enabled;
            let enabled = this.helper_lines_enabled;
            this.state.update(cx, |s, cx| {
                s.snap_helper_lines = enabled;
                cx.notify();
            });
            cx.notify();
        }));

        let export_panel_btn = action::toolbar_button(
            "wb-export-panel",
            IconName::FileText,
            "Toggle live Mermaid / Excalidraw export & loss report drawer",
            (Intent::Neutral, false),
            cx,
        )
        .label("Export / Loss")
        .latched(self.show_export_panel)
        .on_click(cx.listener(|this, _, _, cx| {
            this.show_export_panel = !this.show_export_panel;
            cx.notify();
        }));

        let export_svg_btn = action::toolbar_button(
            "wb-export-svg",
            IconName::Download,
            "Export whiteboard shapes & connectors to SVG",
            (Intent::Neutral, false),
            cx,
        )
        .label("Export SVG")
        .on_click(cx.listener(|this, _, _, cx| {
            let svg = this.state.read(cx).export_svg(true);
            let out_path = "/tmp/subspace-flow-whiteboard.svg";
            this.toast_message = match std::fs::write(out_path, svg.as_bytes()) {
                Ok(()) => format!("Exported SVG ({} bytes) → {out_path}", svg.len()).into(),
                Err(err) => format!("SVG export failed: {err}").into(),
            };
            cx.notify();
        }));

        let reset_btn = action::toolbar_button(
            "wb-reset",
            IconName::RotateCcw,
            "Reset whiteboard to starter diagram",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset")
        .on_click(cx.listener(|this, _, _, cx| {
            this.reset(cx);
        }));

        Some(
            h_flex()
                .gap_1()
                .child(view_canvas_btn)
                .child(view_mmd_btn)
                .child(view_exc_btn)
                .child(style_btn)
                .child(snap_btn)
                .child(guides_btn)
                .child(export_panel_btn)
                .child(export_svg_btn)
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
