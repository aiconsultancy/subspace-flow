use super::*;
use subspace_framework::dashboard::Tokens;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ConnectorRoute {
    #[default]
    Straight,
    Elbow,
    Curve,
}

impl ConnectorRoute {
    pub(super) const ALL: [Self; 3] = [Self::Straight, Self::Elbow, Self::Curve];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Elbow => "Elbow",
            Self::Curve => "Curve",
        }
    }

    pub(super) fn label(self) -> &'static str {
        self.id()
    }

    pub(super) fn to_edge_type(self) -> gpui_flow::EdgeType {
        match self {
            Self::Straight => gpui_flow::EdgeType::Straight,
            Self::Elbow => crate::flow_space::ELBOW,
            Self::Curve => gpui_flow::EdgeType::SimpleBezier,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ToolDefaults {
    pub shape_fill: Option<u32>,
    pub shape_stroke_width: Option<u8>,
    pub connector_route: ConnectorRoute,
    pub connector_dashed: bool,
    pub arrow_start_marker: gpui_flow::MarkerType,
    pub arrow_end_marker: gpui_flow::MarkerType,
    pub line_start_marker: gpui_flow::MarkerType,
    pub line_end_marker: gpui_flow::MarkerType,
    pub pencil_color: Option<u32>,
    pub pencil_width: Option<u8>,
    pub pencil_recognize: bool,
    pub eraser_whole: bool,
    pub note_font: gpui_flow::TextFont,
    pub note_size: gpui_flow::TextSize,
}

impl Default for ToolDefaults {
    fn default() -> Self {
        Self {
            shape_fill: None,
            shape_stroke_width: None,
            connector_route: ConnectorRoute::Straight,
            connector_dashed: false,
            arrow_start_marker: gpui_flow::MarkerType::None,
            arrow_end_marker: crate::flow_space::ARROW_HEAD,
            line_start_marker: gpui_flow::MarkerType::None,
            line_end_marker: gpui_flow::MarkerType::None,
            pencil_color: None,
            pencil_width: None,
            pencil_recognize: true,
            eraser_whole: false,
            note_font: gpui_flow::TextFont::Auto,
            note_size: gpui_flow::TextSize::Medium,
        }
    }
}

impl ToolDefaults {
    pub(super) fn markers_for(
        &self,
        arrow: bool,
    ) -> (gpui_flow::MarkerType, gpui_flow::MarkerType) {
        if arrow {
            (self.arrow_start_marker, self.arrow_end_marker)
        } else {
            (self.line_start_marker, self.line_end_marker)
        }
    }

    pub(super) fn cycle_start_marker(&mut self, arrow: bool) {
        let next = crate::flow_space::next_marker(self.markers_for(arrow).0);
        if arrow {
            self.arrow_start_marker = next;
        } else {
            self.line_start_marker = next;
        }
    }

    pub(super) fn cycle_end_marker(&mut self, arrow: bool) {
        let next = crate::flow_space::next_marker(self.markers_for(arrow).1);
        if arrow {
            self.arrow_end_marker = next;
        } else {
            self.line_end_marker = next;
        }
    }

    pub(super) fn apply_to_shape(&self, node: &mut FlowNode) {
        if let Some(fill) = self.shape_fill {
            node.fill_color = Some(fill);
        }
        if let Some(width) = self.shape_stroke_width {
            node.shape_style.stroke_width = Some(width);
        }
    }

    pub(super) fn apply_to_ink(&self, node: &mut FlowNode) {
        if let Some(color) = self.pencil_color {
            node.stroke_color = Some(color);
        }
        if let Some(width) = self.pencil_width {
            node.shape_style.stroke_width = Some(width);
        }
    }

    pub(super) fn apply_to_note(&self, node: &mut FlowNode) {
        node.text_style.font = self.note_font;
        node.text_style.size = self.note_size;
    }
}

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
            "eraserWhole": false
        }
    })
}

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
    Danger,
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
    let label: SharedString = label.into();
    let t = flow_tokens(cx);
    let ink = super::tools::active_ink(&t);
    let text_color = if active {
        ink
    } else if tone == TrayTone::Danger {
        t.red
    } else {
        t.fg
    };
    div()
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
        .border_color(if active { t.accent } else { t.line })
        .bg(if active { t.button_on } else { t.pane })
        .text_size(px(10.))
        .text_color(text_color)
        .when(!enabled, |el| el.opacity(0.4))
        .hover(move |el| {
            if !enabled {
                el
            } else if active {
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
        .child(label)
        .into_any_element()
}

fn tray_color_swatch(
    id: impl Into<gpui_kit::ElementId>,
    aria_label: impl Into<SharedString>,
    color: Option<u32>,
    active: bool,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let aria_label: SharedString = aria_label.into();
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
    swatch
        .hover(move |el| el.border_color(t.fg_strong))
        .focus_visible(move |el| el.border_color(t.accent))
        .on_click(cx.listener(move |s, _, w, cx| {
            on_click(s, w, cx);
            w.focus(&s.core.flow.focus_handle(cx), cx);
            cx.notify();
        }))
        .into_any_element()
}

impl Architecture {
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
        match task {
            DrawingTask::Idle => return None,
            DrawingTask::Shape(kind) => {
                let label = match kind {
                    "rectangle" => "Rectangle",
                    "diamond" => "Diamond",
                    "ellipse" => "Ellipse",
                    "triangle" => "Triangle",
                    other => other,
                };
                row = row.child(tray_badge(label, &t)).child(tray_separator(&t));
                let auto_active = self.tool_defaults.shape_fill.is_none();
                row = row.child(tray_color_swatch(
                    "tray-shape-fill-auto",
                    "Auto fill",
                    None,
                    auto_active,
                    cx,
                    |s, _, _| s.tool_defaults.shape_fill = None,
                ));
                for (name, color) in super::palette::FILLS {
                    let active = self.tool_defaults.shape_fill == Some(color);
                    row = row.child(tray_color_swatch(
                        format!("tray-shape-fill-{name}"),
                        format!("Fill: {name}"),
                        Some(color),
                        active,
                        cx,
                        move |s, _, _| s.tool_defaults.shape_fill = Some(color),
                    ));
                }
                row = row.child(tray_separator(&t));
                for (id, label, value) in [
                    ("tray-shape-w-1", "Thin", Some(1u8)),
                    ("tray-shape-w-auto", "Med", None),
                    ("tray-shape-w-3", "Bold", Some(3u8)),
                ] {
                    let active = self.tool_defaults.shape_stroke_width == value;
                    row = row.child(tray_pill(
                        id,
                        label,
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, _| {
                            s.tool_defaults.shape_stroke_width = value;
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
                    |s, _, _| {
                        s.keep_tool = !s.keep_tool;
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
                for route in ConnectorRoute::ALL {
                    let active = self.tool_defaults.connector_route == route;
                    row = row.child(tray_pill(
                        format!("tray-route-{}", route.id()),
                        route.label(),
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, _| {
                            s.tool_defaults.connector_route = route;
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                row = row.child(tray_pill(
                    "tray-conn-dashed",
                    "Dashed",
                    self.tool_defaults.connector_dashed,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, _| {
                        s.tool_defaults.connector_dashed = !s.tool_defaults.connector_dashed;
                        true
                    },
                ));
                let (start, end) = self.tool_defaults.markers_for(arrow);
                row = row.child(tray_pill(
                    "tray-conn-start",
                    format!("Start: {}", marker_short_label(start)),
                    start != gpui_flow::MarkerType::None,
                    TrayTone::Normal,
                    true,
                    cx,
                    move |s, _, _| {
                        s.tool_defaults.cycle_start_marker(arrow);
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-conn-end",
                    format!("End: {}", marker_short_label(end)),
                    end != gpui_flow::MarkerType::None,
                    TrayTone::Normal,
                    true,
                    cx,
                    move |s, _, _| {
                        s.tool_defaults.cycle_end_marker(arrow);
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
                    |s, _, _| {
                        s.keep_tool = !s.keep_tool;
                        true
                    },
                ));
            }
            DrawingTask::Pencil => {
                row = row
                    .child(tray_badge("Pencil", &t))
                    .child(tray_separator(&t));
                let auto_active = self.tool_defaults.pencil_color.is_none();
                row = row.child(tray_color_swatch(
                    "tray-pen-color-auto",
                    "Auto ink",
                    None,
                    auto_active,
                    cx,
                    |s, _, _| s.tool_defaults.pencil_color = None,
                ));
                for (name, color) in super::palette::STROKES {
                    let active = self.tool_defaults.pencil_color == Some(color);
                    row = row.child(tray_color_swatch(
                        format!("tray-pen-color-{name}"),
                        format!("Ink: {name}"),
                        Some(color),
                        active,
                        cx,
                        move |s, _, _| s.tool_defaults.pencil_color = Some(color),
                    ));
                }
                row = row.child(tray_separator(&t));
                for (id, label, value) in [
                    ("tray-pen-w-2", "Fine", Some(2u8)),
                    ("tray-pen-w-3", "Med", Some(3u8)),
                    ("tray-pen-w-5", "Bold", Some(5u8)),
                ] {
                    let active = self.tool_defaults.pencil_width == value;
                    row = row.child(tray_pill(
                        id,
                        label,
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, _| {
                            s.tool_defaults.pencil_width = value;
                            true
                        },
                    ));
                }
                row = row.child(tray_separator(&t));
                row = row.child(tray_pill(
                    "tray-pen-recognize",
                    "Hold to shape",
                    self.tool_defaults.pencil_recognize,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, _| {
                        s.tool_defaults.pencil_recognize = !s.tool_defaults.pencil_recognize;
                        true
                    },
                ));
            }
            DrawingTask::Eraser => {
                row = row
                    .child(tray_badge("Eraser", &t))
                    .child(tray_separator(&t));
                row = row.child(tray_pill(
                    "tray-erase-partial",
                    "Partial",
                    !self.tool_defaults.eraser_whole,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, _| {
                        s.tool_defaults.eraser_whole = false;
                        true
                    },
                ));
                row = row.child(tray_pill(
                    "tray-erase-whole",
                    "Whole",
                    self.tool_defaults.eraser_whole,
                    TrayTone::Normal,
                    true,
                    cx,
                    |s, _, _| {
                        s.tool_defaults.eraser_whole = true;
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
                for font in [
                    gpui_flow::TextFont::Auto,
                    gpui_flow::TextFont::Sans,
                    gpui_flow::TextFont::Hand,
                    gpui_flow::TextFont::Mono,
                ] {
                    let active = self.tool_defaults.note_font == font;
                    row = row.child(tray_pill(
                        format!("tray-note-font-{}", font.label()),
                        font.label(),
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, _| {
                            s.tool_defaults.note_font = font;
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
                    let active = self.tool_defaults.note_size == size;
                    row = row.child(tray_pill(
                        format!("tray-note-size-{variant}"),
                        size.short_label(),
                        active,
                        TrayTone::Normal,
                        true,
                        cx,
                        move |s, _, _| {
                            s.tool_defaults.note_size = size;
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
}

#[cfg(test)]
mod tests {
    use super::{ConnectorRoute, ToolDefaults, browser_catalog};
    use crate::spaces::architecture::{
        formats::{Drawing, card},
        ink::{self},
        stencils::Library,
    };
    use gpui_flow::{AlignAction, EdgeType, FlowPoint, FlowState, MarkerType, TextFont, TextSize};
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
        assert_eq!(ConnectorRoute::Straight.id(), "Straight");
        assert_eq!(ConnectorRoute::Elbow.label(), "Elbow");
        assert_eq!(ConnectorRoute::Curve.id(), "Curve");
    }

    #[test]
    fn tool_defaults_cycle_markers_independently_for_arrows_and_lines() {
        let mut defaults = ToolDefaults::default();
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::None, MarkerType::ArrowClosed)
        );
        assert_eq!(
            defaults.markers_for(false),
            (MarkerType::None, MarkerType::None)
        );

        defaults.cycle_end_marker(true);
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::None, MarkerType::ArrowOpen)
        );
        defaults.cycle_end_marker(true);
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::None, MarkerType::Diamond)
        );
        defaults.cycle_end_marker(true);
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::None, MarkerType::None)
        );
        defaults.cycle_end_marker(true);
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::None, MarkerType::ArrowClosed)
        );

        defaults.cycle_start_marker(false);
        assert_eq!(
            defaults.markers_for(false),
            (MarkerType::ArrowClosed, MarkerType::None)
        );
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::None, MarkerType::ArrowClosed)
        );
        defaults.cycle_start_marker(true);
        assert_eq!(
            defaults.markers_for(true),
            (MarkerType::ArrowClosed, MarkerType::ArrowClosed)
        );
    }

    #[test]
    fn tool_defaults_apply_to_shapes_ink_and_notes() {
        let mut defaults = ToolDefaults::default();
        let mut shape = card("shape", "", "rectangle");
        defaults.apply_to_shape(&mut shape);
        assert_eq!(shape.fill_color, None);
        assert_eq!(shape.shape_style.stroke_width, None);

        defaults.shape_fill = Some(0xdceaff);
        defaults.shape_stroke_width = Some(3);
        defaults.apply_to_shape(&mut shape);
        assert_eq!(shape.fill_color, Some(0xdceaff));
        assert_eq!(shape.shape_style.stroke_width, Some(3));

        let mut ink = ink::stroke(
            "ink",
            "pencil",
            &[FlowPoint::new(0., 0.), FlowPoint::new(20., 10.)],
        );
        defaults.apply_to_ink(&mut ink);
        assert_eq!(ink.stroke_color, None);
        assert_eq!(ink.shape_style.stroke_width, None);
        defaults.pencil_color = Some(0x147565);
        defaults.pencil_width = Some(5);
        defaults.apply_to_ink(&mut ink);
        assert_eq!(ink.stroke_color, Some(0x147565));
        assert_eq!(ink.shape_style.stroke_width, Some(5));
        let state = FlowState::new(vec![ink], vec![]);
        let bytes = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let (doc, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(doc.nodes[0].stroke_color, Some(0x147565));
        assert_eq!(doc.nodes[0].shape_style.stroke_width, Some(5));

        let mut note = card("note", "", "text");
        defaults.note_font = TextFont::Hand;
        defaults.note_size = TextSize::Large;
        defaults.apply_to_note(&mut note);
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
        assert_eq!(catalog["defaults"]["eraserWhole"], json!(false));
    }
}
