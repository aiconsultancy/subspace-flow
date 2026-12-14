//! Flow Builder & Save/Restore Space: recreates React Flow's Drag & Drop
//! Node Palette and Save & Restore (JSON serialization) examples, plus
//! Snap-to-Grid and Undo/Redo controls.

use gpui_flow::{
    BackgroundPattern, ConnectionDrop, Controls, FlowEdge, FlowGraph, FlowNode, FlowPoint,
    FlowState, HandleDef, HandlePosition, HandleType, Minimap,
};
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};
mod document;
mod drop;
mod insertion;

use document::Document;
use std::path::Path;
use std::{cell::RefCell, rc::Rc};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, register_accent_renderers, render_accent_node,
    render_context_menu, render_node_toolbar, sync_flow_theme, tb,
};

pub const ID: &str = "builder";
const PALETTE_NODE_SIZE: (f32, f32) = (175.0, 58.0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum PaletteTemplate {
    Trigger,
    Transform,
    Condition,
    Filter,
    Output,
}

impl Render for PaletteTemplate {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = crate::flow_space::flow_tokens(cx);
        div()
            .p_2()
            .rounded_md()
            .bg(tokens.pane)
            .text_color(tokens.fg_strong)
            .child(self.title())
    }
}

impl PaletteTemplate {
    const ALL: &[Self] = &[
        Self::Trigger,
        Self::Transform,
        Self::Condition,
        Self::Filter,
        Self::Output,
    ];

    fn meta(self) -> (&'static str, &'static str, &'static str, u32) {
        match self {
            Self::Trigger => (
                "trigger",
                "Webhook Trigger",
                "Source-only entry point",
                ACCENT_AMBER,
            ),
            Self::Transform => (
                "transform",
                "Map Transform",
                "Transforms JSON payload",
                ACCENT_BLUE,
            ),
            Self::Condition => (
                "condition",
                "Branch Condition",
                "True →    False ↓",
                ACCENT_VIOLET,
            ),
            Self::Filter => (
                "filter",
                "Stream Filter",
                "Drops unmatched events",
                ACCENT_CYAN,
            ),
            Self::Output => (
                "output",
                "HTTP Sink",
                "Target-only terminal",
                ACCENT_EMERALD,
            ),
        }
    }

    fn id_prefix(self) -> &'static str {
        self.meta().0
    }

    fn title(self) -> &'static str {
        self.meta().1
    }

    fn subtitle(self) -> &'static str {
        self.meta().2
    }

    fn accent(self) -> u32 {
        self.meta().3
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
                HandleDef::source(HandlePosition::Right).id("true"),
                HandleDef::source(HandlePosition::Bottom).id("false"),
            ],
            Self::Output => vec![HandleDef::target(HandlePosition::Left)],
        }
    }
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
    file_busy: bool,
    chooser: Option<insertion::Chooser>,
    recent: PaletteTemplate,
    preview: Option<drop::Plan>,
    show_style: bool,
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

    fn toggle_snap(&mut self, cx: &mut Context<Self>) {
        self.snap_to_grid = !self.snap_to_grid;
        let snap = self.snap_to_grid;
        if snap {
            self.helper_lines_enabled = false;
        }
        self.state.update(cx, |state, cx| {
            state.snap_to_grid = snap;
            state.snap_helper_lines = self.helper_lines_enabled;
            state.helper_lines = Default::default();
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
        let bytes = {
            let state = self.state.read(cx);
            Document::new(state.nodes.clone(), state.edges.clone(), state.viewport).encode()
        };
        match bytes {
            Ok(bytes) => self.save_file("pipeline.flow.json", bytes, cx),
            Err(error) => {
                self.toast_message = format!("Save failed: {error}").into();
                cx.notify();
            }
        }
    }

    fn save_file(&mut self, name: &'static str, bytes: Vec<u8>, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        self.file_busy = true;
        let picker = cx.prompt_for_new_path(Path::new("."), Some(name));
        cx.spawn(async move |this, cx| {
            let message = match picker.await {
                Ok(Ok(Some(path))) => {
                    cx.background_spawn(async move {
                        match document::write_file(&path, &bytes) {
                            Ok(()) => format!("Saved {}", path.display()),
                            Err(error) => format!("Save failed: {error}"),
                        }
                    })
                    .await
                }
                Ok(Ok(None)) => "Save cancelled".to_owned(),
                _ => "Could not open the save dialog".to_owned(),
            };
            _ = this.update(cx, |this, cx| {
                this.file_busy = false;
                this.toast_message = message.into();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn restore_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        self.file_busy = true;
        let picker = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open flow document".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    cx.background_spawn(async move {
                        let Some(path) = paths.first() else {
                            return Ok(None);
                        };
                        Document::read(path).map(Some)
                    })
                    .await
                }
                Ok(Ok(None)) => Ok(None),
                _ => Err("Could not open the file dialog".to_owned()),
            };
            _ = this.update(cx, |this, cx| {
                this.file_busy = false;
                match result {
                    Ok(Some(document)) => {
                        this.state.update(cx, |state, cx| {
                            state.push_document_undo();
                            state.clear_interactions();
                            state.set_nodes(document.nodes);
                            state.set_edges(document.edges);
                            state.set_viewport(document.viewport);
                            cx.notify();
                        });
                        this.toast_message = "Opened editable graph and viewport".into();
                    }
                    Ok(None) => this.toast_message = "Open cancelled".into(),
                    Err(error) => this.toast_message = format!("Open failed: {error}").into(),
                }
                cx.notify();
            });
        })
        .detach();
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
                .focusable()
                .tab_stop(true)
                .role(gpui_kit::Role::Button)
                .aria_label(tpl.title())
                .focus_visible(|s| s.border_color(tokens.fg))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(6.0))
                .bg(tokens.pane)
                .border_1()
                .border_color(tokens.line)
                .hover(|style| style.bg(tokens.button_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let point = drop::center(this.state.read(cx));
                    this.insert(tpl, point, drop::Target::Canvas, window, cx);
                }))
                .on_drag(tpl, |template, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| *template)
                })
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(4.0))
                                .h(px(26.0))
                                .rounded(px(2.0))
                                .bg(rgb(tpl.accent())),
                        )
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
                    .child("Click to add or drag onto a wire. Hold Option to place freely."),
            )
            .children(items)
            .child(
                div()
                    .text_xs()
                    .text_color(tokens.muted)
                    .child("N  Add node   ·   E  Extend node\nI  Insert on selected wire"),
            )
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let chooser = self.render_chooser(&tokens, window, cx);
        let preview = self.render_preview(window, cx);
        let mut keys = dashboard_key_context(cx.platform_info().os, Self::ID);
        if self.chooser.is_some() {
            keys.add(subspace_framework::dashboard::RAW_KEYS_CONTEXT);
        }
        h_flex()
            .capture_key_down(cx.listener(Self::key_down))
            .key_context(keys)
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(if self.show_style {
                crate::inspector::panel(&self.state, &tokens, cx, true)
            } else {
                self.render_palette(&tokens, cx)
            })
            .child(
                canvas_shell(
                    self.flow.clone(),
                    self.controls.clone(),
                    self.minimap.clone(),
                    None,
                    &tokens,
                )
                .id("builder-palette-drop")
                .relative()
                .on_drag_move(cx.listener(
                    |this, event: &gpui_kit::DragMoveEvent<PaletteTemplate>, window, cx| {
                        let tpl = *event.drag(cx);
                        this.preview =
                            this.pointer_target(window, cx).and_then(|(point, target)| {
                                if !matches!(target, drop::Target::Wire(_)) {
                                    return None;
                                }
                                drop::plan(
                                    this.state.read(cx),
                                    tpl,
                                    point,
                                    &target,
                                    this.next_id,
                                    true,
                                )
                            });
                        cx.notify();
                    },
                ))
                .on_drop(cx.listener(|this, template: &PaletteTemplate, window, cx| {
                    this.preview = None;
                    if let Some((point, target)) = this.pointer_target(window, cx) {
                        this.insert(*template, point, target, window, cx);
                    }
                }))
                .children(preview)
                .children(chooser),
            )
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
            flow_state.snap_helper_lines = true;
            flow_state.snap_grid = (20.0, 20.0);
            flow_state.proximity_connect_radius = Some(140.0);
            flow_state.easy_connect = true;
            flow_state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let pending = Rc::new(RefCell::new(None::<ConnectionDrop>));
        cx.observe(&state, {
            let pending = pending.clone();
            move |this, state, cx| {
                if let Some(drop) = pending.borrow_mut().take() {
                    this.open_chooser(drop.flow_position, drop::Target::Port(drop), cx);
                } else if !state.read(cx).interactive {
                    this.chooser = None;
                }
                cx.notify();
            }
        })
        .detach();
        let flow = cx.new(|cx| {
            register_accent_renderers(
                FlowGraph::new(state.clone(), cx)
                    .card_nodes()
                    .bg_pattern(BackgroundPattern::Cross),
                &[
                    ("trigger", ACCENT_AMBER, "TRIGGER", None),
                    ("transform", ACCENT_BLUE, "TRANSFORM", None),
                    ("condition", ACCENT_VIOLET, "TRUE →   FALSE ↓", None),
                    ("filter", ACCENT_CYAN, "FILTER", None),
                    ("output", ACCENT_EMERALD, "OUTPUT", None),
                ],
            )
            .default_renderer(|node, _w, cx| {
                render_accent_node(node, ACCENT_ROSE, "NODE", None, cx)
            })
            .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
            .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
            .on_connect_end_on_pane(move |drop, _| *pending.borrow_mut() = Some(drop.clone()))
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
            file_busy: false,
            chooser: None,
            recent: PaletteTemplate::Transform,
            preview: None,
            show_style: false,
            toast_message: "Drop a wire on blank canvas to choose a compatible node.".into(),
        }
    }

    fn render_toolbar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let compact = f32::from(window.viewport_size().width) < 980.;
        let state = self.state.read(cx);
        let (can_undo, can_redo) = (
            state.interactive && state.can_undo(),
            state.interactive && state.can_redo(),
        );
        let row_enabled = state.interactive
            && state.nodes_draggable
            && state
                .nodes
                .iter()
                .filter(|n| n.selected && n.draggable && !n.hidden && n.z_index >= 0)
                .nth(1)
                .is_some();

        let btn_dis = |id,
                       icon,
                       label,
                       tip,
                       disabled,
                       f: fn(&mut Self, &mut Context<Self>),
                       cx: &mut Context<Self>| {
            action::toolbar_button(id, icon, tip, (Intent::Neutral, false), cx)
                .label(label)
                .disabled(disabled)
                .on_click(cx.listener(move |this, _, _, cx| f(this, cx)))
        };

        Some(
            h_flex()
                .gap_1()
                .child(btn_dis(
                    "builder-undo",
                    IconName::RotateCcw,
                    "Undo",
                    "Undo last graph edit",
                    !can_undo,
                    |this, cx| {
                        if this.state.update(cx, |s, cx| {
                            cx.notify();
                            s.interactive && s.undo()
                        }) {
                            this.toast_message = "Undid last edit".into();
                        }
                        cx.notify();
                    },
                    cx,
                ))
                .child(btn_dis(
                    "builder-redo",
                    IconName::RotateCw,
                    "Redo",
                    "Redo last undone edit",
                    !can_redo,
                    |this, cx| {
                        if this.state.update(cx, |s, cx| {
                            cx.notify();
                            s.interactive && s.redo()
                        }) {
                            this.toast_message = "Restored last edit".into();
                        }
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "builder-style",
                    IconName::Palette,
                    "Style",
                    "Switch between the palette and selection styles",
                    self.show_style,
                    |this, cx| {
                        this.show_style = !this.show_style;
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "builder-snap",
                    IconName::LayoutGrid,
                    "Grid",
                    "Toggle 20px snap to grid",
                    self.snap_to_grid,
                    Self::toggle_snap,
                    cx,
                ))
                .child(tb(
                    "builder-guides",
                    IconName::Crosshair,
                    "Guides",
                    "Toggle smart alignment helper lines while dragging nodes",
                    self.helper_lines_enabled,
                    |this, cx| {
                        this.helper_lines_enabled = !this.helper_lines_enabled;
                        let enabled = this.helper_lines_enabled;
                        if enabled {
                            this.snap_to_grid = false;
                        }
                        this.state.update(cx, |s, cx| {
                            s.snap_helper_lines = enabled;
                            s.snap_to_grid = this.snap_to_grid;
                            s.helper_lines = Default::default();
                            cx.notify();
                        });
                        this.toast_message = if enabled {
                            "Smart alignment guides ON — drag any node to snap"
                        } else {
                            "Smart alignment guides OFF"
                        }
                        .into();
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "builder-proximity",
                    IconName::Link,
                    "Link",
                    "Auto-connect dragged nodes to their closest neighbor within 140px",
                    self.proximity_connect,
                    |this, cx| {
                        this.proximity_connect = !this.proximity_connect;
                        let enabled = this.proximity_connect;
                        this.state.update(cx, |s, cx| {
                            s.proximity_connect_radius = enabled.then_some(140.0);
                            if !enabled {
                                s.proximity_preview = None;
                            }
                            cx.notify();
                        });
                        this.toast_message = if enabled {
                            "Proximity auto-connect ON — drag any node near another to wire it"
                        } else {
                            "Proximity auto-connect OFF"
                        }
                        .into();
                        cx.notify();
                    },
                    cx,
                ))
                .child(btn_dis(
                    "builder-align-row",
                    IconName::Columns2,
                    "Row",
                    "Align and distribute two or more selected nodes",
                    !row_enabled,
                    |this, cx| {
                        let count = this.state.update(cx, |s, cx| {
                            let n = s.align_selected_row();
                            cx.notify();
                            n
                        });
                        this.toast_message = if count == 0 {
                            "Select two or more movable nodes that need alignment.".into()
                        } else {
                            format!("Moved {count} nodes into a row").into()
                        };
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "builder-fit-selection",
                    IconName::Maximize2,
                    if compact { "" } else { "Fit" },
                    "Zoom viewport to frame only the currently selected nodes",
                    false,
                    |this, cx| {
                        let fitted = this.state.update(cx, |s, cx| {
                            let (w, h) = s
                                .canvas_size()
                                .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
                            let ok = s.fit_selection_animated(80.0, w, h, 180);
                            if ok {
                                cx.notify();
                            }
                            ok
                        });
                        this.toast_message = if fitted {
                            "Framed selected node(s) in viewport"
                        } else {
                            "Select one or more nodes first to fit selection"
                        }
                        .into();
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "builder-save",
                    IconName::Save,
                    if compact { "" } else { "Save" },
                    "Save the complete editable graph and viewport to a file",
                    false,
                    Self::save_snapshot,
                    cx,
                ))
                .child(tb(
                    "builder-restore",
                    IconName::Undo2,
                    if compact { "" } else { "Open" },
                    "Open an editable flow document",
                    false,
                    Self::restore_snapshot,
                    cx,
                ))
                .child(tb(
                    "builder-export-svg",
                    IconName::Download,
                    "SVG",
                    "Export current graph as a standalone SVG file",
                    false,
                    |this, cx| {
                        let svg = this.state.read(cx).export_svg(true);
                        this.save_file("pipeline.svg", svg.into_bytes(), cx);
                    },
                    cx,
                ))
                .child(tb(
                    "builder-export-png",
                    IconName::Download,
                    "PNG",
                    "Export current graph as a standalone PNG image",
                    false,
                    |this, cx| {
                        let png = this.state.read(cx).export_png(true);
                        if png.is_empty() {
                            this.toast_message = "Could not render a PNG from this graph".into();
                            cx.notify();
                        } else {
                            this.save_file("pipeline.png", png, cx);
                        }
                    },
                    cx,
                ))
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
