use super::*;
use gpui_flow::{ConnectorRoute, DefaultsScope, ResolvedToolDefaults, ToolDefaults};
use gpui_kit::component::tooltip::Tooltip;
use subspace_framework::dashboard::Tokens;

pub(crate) fn browser_catalog() -> serde_json::Value {
    serde_json::json!({
        "shapeWidths": [
            { "label": "Thin", "value": 1 },
            { "label": "Med", "value": null },
            { "label": "Bold", "value": 3 }
        ],
        "pencilWidths": [
            { "label": "Fine", "value": 2 },
            { "label": "Med", "value": 3 },
            { "label": "Bold", "value": 5 }
        ],
        "routes": ["Straight", "Elbow", "Curve"],
        "alignActions": [
            { "id": "left", "label": "Left", "minNodes": 2 },
            { "id": "center-x", "label": "Center", "minNodes": 2 },
            { "id": "top", "label": "Top", "minNodes": 2 },
            { "id": "middle-y", "label": "Mid", "minNodes": 2 },
            { "id": "row", "label": "Row", "minNodes": 2 },
            { "id": "distribute-h", "label": "Dist H", "minNodes": 3 },
            { "id": "distribute-v", "label": "Dist V", "minNodes": 3 }
        ],
        "defaults": {
            "arrowRoute": "Straight",
            "arrowDashed": false,
            "arrowStartMarker": "None",
            "arrowEndMarker": "ArrowClosed",
            "lineRoute": "Straight",
            "lineDashed": false,
            "lineStartMarker": "None",
            "lineEndMarker": "None",
            "pencilWidth": null,
            "pencilRecognize": true,
            "pencilTaper": true,
            "pencilSmooth": true,
            "pencilGestures": false,
            "eraserWhole": false
        }
    })
}

pub(super) fn apply_to_shape(defaults: &ResolvedToolDefaults, kind: &str, node: &mut FlowNode) {
    let shape = defaults.shape(kind);
    if let Some(fill) = shape.fill {
        node.fill_color = Some(fill);
    }
    if let Some(stroke) = shape.stroke {
        node.stroke_color = Some(stroke);
    }
    if let Some(width) = shape.stroke_width {
        node.shape_style.stroke_width = Some(width);
    }
}

pub(super) fn apply_to_ink(defaults: &ResolvedToolDefaults, node: &mut FlowNode) {
    if let Some(color) = defaults.pencil.color {
        node.stroke_color = Some(color);
    }
    if let Some(width) = defaults.pencil.width {
        node.shape_style.stroke_width = Some(width);
    }
}

pub(super) fn apply_to_note(defaults: &ResolvedToolDefaults, node: &mut FlowNode) {
    node.text_style.font = defaults.note.font;
    node.text_style.size = defaults.note.size;
}

#[derive(Clone, Copy)]
pub(super) enum DrawingTask {
    Idle,
    Shape(&'static str),
    Connect(&'static str),
    Pencil,
    Eraser,
    Note,
    MultiSelect {
        count: usize,
        alignable: usize,
        can_group: bool,
        any_pinned: bool,
    },
}

fn marker_short_label(marker: gpui_flow::MarkerType) -> &'static str {
    match marker {
        gpui_flow::MarkerType::None => "None",
        gpui_flow::MarkerType::ArrowClosed => "Arrow",
        gpui_flow::MarkerType::ArrowOpen => "Open",
        gpui_flow::MarkerType::Diamond => "Diamond",
    }
}

fn tool_display_name(tool: &'static str) -> &'static str {
    match tool {
        "rectangle" => "Rectangle",
        "diamond" => "Diamond",
        "ellipse" => "Ellipse",
        "triangle" => "Triangle",
        "arrow" => "Arrow",
        "line" => "Line",
        "pencil" => "Pencil",
        "eraser" => "Eraser",
        "text" | "note" => "Note",
        other => other,
    }
}

fn tray_badge(label: impl Into<SharedString>, t: &Tokens) -> AnyElement {
    div()
        .flex_shrink_0()
        .px_1()
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.muted)
        .child(label.into())
        .into_any_element()
}

fn tray_separator(t: &Tokens) -> AnyElement {
    div()
        .w(px(1.))
        .h(px(16.))
        .flex_shrink_0()
        .bg(t.line)
        .into_any_element()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrayTone {
    Normal,
    Active,
    Workspace,
    Muted,
    Danger,
}

struct PillOptions {
    tone: TrayTone,
    enabled: bool,
    tip: Option<SharedString>,
}

fn tray_pill_inner(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    options: PillOptions,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) -> bool + 'static,
) -> AnyElement {
    let PillOptions { tone, enabled, tip } = options;
    let label: SharedString = label.into();
    let t = flow_tokens(cx);
    let ink = super::tools::active_ink(&t);
    let emphasized = active || tone == TrayTone::Active;
    let text_color = if emphasized {
        ink
    } else {
        match tone {
            TrayTone::Danger => t.red,
            TrayTone::Muted => t.muted,
            TrayTone::Workspace => t.fg_strong,
            TrayTone::Normal | TrayTone::Active => t.fg,
        }
    };
    let border_color = if emphasized {
        t.accent
    } else if tone == TrayTone::Workspace {
        t.accent.opacity(0.45)
    } else {
        t.line
    };
    let pill = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(8.))
        .rounded_md()
        .border_1()
        .border_color(border_color)
        .bg(if emphasized { t.button_on } else { t.pane })
        .text_size(px(10.))
        .text_color(text_color)
        .when(!enabled, |el| el.opacity(0.4))
        .hover(move |el| {
            if !enabled {
                el
            } else if emphasized {
                el.bg(t.button_on)
            } else {
                el.bg(t.button_hover)
            }
        })
        .focus_visible(move |el| el.border_color(t.fg_strong))
        .on_click(cx.listener(move |s, _, w, cx| {
            if !enabled {
                return;
            }
            if on_click(s, w, cx) {
                w.focus(&s.core.flow.focus_handle(cx), cx);
            }
            cx.notify();
        }))
        .child(label);
    if let Some(tip) = tip {
        pill.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            .into_any_element()
    } else {
        pill.into_any_element()
    }
}

fn tray_pill(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    tone: TrayTone,
    enabled: bool,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) -> bool + 'static,
) -> AnyElement {
    tray_pill_inner(
        id,
        label,
        active,
        PillOptions {
            tone,
            enabled,
            tip: None,
        },
        cx,
        on_click,
    )
}

fn tray_pill_tooltip(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    tone: TrayTone,
    tooltip: impl Into<SharedString>,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) -> bool + 'static,
) -> AnyElement {
    tray_pill_inner(
        id,
        label,
        active,
        PillOptions {
            tone,
            enabled: true,
            tip: Some(tooltip.into()),
        },
        cx,
        on_click,
    )
}

fn tray_color_swatch(
    id: impl Into<gpui_kit::ElementId>,
    aria_label: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    color: Option<u32>,
    active: bool,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let aria_label: SharedString = aria_label.into();
    let tooltip: SharedString = tooltip.into();
    let t = flow_tokens(cx);
    let mut swatch = div()
        .id(id)
        .role(Role::Button)
        .aria_label(aria_label)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(20.))
        .rounded_full()
        .border_1()
        .border_color(if active { t.accent } else { t.line })
        .text_size(px(10.));
    swatch = match color {
        Some(color) => swatch
            .rounded_full()
            .bg(rgb(color))
            .text_color(rgb(gpui_flow::readable_ink(color)))
            .when(active, |el| el.child("✓")),
        None => swatch
            .rounded_md()
            .bg(t.pane)
            .text_color(if active {
                super::tools::active_ink(&t)
            } else {
                t.fg
            })
            .child(if active { "✓" } else { "A" }),
    };
    let hover = t.fg_strong;
    let accent = t.accent;
    swatch
        .hover(move |el| el.border_color(hover))
        .focus_visible(move |el| el.border_color(accent))
        .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx))
        .on_click(cx.listener(move |s, _, w, cx| {
            on_click(s, w, cx);
            w.focus(&s.core.flow.focus_handle(cx), cx);
            cx.notify();
        }))
        .into_any_element()
}

fn tray_menu_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let t = flow_tokens(cx);
    let hover = t.button_hover;
    let focus = t.fg_strong;
    let mut button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.))
        .w_full()
        .px(px(8.))
        .rounded_md()
        .text_size(px(11.))
        .text_color(if enabled { t.fg } else { t.muted.opacity(0.55) });
    if enabled {
        button = button
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .hover(move |el| el.bg(hover))
            .focus_visible(move |el| el.border_color(focus))
            .on_click(cx.listener(move |s, _, w, cx| on_click(s, w, cx)));
    }
    button.child(label).into_any_element()
}

impl Architecture {
    pub(super) fn effective_tool_defaults(&self, cx: &App) -> ResolvedToolDefaults {
        ToolDefaults::resolve(
            &self.workspace_defaults,
            &self.core.state.read(cx).tool_defaults,
        )
    }

    pub(super) fn tool_defaults_scope(&self, tool: &str, cx: &App) -> DefaultsScope {
        ToolDefaults::tool_source(
            tool,
            &self.workspace_defaults,
            &self.core.state.read(cx).tool_defaults,
        )
    }

    pub(super) fn update_doc_tool_defaults(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut ToolDefaults),
    ) {
        let mut next = self.core.state.read(cx).tool_defaults.clone();
        f(&mut next);
        self.edit(cx, |st| {
            st.set_tool_defaults(next);
        });
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
    }

    pub(super) fn set_sticky_default(&mut self, sticky: bool, cx: &mut Context<Self>) {
        self.keep_tool = sticky;
        self.update_doc_tool_defaults(cx, |defaults| {
            defaults.sticky = Some(sticky);
        });
    }

    fn persist_workspace_defaults(&self) -> Result<(), String> {
        let Some(path) = defaults_store::default_path() else {
            return Ok(());
        };
        defaults_store::save(&path, &self.workspace_defaults)
    }

    pub(super) fn save_tool_to_workspace(&mut self, tool: &str, cx: &mut Context<Self>) {
        let resolved = self.effective_tool_defaults(cx);
        let previous = self.workspace_defaults.clone();
        self.workspace_defaults.copy_tool_from(tool, &resolved);
        if let Err(error) = self.persist_workspace_defaults() {
            self.workspace_defaults = previous;
            self.toast = format!("Couldn’t save workspace defaults. {error}").into();
            cx.notify();
            return;
        }
        let copies_sticky = matches!(
            tool,
            "rectangle" | "diamond" | "ellipse" | "triangle" | "arrow" | "line"
        );
        let (clear_tool, clear_sticky) = {
            let doc = &self.core.state.read(cx).tool_defaults;
            (
                doc.has_tool(tool),
                copies_sticky && doc.sticky == Some(resolved.sticky),
            )
        };
        if clear_tool || clear_sticky {
            self.edit(cx, |st| {
                let mut next = st.tool_defaults.clone();
                let mut changed = false;
                if clear_tool && next.clear_tool(tool) {
                    changed = true;
                }
                if clear_sticky && next.sticky == Some(resolved.sticky) {
                    changed |= next.clear_tool("sticky");
                }
                if changed {
                    st.set_tool_defaults(next);
                }
            });
        }
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
        self.defaults_menu_open = false;
        cx.notify();
    }

    pub(super) fn reset_tool_doc_defaults(&mut self, tool: &str, cx: &mut Context<Self>) {
        if self.core.state.read(cx).tool_defaults.has_tool(tool) {
            self.edit(cx, |st| {
                st.clear_tool_defaults_for(tool);
            });
        }
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
        self.defaults_menu_open = false;
        cx.notify();
    }

    pub(super) fn reset_tool_workspace_defaults(&mut self, tool: &str, cx: &mut Context<Self>) {
        if self.workspace_defaults.clear_tool(tool)
            && let Err(error) = self.persist_workspace_defaults()
        {
            self.toast = format!("Couldn’t save workspace defaults. {error}").into();
        }
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
        self.defaults_menu_open = false;
        cx.notify();
    }

    pub(super) fn resolve_task(&self, cx: &Context<Self>) -> DrawingTask {
        if self.editing.is_some()
            || self.space_pan
            || self.presenting
            || self.design_system_open
            || self.history_open
            || self.radial.is_some()
        {
            return DrawingTask::Idle;
        }
        match self.tool {
            "rectangle" | "diamond" | "ellipse" | "triangle" => DrawingTask::Shape(self.tool),
            "arrow" | "line" => DrawingTask::Connect(self.tool),
            "pencil" => DrawingTask::Pencil,
            "eraser" => DrawingTask::Eraser,
            "text" => DrawingTask::Note,
            "select" => {
                let state = self.core.state.read(cx);
                let mut count = 0usize;
                let mut alignable = 0usize;
                let mut any_pinned = false;
                let mut parents: HashMap<Option<SharedString>, usize> = HashMap::new();
                for n in state
                    .nodes
                    .iter()
                    .filter(|n| n.selected && !n.hidden && !n.user_hidden)
                {
                    count += 1;
                    if !n.locked && n.draggable && n.z_index >= 0 {
                        alignable += 1;
                    }
                    if !n.locked && n.stroke_points.is_empty() && n.pinned {
                        any_pinned = true;
                    }
                    if !n.locked {
                        *parents.entry(n.parent_id.clone()).or_default() += 1;
                    }
                }
                let can_group = parents.values().any(|&count| count >= 2);
                if count >= 2 && alignable >= 2 {
                    DrawingTask::MultiSelect {
                        count,
                        alignable,
                        can_group,
                        any_pinned,
                    }
                } else {
                    DrawingTask::Idle
                }
            }
            _ => DrawingTask::Idle,
        }
    }

    pub(super) fn has_task_tray(&self, cx: &Context<Self>) -> bool {
        !matches!(self.resolve_task(cx), DrawingTask::Idle)
    }

    pub(super) fn task_tray(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let task = self.resolve_task(cx);
        if matches!(task, DrawingTask::Idle) {
            return None;
        }
        let t = flow_tokens(cx);
        let mut row = h_flex()
            .id("task-tray")
            .occlude()
            .items_center()
            .gap(px(5.))
            .bg(t.surface)
            .rounded_xl()
            .border_1()
            .border_color(t.line)
            .shadow_sm()
            .px(px(8.))
            .py(px(4.));
        let active_tool = match task {
            DrawingTask::Shape(kind) | DrawingTask::Connect(kind) => Some(kind),
            DrawingTask::Pencil => Some("pencil"),
            DrawingTask::Eraser => Some("eraser"),
            DrawingTask::Note => Some("text"),
            DrawingTask::Idle | DrawingTask::MultiSelect { .. } => None,
        };
        match task {
            DrawingTask::Idle => return None,
            DrawingTask::Shape(kind) => {
                let label = tool_display_name(kind);
                row = row.child(tray_badge(label, &t)).child(tray_separator(&t));
                let resolved = self.effective_tool_defaults(cx);
                let shape = resolved.shape(kind);
                let auto_active = shape.fill.is_none();
                let fill_tip = if self
                    .workspace_defaults
                    .shape(kind)
                    .is_some_and(|shape| shape.fill.is_some())
                {
                    "Inherit workspace"
                } else {
                    "Auto"
                };
                row = row.child(tray_color_swatch(
                    "tray-shape-fill-auto",
                    "Auto fill",
                    fill_tip,
                    None,
                    auto_active,
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            if let Some(shape) = defaults.shape_mut(kind) {
                                shape.fill = None;
                            }
                        });
                    },
                ));
                for (name, color) in super::palette::FILLS {
                    let active = shape.fill == Some(color);
                    row = row.child(tray_color_swatch(
                        format!("tray-shape-fill-{name}"),
                        format!("Fill: {name}"),
                        format!("Fill: {name}"),
                        Some(color),
                        active,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                if let Some(shape) = defaults.shape_mut(kind) {
                                    shape.fill = Some(color);
                                }
                            });
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                for (id, label, value) in [
                    ("tray-shape-w-1", "Thin", Some(1u8)),
                    ("tray-shape-w-auto", "Med", None),
                    ("tray-shape-w-3", "Bold", Some(3)),
                ] {
                    let active = shape.stroke_width == value;
                    row = row.child(tray_pill(
                        id,
                        label,
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                if let Some(shape) = defaults.shape_mut(kind) {
                                    shape.stroke_width = value;
                                }
                            });
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                row = row.child(tray_pill(
                    "tray-shape-keep",
                    "Keep",
                    self.keep_tool,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, cx| {
                        let next = !s.keep_tool;
                        s.set_sticky_default(next, cx);
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-shape-slash",
                    "/ Insert",
                    false,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, w, cx| {
                        s.open_slash(w, cx);
                        false
                    },
                ));
            }
            DrawingTask::Connect(kind) => {
                let arrow = kind == "arrow";
                row = row
                    .child(tray_badge(if arrow { "Arrow" } else { "Line" }, &t))
                    .child(tray_separator(&t));
                let resolved = self.effective_tool_defaults(cx);
                let connector = resolved.connector(kind);
                for route in ConnectorRoute::ALL {
                    let active = connector.route == route;
                    row = row.child(tray_pill(
                        format!("tray-route-{}", route.label()),
                        route.label(),
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                if let Some(connector) = defaults.connector_mut(kind) {
                                    connector.route = Some(route);
                                }
                            });
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                let next_dashed = !connector.dashed;
                row = row.child(tray_pill(
                    "tray-conn-dashed",
                    "Dashed",
                    connector.dashed,
                    TrayTone::Normal,
                    true,
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            if let Some(connector) = defaults.connector_mut(kind) {
                                connector.dashed = Some(next_dashed);
                            }
                        });
                        true
                    },
                ));
                let (start, end) = (connector.start_marker, connector.end_marker);
                let next_start = crate::flow_space::next_marker(start);
                row = row.child(tray_pill(
                    "tray-conn-start",
                    format!("Start: {}", marker_short_label(start)),
                    start != gpui_flow::MarkerType::None,
                    TrayTone::Normal,
                    true,
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            if let Some(connector) = defaults.connector_mut(kind) {
                                connector.start_marker = Some(next_start);
                            }
                        });
                        true
                    },
                ));
                let next_end = crate::flow_space::next_marker(end);
                row = row.child(tray_pill(
                    "tray-conn-end",
                    format!("End: {}", marker_short_label(end)),
                    end != gpui_flow::MarkerType::None,
                    TrayTone::Normal,
                    true,
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            if let Some(connector) = defaults.connector_mut(kind) {
                                connector.end_marker = Some(next_end);
                            }
                        });
                        true
                    },
                ));
                row = row.child(tray_separator(&t));
                row = row.child(tray_pill(
                    "tray-conn-keep",
                    "Keep",
                    self.keep_tool,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, cx| {
                        let next = !s.keep_tool;
                        s.set_sticky_default(next, cx);
                        true
                    },
                ));
            }
            DrawingTask::Pencil => {
                row = row
                    .child(tray_badge("Pencil", &t))
                    .child(tray_separator(&t));
                let resolved = self.effective_tool_defaults(cx);
                let pencil = resolved.pencil;
                let auto_active = pencil.color.is_none();
                let ink_tip = if self.workspace_defaults.pencil.color.is_some() {
                    "Inherit workspace"
                } else {
                    "Auto"
                };
                row = row.child(tray_color_swatch(
                    "tray-pen-color-auto",
                    "Auto ink",
                    ink_tip,
                    None,
                    auto_active,
                    cx,
                    |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.pencil.color = None;
                        });
                    },
                ));
                for (name, color) in super::palette::STROKES {
                    let active = pencil.color == Some(color);
                    row = row.child(tray_color_swatch(
                        format!("tray-pen-color-{name}"),
                        format!("Ink: {name}"),
                        format!("Ink: {name}"),
                        Some(color),
                        active,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                defaults.pencil.color = Some(color);
                            });
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                for (id, label, value) in [
                    ("tray-pen-w-2", "Fine", Some(2u8)),
                    ("tray-pen-w-3", "Med", Some(3u8)),
                    ("tray-pen-w-5", "Bold", Some(5u8)),
                ] {
                    let active = pencil.width == value;
                    row = row.child(tray_pill(
                        id,
                        label,
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                defaults.pencil.width = value;
                            });
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                let next_recognize = !pencil.recognize;
                row = row.child(tray_pill(
                    "tray-pen-recognize",
                    "Hold to shape",
                    pencil.recognize,
                    TrayTone::Normal,
                    true,
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.pencil.recognize = Some(next_recognize);
                        });
                        true
                    },
                ));
                let next_taper = !pencil.taper;
                row = row.child(tray_pill_tooltip(
                    "tray-pen-taper",
                    "Taper",
                    pencil.taper,
                    TrayTone::Normal,
                    "Taper stroke ends with velocity and pressure",
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.pencil.taper = Some(next_taper);
                        });
                        true
                    },
                ));
                let next_smooth = !pencil.smoothing;
                row = row.child(tray_pill_tooltip(
                    "tray-pen-smooth",
                    "Smooth",
                    pencil.smoothing,
                    TrayTone::Normal,
                    "Smooth hand tremor along pencil strokes",
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.pencil.smoothing = Some(next_smooth);
                        });
                        true
                    },
                ));
                let next_gestures = !pencil.gestures;
                row = row.child(tray_pill_tooltip(
                    "tray-pen-gestures",
                    "Gestures",
                    pencil.gestures,
                    TrayTone::Normal,
                    "Enable optional lasso, scratch-delete, and alignment gestures",
                    cx,
                    move |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.pencil.gestures = Some(next_gestures);
                        });
                        true
                    },
                ));
            }
            DrawingTask::Eraser => {
                row = row
                    .child(tray_badge("Eraser", &t))
                    .child(tray_separator(&t));
                let resolved = self.effective_tool_defaults(cx);
                let whole = resolved.eraser.whole;
                row = row.child(tray_pill(
                    "tray-erase-partial",
                    "Partial",
                    !whole,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.eraser.whole = Some(false);
                        });
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-erase-whole",
                    "Whole",
                    whole,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, cx| {
                        s.update_doc_tool_defaults(cx, |defaults| {
                            defaults.eraser.whole = Some(true);
                        });
                        true
                    },
                ));
                row = row.child(tray_separator(&t)).child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(10.))
                        .text_color(t.muted)
                        .child("Drag across ink or links"),
                );
            }
            DrawingTask::Note => {
                row = row.child(tray_badge("Note", &t)).child(tray_separator(&t));
                let resolved = self.effective_tool_defaults(cx);
                let note = resolved.note;
                for font in [
                    gpui_flow::TextFont::Auto,
                    gpui_flow::TextFont::Sans,
                    gpui_flow::TextFont::Hand,
                    gpui_flow::TextFont::Mono,
                ] {
                    let active = note.font == font;
                    row = row.child(tray_pill(
                        format!("tray-note-font-{}", font.label()),
                        font.label(),
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                defaults.note.font = Some(font);
                            });
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                for (size, variant) in [
                    (gpui_flow::TextSize::Small, "Small"),
                    (gpui_flow::TextSize::Medium, "Medium"),
                    (gpui_flow::TextSize::Large, "Large"),
                    (gpui_flow::TextSize::XLarge, "XLarge"),
                ] {
                    let active = note.size == size;
                    row = row.child(tray_pill(
                        format!("tray-note-size-{variant}"),
                        size.short_label(),
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, cx| {
                            s.update_doc_tool_defaults(cx, |defaults| {
                                defaults.note.size = Some(size);
                            });
                            true
                        },
                    ));
                }
            }
            DrawingTask::MultiSelect {
                count,
                alignable,
                can_group,
                any_pinned,
            } => {
                row = row
                    .child(tray_badge(format!("{count} selected"), &t))
                    .child(tray_separator(&t));
                for (id, label, action) in [
                    ("tray-align-left", "Left", gpui_flow::AlignAction::Left),
                    (
                        "tray-align-center-x",
                        "Center",
                        gpui_flow::AlignAction::CenterX,
                    ),
                    ("tray-align-top", "Top", gpui_flow::AlignAction::Top),
                    (
                        "tray-align-middle-y",
                        "Mid",
                        gpui_flow::AlignAction::MiddleY,
                    ),
                    ("tray-align-row", "Row", gpui_flow::AlignAction::Row),
                ] {
                    row = row.child(tray_pill(
                        id,
                        label,
                        false,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, cx| {
                            s.edit(cx, |st| {
                                st.apply_alignment(action);
                            });
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                let distribute = alignable >= 3;
                for (id, label, action) in [
                    (
                        "tray-align-distribute-h",
                        "Dist H",
                        gpui_flow::AlignAction::DistributeH,
                    ),
                    (
                        "tray-align-distribute-v",
                        "Dist V",
                        gpui_flow::AlignAction::DistributeV,
                    ),
                ] {
                    row = row.child(tray_pill(
                        id,
                        label,
                        false,
                        TrayTone::Normal,
                        distribute,
                        cx,
                        move |s, _, cx| {
                            s.edit(cx, |st| {
                                st.apply_alignment(action);
                            });
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                row = row.child(tray_pill(
                    "tray-multi-group",
                    "Frame",
                    false,
                    TrayTone::Normal,
                    can_group,
                    cx,
                    |s, _, cx| {
                        s.group(cx);
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-multi-pin",
                    if any_pinned { "Unpin" } else { "Pin" },
                    any_pinned,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, cx| {
                        s.edit(cx, |st| {
                            st.toggle_selected_pinned();
                        });
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-multi-dup",
                    "Dup",
                    false,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, cx| {
                        s.edit(cx, |st| {
                            st.duplicate_selected();
                        });
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-multi-del",
                    "Del",
                    false,
                    TrayTone::Danger,
                    true,
                    cx,
                    |s, _, cx| {
                        s.edit(cx, |st| {
                            st.delete_selected();
                        });
                        true
                    },
                ));
            }
        }
        if let Some(tool) = active_tool {
            let scope = self.tool_defaults_scope(tool, cx);
            let highlighted = scope == DefaultsScope::Document || self.defaults_menu_open;
            let tone = if highlighted {
                TrayTone::Active
            } else if scope == DefaultsScope::Workspace {
                TrayTone::Workspace
            } else {
                TrayTone::Muted
            };
            row = row.child(tray_separator(&t)).child(tray_pill(
                "tray-defaults-scope",
                scope.label(),
                highlighted,
                tone,
                true,
                cx,
                |s, _, cx| {
                    s.defaults_menu_open = !s.defaults_menu_open;
                    cx.notify();
                    true
                },
            ));
        }
        Some(
            h_flex()
                .absolute()
                .top(px(68.))
                .left_0()
                .w_full()
                .justify_center()
                .child(row)
                .into_any_element(),
        )
    }

    pub(super) fn defaults_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.defaults_menu_open {
            return None;
        }
        let task = self.resolve_task(cx);
        let tool = match task {
            DrawingTask::Shape(kind) | DrawingTask::Connect(kind) => kind,
            DrawingTask::Pencil => "pencil",
            DrawingTask::Eraser => "eraser",
            DrawingTask::Note => "text",
            DrawingTask::Idle | DrawingTask::MultiSelect { .. } => return None,
        };
        let t = flow_tokens(cx);
        let (scope, doc_has, ws_has) = {
            let state = self.core.state.read(cx);
            (
                ToolDefaults::tool_source(tool, &self.workspace_defaults, &state.tool_defaults),
                state.tool_defaults.has_tool(tool),
                self.workspace_defaults.has_tool(tool),
            )
        };
        let scope_tag = match scope {
            DefaultsScope::Baseline => "Built-in",
            DefaultsScope::Workspace => "Workspace",
            DefaultsScope::Document => "Document",
        };
        let display = tool_display_name(tool);
        let card = v_flex()
            .id("tray-defaults-popover")
            .occlude()
            .w(px(236.))
            .gap(px(4.))
            .p(px(10.))
            .rounded_xl()
            .border_1()
            .border_color(t.line)
            .bg(t.surface)
            .shadow_md()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px(px(4.))
                    .pb(px(4.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.fg_strong)
                            .child(format!("{display} defaults")),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .rounded_md()
                            .border_1()
                            .border_color(t.line)
                            .px(px(5.))
                            .py(px(1.))
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child(scope_tag),
                    ),
            )
            .child(tray_menu_button(
                "tray-save-workspace",
                "Save as workspace default",
                true,
                cx,
                move |s, _, cx| s.save_tool_to_workspace(tool, cx),
            ))
            .child(tray_menu_button(
                "tray-reset-doc",
                "Reset to workspace",
                doc_has,
                cx,
                move |s, _, cx| s.reset_tool_doc_defaults(tool, cx),
            ))
            .child(tray_menu_button(
                "tray-reset-workspace",
                "Reset workspace default",
                ws_has,
                cx,
                move |s, _, cx| s.reset_tool_workspace_defaults(tool, cx),
            ));
        Some(
            h_flex()
                .absolute()
                .top(px(108.))
                .left_0()
                .w_full()
                .justify_center()
                .child(card)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ToolDefaults, apply_to_ink, apply_to_note, apply_to_shape, browser_catalog};
    use crate::spaces::architecture::{formats::card, ink, stencils::Library};
    use gpui_flow::{
        AlignAction, ConnectorRoute, DefaultsScope, EdgeType, FlowPoint, FlowState, MarkerType,
        ShapeToolDefaults, TextFont, TextSize,
    };
    use serde_json::{Value, json};

    #[test]
    fn connector_route_maps_to_edge_types() {
        assert_eq!(ConnectorRoute::default(), ConnectorRoute::Straight);
        assert_eq!(ConnectorRoute::Straight.to_edge_type(), EdgeType::Straight);
        assert_eq!(
            ConnectorRoute::Elbow.to_edge_type(),
            crate::flow_space::ELBOW
        );
        assert_eq!(ConnectorRoute::Curve.to_edge_type(), EdgeType::SimpleBezier);
        assert_eq!(ConnectorRoute::Straight.id(), "straight");
        assert_eq!(ConnectorRoute::Elbow.label(), "Elbow");
        assert_eq!(ConnectorRoute::Curve.id(), "curve");
    }

    #[test]
    fn tool_defaults_resolve_independently_per_tool_and_report_scope() {
        let mut workspace = ToolDefaults::default();
        workspace.rectangle.fill = Some(0xdceaff);
        workspace.diamond.fill = Some(0xffefbb);
        workspace.arrow.route = Some(ConnectorRoute::Elbow);
        workspace.pencil.recognize = Some(false);
        workspace.sticky = Some(true);

        let mut document = ToolDefaults::default();
        document.rectangle.stroke_width = Some(3);
        document.pencil.color = Some(0x147565);

        let resolved = ToolDefaults::resolve(&workspace, &document);
        assert_eq!(resolved.shape("rectangle").fill, Some(0xdceaff));
        assert_eq!(resolved.shape("rectangle").stroke_width, Some(3));
        assert_eq!(resolved.shape("diamond").fill, Some(0xffefbb));
        assert_eq!(resolved.shape("diamond").stroke_width, None);
        assert_eq!(resolved.shape("ellipse").fill, None);
        assert_eq!(resolved.connector("arrow").route, ConnectorRoute::Elbow);
        assert_eq!(resolved.connector("line").route, ConnectorRoute::Straight);
        assert_eq!(
            resolved.connector("arrow").end_marker,
            MarkerType::ArrowClosed
        );
        assert_eq!(resolved.connector("line").end_marker, MarkerType::None);
        assert_eq!(resolved.pencil.color, Some(0x147565));
        assert!(!resolved.pencil.recognize);
        assert!(resolved.sticky);

        assert_eq!(
            ToolDefaults::tool_source("rectangle", &workspace, &document),
            DefaultsScope::Document
        );
        assert_eq!(
            ToolDefaults::tool_source("diamond", &workspace, &document),
            DefaultsScope::Workspace
        );
        assert_eq!(
            ToolDefaults::tool_source("line", &workspace, &document),
            DefaultsScope::Baseline
        );
        assert_eq!(
            ToolDefaults::tool_source("pencil", &workspace, &document),
            DefaultsScope::Document
        );
    }

    #[test]
    fn tool_defaults_apply_to_shapes_ink_and_notes() {
        let workspace = ToolDefaults {
            rectangle: ShapeToolDefaults {
                fill: Some(0xdceaff),
                stroke: Some(0x147565),
                stroke_width: Some(3),
            },
            diamond: ShapeToolDefaults {
                fill: Some(0xffefbb),
                stroke: None,
                stroke_width: Some(1),
            },
            pencil: gpui_flow::PencilToolDefaults {
                color: Some(0x147565),
                width: Some(5),
                recognize: None,
                taper: Some(true),
                smoothing: Some(false),
                gestures: None,
            },
            note: gpui_flow::NoteToolDefaults {
                font: Some(TextFont::Hand),
                size: Some(TextSize::Large),
            },
            ..Default::default()
        };
        let defaults = ToolDefaults::resolve(&workspace, &ToolDefaults::default());

        let mut rectangle = card("shape", "", "rectangle");
        apply_to_shape(&defaults, "rectangle", &mut rectangle);
        assert_eq!(rectangle.fill_color, Some(0xdceaff));
        assert_eq!(rectangle.stroke_color, Some(0x147565));
        assert_eq!(rectangle.shape_style.stroke_width, Some(3));

        let mut diamond = card("diamond", "", "diamond");
        apply_to_shape(&defaults, "diamond", &mut diamond);
        assert_eq!(diamond.fill_color, Some(0xffefbb));
        assert_eq!(diamond.stroke_color, None);
        assert_eq!(diamond.shape_style.stroke_width, Some(1));

        let mut plain = card("ellipse", "", "ellipse");
        apply_to_shape(&defaults, "ellipse", &mut plain);
        assert_eq!(plain.fill_color, None);
        assert_eq!(plain.stroke_color, None);
        assert_eq!(plain.shape_style.stroke_width, None);

        let mut ink = ink::stroke(
            "ink",
            "pencil",
            &[FlowPoint::new(0., 0.), FlowPoint::new(20., 10.)],
        );
        apply_to_ink(&defaults, &mut ink);
        assert_eq!(ink.stroke_color, Some(0x147565));
        assert_eq!(ink.shape_style.stroke_width, Some(5));
        let state = FlowState::new(vec![ink], vec![]);
        let bytes =
            crate::spaces::architecture::formats::Drawing::snapshot(&state, &Library::new())
                .encode()
                .unwrap();
        let (doc, _) =
            crate::spaces::architecture::formats::Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(doc.nodes[0].stroke_color, Some(0x147565));
        assert_eq!(doc.nodes[0].shape_style.stroke_width, Some(5));

        let mut note = card("note", "", "text");
        apply_to_note(&defaults, &mut note);
        assert_eq!(note.text_style.font, TextFont::Hand);
        assert_eq!(note.text_style.size, TextSize::Large);
    }

    #[test]
    fn browser_catalog_exposes_tray_options_and_defaults() {
        let catalog = browser_catalog();
        assert_eq!(
            catalog["shapeWidths"],
            json!([
                {"label": "Thin", "value": 1},
                {"label": "Med", "value": null},
                {"label": "Bold", "value": 3}
            ])
        );
        assert_eq!(
            catalog["pencilWidths"],
            json!([
                {"label": "Fine", "value": 2},
                {"label": "Med", "value": 3},
                {"label": "Bold", "value": 5}
            ])
        );
        assert_eq!(catalog["routes"], json!(["Straight", "Elbow", "Curve"]));
        let actions = catalog["alignActions"].as_array().unwrap();
        assert_eq!(actions.len(), 7);
        assert_eq!(actions[0]["id"], json!("left"));
        assert_eq!(actions[0]["label"], json!("Left"));
        assert_eq!(actions[0]["minNodes"], json!(2));
        assert_eq!(actions[0]["minNodes"], json!(AlignAction::Left.min_nodes()));
        assert_eq!(
            actions[5],
            json!({"id": "distribute-h", "label": "Dist H", "minNodes": 3})
        );
        assert_eq!(
            actions[6],
            json!({"id": "distribute-v", "label": "Dist V", "minNodes": 3})
        );
        assert_eq!(catalog["defaults"]["arrowRoute"], json!("Straight"));
        assert_eq!(catalog["defaults"]["arrowDashed"], json!(false));
        assert_eq!(catalog["defaults"]["arrowStartMarker"], json!("None"));
        assert_eq!(catalog["defaults"]["arrowEndMarker"], json!("ArrowClosed"));
        assert_eq!(catalog["defaults"]["lineRoute"], json!("Straight"));
        assert_eq!(catalog["defaults"]["lineDashed"], json!(false));
        assert_eq!(catalog["defaults"]["lineStartMarker"], json!("None"));
        assert_eq!(catalog["defaults"]["lineEndMarker"], json!("None"));
        assert_eq!(catalog["defaults"]["pencilWidth"], Value::Null);
        assert_eq!(catalog["defaults"]["pencilRecognize"], json!(true));
        assert_eq!(catalog["defaults"]["pencilTaper"], json!(true));
        assert_eq!(catalog["defaults"]["pencilSmooth"], json!(true));
        assert_eq!(catalog["defaults"]["pencilGestures"], json!(false));
        assert_eq!(catalog["defaults"]["eraserWhole"], json!(false));
    }
}
