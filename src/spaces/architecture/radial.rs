use super::*;
use gpui_flow::{EdgeId, EdgeType, NodeId, RADIAL_DEAD_ZONE_PX, RADIAL_RADIUS_PX, RadialDirection};
use gpui_kit::component::Colorize as _;
use serde_json::{Value, json};
use std::f32::consts::TAU;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RadialContext {
    Canvas,
    Node(NodeId),
    Multi,
    Edge(EdgeId),
}

#[derive(Clone, Debug)]
pub(crate) struct RadialItem {
    pub dir: RadialDirection,
    pub id: &'static str,
    pub label: String,
    pub danger: bool,
    pub disabled: bool,
}

#[derive(Clone, Copy)]
struct CatalogEntry {
    dir: RadialDirection,
    id: &'static str,
    label: &'static str,
    danger: bool,
}

const CANVAS: &[CatalogEntry] = &[
    CatalogEntry {
        dir: RadialDirection::North,
        id: "add-rectangle",
        label: "Rectangle",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::NorthEast,
        id: "add-diamond",
        label: "Diamond",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::East,
        id: "add-note",
        label: "Note",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::SouthEast,
        id: "add-frame",
        label: "Frame",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::South,
        id: "fit-view",
        label: "Fit view",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::West,
        id: "open-layout",
        label: "Layout",
        danger: false,
    },
];

const NODE: &[CatalogEntry] = &[
    CatalogEntry {
        dir: RadialDirection::North,
        id: "edit-label",
        label: "Label",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::NorthEast,
        id: "duplicate",
        label: "Duplicate",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::East,
        id: "branch-right",
        label: "Branch",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::SouthEast,
        id: "cycle-shape",
        label: "Next shape",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::South,
        id: "delete",
        label: "Delete",
        danger: true,
    },
    CatalogEntry {
        dir: RadialDirection::SouthWest,
        id: "toggle-lock",
        label: "Lock",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::West,
        id: "toggle-pin",
        label: "Pin",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::NorthWest,
        id: "copy-style",
        label: "Copy style",
        danger: false,
    },
];

const MULTI: &[CatalogEntry] = &[
    CatalogEntry {
        dir: RadialDirection::North,
        id: "align-row",
        label: "Align row",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::NorthEast,
        id: "align-left",
        label: "Align left",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::East,
        id: "duplicate",
        label: "Duplicate",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::South,
        id: "delete",
        label: "Delete",
        danger: true,
    },
    CatalogEntry {
        dir: RadialDirection::SouthWest,
        id: "toggle-lock",
        label: "Lock",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::West,
        id: "toggle-pin",
        label: "Pin",
        danger: false,
    },
];

const EDGE: &[CatalogEntry] = &[
    CatalogEntry {
        dir: RadialDirection::North,
        id: "edit-label",
        label: "Label",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::NorthEast,
        id: "add-label",
        label: "+ Label",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::East,
        id: "cycle-route",
        label: "Route",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::South,
        id: "delete",
        label: "Delete",
        danger: true,
    },
    CatalogEntry {
        dir: RadialDirection::SouthWest,
        id: "toggle-dashed",
        label: "Dashed",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::West,
        id: "toggle-bend",
        label: "+ Bend",
        danger: false,
    },
    CatalogEntry {
        dir: RadialDirection::NorthWest,
        id: "reverse-edge",
        label: "Reverse",
        danger: false,
    },
];

fn catalog_list(entries: &[CatalogEntry]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|entry| {
                json!({
                    "dir": entry.dir,
                    "digit": entry.dir.key_digit().to_string(),
                    "id": entry.id,
                    "label": entry.label,
                    "danger": entry.danger,
                })
            })
            .collect(),
    )
}

pub(crate) fn browser_catalog() -> Value {
    json!({
        "deadZonePx": RADIAL_DEAD_ZONE_PX,
        "radiusPx": RADIAL_RADIUS_PX,
        "shortcut": "Shift+R",
        "contexts": {
            "canvas": catalog_list(CANVAS),
            "node": catalog_list(NODE),
            "multi": catalog_list(MULTI),
            "edge": catalog_list(EDGE),
        }
    })
}

fn base_item(entry: &CatalogEntry, disabled: bool) -> RadialItem {
    RadialItem {
        dir: entry.dir,
        id: entry.id,
        label: entry.label.to_owned(),
        danger: entry.danger,
        disabled,
    }
}

pub(crate) fn items_for_state(context: &RadialContext, state: &FlowState) -> Vec<RadialItem> {
    let interactive = state.interactive;
    match context {
        RadialContext::Canvas => CANVAS
            .iter()
            .map(|entry| {
                let mutating = matches!(
                    entry.id,
                    "add-rectangle" | "add-diamond" | "add-note" | "add-frame"
                );
                base_item(entry, mutating && !interactive)
            })
            .collect(),
        RadialContext::Node(id) => {
            let Some(node) = state.get_node(id) else {
                return Vec::new();
            };
            let locked = node.locked;
            let pinned = node.pinned;
            let k = kind(node);
            let boundary = k == "Boundary";
            let collapsed = node.collapsed;
            let basic = formats::is_basic(k);
            let branchable = direct::branchable(node);
            let styleable = brush::editable(node);
            NODE.iter()
                .map(|entry| {
                    let mut item = base_item(entry, false);
                    match entry.dir {
                        RadialDirection::North
                        | RadialDirection::NorthEast
                        | RadialDirection::South => {
                            item.disabled = locked || !interactive;
                        }
                        RadialDirection::East => {
                            item.disabled = locked || !branchable || !interactive;
                        }
                        RadialDirection::SouthEast => {
                            if boundary {
                                item.id = "toggle-collapse";
                                item.label = if collapsed {
                                    "Expand".to_owned()
                                } else {
                                    "Collapse".to_owned()
                                };
                                item.disabled = locked || !interactive;
                            } else if basic {
                                item.id = "cycle-shape";
                                item.label = "Next shape".to_owned();
                                item.disabled = locked || !interactive;
                            } else {
                                item.id = "open-inspector";
                                item.label = "Inspector".to_owned();
                                item.disabled = false;
                            }
                        }
                        RadialDirection::SouthWest => {
                            item.label = if locked {
                                "Unlock".to_owned()
                            } else {
                                "Lock".to_owned()
                            };
                            item.disabled = !interactive;
                        }
                        RadialDirection::West => {
                            item.label = if pinned {
                                "Unpin".to_owned()
                            } else {
                                "Pin".to_owned()
                            };
                            item.disabled = locked || !interactive;
                        }
                        RadialDirection::NorthWest => {
                            item.disabled = !styleable;
                        }
                    }
                    item
                })
                .collect()
        }
        RadialContext::Multi => {
            let selected: Vec<&FlowNode> = state
                .nodes
                .iter()
                .filter(|node| node.selected && !node.hidden && !node.user_hidden)
                .collect();
            let all_locked = !selected.is_empty() && selected.iter().all(|node| node.locked);
            let unlocked: Vec<&FlowNode> = selected
                .iter()
                .copied()
                .filter(|node| !node.locked)
                .collect();
            let has_unlocked = !unlocked.is_empty();
            let all_pinned = has_unlocked && unlocked.iter().all(|node| node.pinned);
            MULTI
                .iter()
                .map(|entry| {
                    let mut item = base_item(entry, false);
                    match entry.dir {
                        RadialDirection::North
                        | RadialDirection::NorthEast
                        | RadialDirection::East
                        | RadialDirection::South => {
                            item.disabled = !interactive || !has_unlocked;
                        }
                        RadialDirection::SouthWest => {
                            item.label = if all_locked {
                                "Unlock".to_owned()
                            } else {
                                "Lock".to_owned()
                            };
                            item.disabled = !interactive;
                        }
                        RadialDirection::West => {
                            item.label = if all_pinned {
                                "Unpin".to_owned()
                            } else {
                                "Pin".to_owned()
                            };
                            item.disabled = !interactive || !has_unlocked;
                        }
                        _ => {}
                    }
                    item
                })
                .collect()
        }
        RadialContext::Edge(id) => {
            let Some(edge) = state.edges.iter().find(|edge| edge.id == *id) else {
                return Vec::new();
            };
            EDGE.iter()
                .map(|entry| {
                    let mut item = base_item(entry, false);
                    match entry.dir {
                        RadialDirection::North
                        | RadialDirection::East
                        | RadialDirection::South
                        | RadialDirection::NorthWest => {
                            item.disabled = !interactive;
                        }
                        RadialDirection::NorthEast => {
                            item.disabled = !interactive
                                || edge.extra_labels.len() >= gpui_flow::MAX_EDGE_EXTRA_LABELS;
                        }
                        RadialDirection::SouthWest => {
                            item.label = if edge.dashed {
                                "Solid".to_owned()
                            } else {
                                "Dashed".to_owned()
                            };
                            item.disabled = !interactive;
                        }
                        RadialDirection::West => {
                            item.label = if edge.waypoints.is_empty() {
                                "+ Bend".to_owned()
                            } else {
                                "Clear bend".to_owned()
                            };
                            item.disabled = !interactive;
                        }
                        _ => {}
                    }
                    item
                })
                .collect()
        }
    }
}

fn available_dirs(items: &[RadialItem]) -> Vec<RadialDirection> {
    items
        .iter()
        .filter(|item| !item.disabled)
        .map(|item| item.dir)
        .collect()
}

pub(super) struct RadialMenu {
    pub(super) center: (f32, f32),
    pub(super) press_pos: (f32, f32),
    pub(super) flow_pos: FlowPoint,
    pub(super) context: RadialContext,
    pub(super) active: Option<RadialDirection>,
    pub(super) dragging: bool,
    pub(super) drag_pos: Option<(f32, f32)>,
    pub(super) left_dead_zone: bool,
}

fn hit_test_node(state: &FlowState, x: f32, y: f32) -> Option<NodeId> {
    let zoom = state.viewport.zoom;
    let mut order: Vec<usize> = state
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| !node.hidden && !node.user_hidden && node.selectable)
        .map(|(index, _)| index)
        .collect();
    order.sort_by_key(|&index| state.nodes[index].z_index);
    for &index in order.iter().rev() {
        let node = &state.nodes[index];
        let (sx, sy) = state.viewport.flow_to_screen(node.position);
        let (width, height) = node.dimensions();
        let (width, height) = (width * zoom, height * zoom);
        let lx = x - sx;
        let ly = y - sy;
        if lx < 0.0 || ly < 0.0 || lx > width || ly > height {
            continue;
        }
        if node.z_index < 0 && kind(node) == "Boundary" {
            if node.collapsed {
                return Some(node.id.clone());
            }
            let header = node
                .drag_handle_height
                .unwrap_or(gpui_flow::FRAME_HEADER_HEIGHT)
                * zoom;
            let border = 8.0_f32.min(width * 0.5).min(height * 0.5);
            let on_header = ly <= header;
            let on_border =
                lx <= border || ly <= border || lx >= width - border || ly >= height - border;
            if on_header || on_border {
                return Some(node.id.clone());
            }
            continue;
        }
        return Some(node.id.clone());
    }
    None
}

fn toggle_selected_lock(state: &mut FlowState) -> bool {
    if !state.interactive {
        return false;
    }
    let targets: Vec<NodeId> = state
        .nodes
        .iter()
        .filter(|node| node.selected && !node.hidden && !node.user_hidden)
        .map(|node| node.id.clone())
        .collect();
    if targets.is_empty() {
        return false;
    }
    let all_locked = targets
        .iter()
        .all(|id| state.get_node(id).is_some_and(|node| node.locked));
    let next = !all_locked;
    if targets
        .iter()
        .all(|id| state.get_node(id).is_none_or(|node| node.locked == next))
    {
        return false;
    }
    state.push_undo();
    for id in targets {
        if let Some(node) = state.get_node_mut(&id) {
            node.locked = next;
        }
    }
    true
}

fn paint_dot(window: &mut Window, center: Point<Pixels>, radius: f32, color: Hsla) {
    let mut builder = PathBuilder::fill();
    let mut points = Vec::with_capacity(20);
    for index in 0..20 {
        let angle = index as f32 / 20.0 * TAU;
        points.push(center + point(px(angle.cos() * radius), px(angle.sin() * radius)));
    }
    builder.add_polygon(&points, true);
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

impl Architecture {
    fn prepare_for_radial(&mut self, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            self.commit_label(cx);
        }
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.slash = None;
        self.branch = None;
        self.history_open = false;
        self.history_renaming = None;
        self.history_status = None;
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.layers_open = false;
        self.layers_needs_focus = false;
        self.present_open = false;
        self.editing_slide_id = None;
        self.defaults_menu_open = false;
        self.radial = None;
    }

    pub(super) fn begin_radial_right_press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.presenting || self.history_scrub.is_some() {
            return;
        }
        self.prepare_for_radial(cx);
        let (ox, oy) = self.core.flow.read(cx).canvas_origin();
        let x = event.position.x.as_f32() - ox;
        let y = event.position.y.as_f32() - oy;
        let mut context = RadialContext::Canvas;
        let mut flow_pos = FlowPoint::new(0.0, 0.0);
        let canvas = self.core.state.update(cx, |state, state_cx| {
            let canvas = state.canvas_size().unwrap_or((920.0, 600.0));
            flow_pos = state.viewport.screen_to_flow(x, y);
            if let Some(id) = hit_test_node(state, x, y) {
                let selected_count = state
                    .nodes
                    .iter()
                    .filter(|node| node.selected && !node.hidden)
                    .count();
                let already = state.get_node(&id).is_some_and(|node| node.selected);
                if already && selected_count >= 2 {
                    context = RadialContext::Multi;
                } else {
                    for node in &mut state.nodes {
                        node.selected = node.id == id && !node.hidden;
                    }
                    for edge in &mut state.edges {
                        edge.selected = false;
                    }
                    context = RadialContext::Node(id);
                }
                state_cx.notify();
            } else if let Some(edge_id) = gpui_flow::edges::hit_test_edges(state, x, y, 7.0) {
                state.clear_selection();
                if let Some(edge) = state.edges.iter_mut().find(|edge| edge.id == edge_id) {
                    edge.selected = true;
                }
                context = RadialContext::Edge(edge_id);
                state_cx.notify();
            }
            canvas
        });
        let center = gpui_flow::clamp_radial_center((x, y), canvas, 158.0, 124.0, 12.0);
        self.radial = Some(RadialMenu {
            center,
            press_pos: (x, y),
            flow_pos,
            context,
            active: None,
            dragging: true,
            drag_pos: Some((x, y)),
            left_dead_zone: false,
        });
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn update_radial_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(radial) = self.radial.as_ref() else {
            return;
        };
        if !radial.dragging {
            return;
        }
        let context = radial.context.clone();
        let press_pos = radial.press_pos;
        let (ox, oy) = self.core.flow.read(cx).canvas_origin();
        let x = event.position.x.as_f32() - ox;
        let y = event.position.y.as_f32() - oy;
        let available = {
            let state = self.core.state.read(cx);
            available_dirs(&items_for_state(&context, state))
        };
        let nearest = RadialDirection::nearest_available(
            x - press_pos.0,
            y - press_pos.1,
            RADIAL_DEAD_ZONE_PX,
            &available,
        );
        if let Some(radial) = self.radial.as_mut() {
            radial.drag_pos = Some((x, y));
            match nearest {
                Some(dir) => {
                    radial.left_dead_zone = true;
                    radial.active = Some(dir);
                }
                None => {
                    radial.active = None;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn finish_radial_right_press(
        &mut self,
        _event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(radial) = self.radial.as_mut() else {
            return;
        };
        if !radial.dragging {
            return;
        }
        radial.dragging = false;
        radial.drag_pos = None;
        let flick = radial.left_dead_zone;
        let active = radial.active;
        let context = radial.context.clone();
        let flow_pos = radial.flow_pos;
        if !flick {
            cx.notify();
            return;
        }
        if let Some(dir) = active {
            let eligible = {
                let state = self.core.state.read(cx);
                items_for_state(&context, state)
                    .into_iter()
                    .find(|item| item.dir == dir && !item.disabled)
            };
            if let Some(item) = eligible {
                let id = item.id;
                self.radial = None;
                self.execute_radial_action(&context, id, flow_pos, window, cx);
                return;
            }
        }
        self.radial = None;
        cx.notify();
    }

    pub(super) fn open_radial_from_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prepare_for_radial(cx);
        let (ox, oy) = self.core.flow.read(cx).canvas_origin();
        let pointer_local = self.pointer.and_then(|pointer| {
            let local = (pointer.x.as_f32() - ox, pointer.y.as_f32() - oy);
            let canvas = self
                .core
                .state
                .read(cx)
                .canvas_size()
                .unwrap_or((920.0, 600.0));
            ((0.0..canvas.0).contains(&local.0) && (0.0..canvas.1).contains(&local.1))
                .then_some(local)
        });
        let (context, anchor, flow_pos, canvas) = {
            let state = self.core.state.read(cx);
            let canvas = state.canvas_size().unwrap_or((920.0, 600.0));
            let selected_nodes: Vec<&FlowNode> = state
                .nodes
                .iter()
                .filter(|node| node.selected && !node.hidden && !node.user_hidden)
                .collect();
            let selected_edge = state
                .edges
                .iter()
                .find(|edge| edge.selected && !edge.hidden);
            if selected_nodes.len() >= 2
                && let Some((left, top, right, bottom)) = state.visible_nodes_bounds(true)
            {
                let center_flow = FlowPoint::new((left + right) * 0.5, (top + bottom) * 0.5);
                let anchor = state.viewport.flow_to_screen(center_flow);
                (RadialContext::Multi, anchor, center_flow, canvas)
            } else if let Some(edge) = selected_edge
                && selected_nodes.iter().all(|node| kind(node) == "Boundary")
            {
                let anchor = gpui_flow::edges::compute_edge_label_position(state, edge)
                    .unwrap_or((canvas.0 * 0.5, canvas.1 * 0.5));
                let flow_pos = state.viewport.screen_to_flow(anchor.0, anchor.1);
                (
                    RadialContext::Edge(edge.id.clone()),
                    anchor,
                    flow_pos,
                    canvas,
                )
            } else if let Some(node) = selected_nodes.first() {
                let (width, height) = node.dimensions();
                let center_flow = FlowPoint::new(
                    node.position.x + width * 0.5,
                    node.position.y + height * 0.5,
                );
                let anchor = state.viewport.flow_to_screen(center_flow);
                (
                    RadialContext::Node(node.id.clone()),
                    anchor,
                    center_flow,
                    canvas,
                )
            } else if let Some(edge) = selected_edge {
                let anchor = gpui_flow::edges::compute_edge_label_position(state, edge)
                    .unwrap_or((canvas.0 * 0.5, canvas.1 * 0.5));
                let flow_pos = state.viewport.screen_to_flow(anchor.0, anchor.1);
                (
                    RadialContext::Edge(edge.id.clone()),
                    anchor,
                    flow_pos,
                    canvas,
                )
            } else {
                let anchor = pointer_local.unwrap_or((canvas.0 * 0.5, canvas.1 * 0.5));
                let flow_pos = state.viewport.screen_to_flow(anchor.0, anchor.1);
                (RadialContext::Canvas, anchor, flow_pos, canvas)
            }
        };
        let items = {
            let state = self.core.state.read(cx);
            items_for_state(&context, state)
        };
        let active = items
            .iter()
            .find(|item| !item.disabled)
            .or_else(|| items.first())
            .map(|item| item.dir);
        let center = gpui_flow::clamp_radial_center(anchor, canvas, 158.0, 124.0, 12.0);
        self.radial = Some(RadialMenu {
            center,
            press_pos: anchor,
            flow_pos,
            context,
            active,
            dragging: false,
            drag_pos: None,
            left_dead_zone: false,
        });
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn close_radial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.radial = None;
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn handle_radial_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(radial) = self.radial.as_ref() else {
            return;
        };
        let context = radial.context.clone();
        let flow_pos = radial.flow_pos;
        let active = radial.active;
        let items = {
            let state = self.core.state.read(cx);
            items_for_state(&context, state)
        };
        let available = available_dirs(&items);
        match key {
            "escape" => {
                self.radial = None;
                cx.notify();
            }
            "up" | "right" | "down" | "left" => {
                let vector = match key {
                    "up" => (0.0, -1.0),
                    "right" => (1.0, 0.0),
                    "down" => (0.0, 1.0),
                    _ => (-1.0, 0.0),
                };
                if let Some(dir) =
                    RadialDirection::nearest_available(vector.0, vector.1, 0.0, &available)
                    && let Some(radial) = self.radial.as_mut()
                {
                    radial.active = Some(dir);
                    cx.notify();
                }
            }
            "tab" | "[" | "]" => {
                let delta: isize = if key == "tab" {
                    if shift { -1 } else { 1 }
                } else if key == "[" {
                    -1
                } else {
                    1
                };
                if !available.is_empty() {
                    let chosen = if let Some(current) = active {
                        (1..=8)
                            .map(|step| current.step(delta * step))
                            .find(|dir| available.contains(dir))
                    } else if delta > 0 {
                        available.first().copied()
                    } else {
                        available.last().copied()
                    };
                    if let Some(dir) = chosen
                        && let Some(radial) = self.radial.as_mut()
                    {
                        radial.active = Some(dir);
                        cx.notify();
                    }
                }
            }
            "enter" | "space" => {
                if let Some(dir) = active
                    && let Some(item) = items.iter().find(|item| item.dir == dir && !item.disabled)
                {
                    let id = item.id;
                    self.radial = None;
                    self.execute_radial_action(&context, id, flow_pos, window, cx);
                }
            }
            _ => {
                let mut chars = key.chars();
                if let (Some(ch), None) = (chars.next(), chars.next())
                    && let Some(dir) = RadialDirection::from_key_digit(ch)
                    && let Some(item) = items.iter().find(|item| item.dir == dir && !item.disabled)
                {
                    let id = item.id;
                    self.radial = None;
                    self.execute_radial_action(&context, id, flow_pos, window, cx);
                }
            }
        }
    }

    pub(super) fn execute_radial_action(
        &mut self,
        context: &RadialContext,
        id: &'static str,
        flow_pos: FlowPoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.radial = None;
        window.focus(&self.core.flow.focus_handle(cx), cx);
        match (context, id) {
            (RadialContext::Canvas, "add-rectangle" | "add-diamond") => {
                let shape = if id == "add-rectangle" {
                    "rectangle"
                } else {
                    "diamond"
                };
                let node_id = self.core.state.read(cx).unique_id("shape");
                let mut node = card(&node_id, "", shape)
                    .size(160.0, 88.0)
                    .sketch(self.sketch_on(cx));
                node.position = FlowPoint::new(flow_pos.x - 80.0, flow_pos.y - 44.0);
                self.edit(cx, |state| place(state, node));
                self.begin_label(node_id, window, cx);
            }
            (RadialContext::Canvas, "add-note") => {
                self.start_text(flow_pos, flow_pos, window, cx);
            }
            (RadialContext::Canvas, "add-frame") => {
                let node_id = self.core.state.read(cx).unique_id("group");
                let mut node = card(&node_id, "Frame", "Boundary")
                    .size(360.0, 240.0)
                    .sketch(self.sketch_on(cx));
                node.position = FlowPoint::new(flow_pos.x - 180.0, flow_pos.y - 120.0);
                self.edit(cx, |state| place(state, node));
                self.begin_label(node_id, window, cx);
            }
            (RadialContext::Canvas, "fit-view") => {
                let focus = self.focus;
                self.core.state.update(cx, |state, state_cx| {
                    fit_with_focus(state, focus);
                    state_cx.notify();
                });
            }
            (RadialContext::Canvas, "open-layout") => {
                self.toggle_layout_menu(window, cx);
            }
            (RadialContext::Node(node_id), "edit-label") => {
                self.begin_label(node_id.clone(), window, cx);
            }
            (RadialContext::Node(_), "duplicate") | (RadialContext::Multi, "duplicate") => {
                self.edit(cx, |state| {
                    state.duplicate_selected();
                });
            }
            (RadialContext::Node(_), "branch-right") => {
                self.add_step(Direction::Right, window, cx);
            }
            (RadialContext::Node(node_id), "toggle-collapse") => {
                self.edit(cx, |state| {
                    state.toggle_boundary_collapse(node_id);
                });
            }
            (RadialContext::Node(_), "cycle-shape") => {
                self.edit(cx, |state| {
                    for edge in &mut state.edges {
                        edge.selected = false;
                    }
                    direct::cycle_shape(state, false);
                });
            }
            (RadialContext::Node(_), "open-inspector") => {
                if self.focus {
                    self.set_focus(false, Some(window), cx);
                }
                if self.pane == Pane::Source {
                    self.pane = Pane::C4;
                }
                self.properties = true;
            }
            (RadialContext::Node(_), "delete") | (RadialContext::Multi, "delete") => {
                self.edit(cx, |state| {
                    state.delete_selected();
                });
            }
            (RadialContext::Node(node_id), "toggle-lock") => {
                self.edit(cx, |state| {
                    state.toggle_node_locked(node_id);
                });
            }
            (RadialContext::Multi, "toggle-lock") => {
                self.edit(cx, |state| {
                    toggle_selected_lock(state);
                });
            }
            (RadialContext::Node(_), "toggle-pin") | (RadialContext::Multi, "toggle-pin") => {
                self.toggle_selected_pin(window, cx);
            }
            (RadialContext::Node(_), "copy-style") => {
                self.copy_style(false, window, cx);
            }
            (RadialContext::Multi, "align-row") => {
                self.edit(cx, |state| {
                    state.align_selected_row();
                });
            }
            (RadialContext::Multi, "align-left") => {
                self.edit(cx, |state| {
                    state.align_selected_left();
                });
            }
            (RadialContext::Edge(edge_id), "edit-label") => {
                self.begin_edge_label(edge_id.clone(), window, cx);
            }
            (RadialContext::Edge(edge_id), "add-label") => {
                self.begin_add_edge_label(edge_id.clone(), window, cx);
            }
            (RadialContext::Edge(edge_id), "cycle-route") => {
                let edge_id = edge_id.clone();
                self.edit(cx, move |state| {
                    let Some(current) = state
                        .edges
                        .iter()
                        .find(|edge| edge.id == edge_id)
                        .map(|edge| edge.edge_type)
                    else {
                        return;
                    };
                    let next = match current {
                        EdgeType::Straight => crate::flow_space::ELBOW,
                        EdgeType::Step { .. } | EdgeType::SmoothStep { .. } => {
                            EdgeType::SimpleBezier
                        }
                        EdgeType::Bezier { .. } | EdgeType::SimpleBezier => EdgeType::Straight,
                    };
                    state.set_edge_type_for(&edge_id, next);
                });
            }
            (RadialContext::Edge(edge_id), "delete") => {
                let edge_id = edge_id.clone();
                self.edit(cx, move |state| {
                    for node in &mut state.nodes {
                        node.selected = false;
                    }
                    for edge in &mut state.edges {
                        edge.selected = edge.id == edge_id;
                    }
                    state.delete_selected();
                });
            }
            (RadialContext::Edge(edge_id), "toggle-dashed") => {
                let edge_id = edge_id.clone();
                self.edit(cx, move |state| {
                    state.toggle_edge_dashed(&edge_id);
                });
            }
            (RadialContext::Edge(edge_id), "toggle-bend") => {
                let edge_id = edge_id.clone();
                self.edit(cx, move |state| {
                    let Some(has_waypoints) = state
                        .edges
                        .iter()
                        .find(|edge| edge.id == edge_id)
                        .map(|edge| !edge.waypoints.is_empty())
                    else {
                        return;
                    };
                    if has_waypoints {
                        state.clear_edge_waypoints(&edge_id);
                        return;
                    }
                    let position =
                        state
                            .edges
                            .iter()
                            .find(|edge| edge.id == edge_id)
                            .and_then(|edge| {
                                gpui_flow::edges::compute_edge_label_position(state, edge)
                            });
                    if let Some((x, y)) = position {
                        let viewport = state.viewport;
                        let mid = viewport.screen_to_flow(x, y - crate::flow_space::BEND_OFFSET_PX);
                        state.add_edge_waypoint(&edge_id, mid);
                    }
                });
            }
            (RadialContext::Edge(edge_id), "reverse-edge") => {
                let edge_id = edge_id.clone();
                self.edit(cx, move |state| {
                    state.reverse_edge(&edge_id);
                });
            }
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn radial_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let radial = self.radial.as_ref()?;
        let t = flow_tokens(cx);
        let (items, title) = {
            let state = self.core.state.read(cx);
            let items = items_for_state(&radial.context, state);
            let title = match &radial.context {
                RadialContext::Canvas => "Canvas".to_owned(),
                RadialContext::Node(id) => state
                    .get_node(id)
                    .map(|node| {
                        let first = node.label.lines().next().unwrap_or_default().trim();
                        if first.is_empty() {
                            "Shape".to_owned()
                        } else {
                            first.chars().take(22).collect()
                        }
                    })
                    .unwrap_or_else(|| "Shape".to_owned()),
                RadialContext::Multi => format!(
                    "{} selected",
                    state
                        .nodes
                        .iter()
                        .filter(|node| node.selected && !node.hidden)
                        .count()
                ),
                RadialContext::Edge(id) => state
                    .edges
                    .iter()
                    .find(|edge| edge.id == *id)
                    .map(|edge| {
                        let first = edge
                            .label
                            .as_deref()
                            .unwrap_or_default()
                            .lines()
                            .next()
                            .unwrap_or_default()
                            .trim();
                        if first.is_empty() {
                            "Connection".to_owned()
                        } else {
                            first.chars().take(22).collect()
                        }
                    })
                    .unwrap_or_else(|| "Connection".to_owned()),
            };
            (items, title)
        };
        let center = radial.center;
        let active = radial.active;
        let active_item = items
            .iter()
            .find(|item| Some(item.dir) == active && !item.disabled);
        let hub_label = active_item
            .map(|item| item.label.clone())
            .unwrap_or_else(|| title);
        let accent = if active_item.is_some_and(|item| item.danger) {
            t.red
        } else {
            t.accent
        };
        let dragging = radial.dragging;
        let drag_pos = radial.drag_pos;
        let left_dead_zone = radial.left_dead_zone;
        let radial_offset = |dir: RadialDirection| -> (f32, f32) {
            let (ux, uy) = dir.unit_vector();
            (ux * 102.0, uy * 90.0)
        };
        let available_offsets: Vec<(f32, f32)> = items
            .iter()
            .filter(|item| !item.disabled)
            .map(|item| radial_offset(item.dir))
            .collect();
        let active_dir = active_item.map(|item| item.dir);
        let line_color = t.line;
        let accent_color = accent;
        let paint_layer = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let origin = bounds.origin;
                let at = |x: f32, y: f32| origin + point(px(x), px(y));
                let mut orbit = PathBuilder::stroke(px(1.0)).dash_array(&[px(3.0), px(4.0)]);
                let steps = 72;
                for index in 0..=steps {
                    let angle = index as f32 / steps as f32 * TAU;
                    let point = at(
                        center.0 + angle.cos() * 102.0,
                        center.1 + angle.sin() * 90.0,
                    );
                    if index == 0 {
                        orbit.move_to(point);
                    } else {
                        orbit.line_to(point);
                    }
                }
                if let Ok(path) = orbit.build() {
                    window.paint_path(path, line_color.opacity(0.55));
                }
                let mut spokes = PathBuilder::stroke(px(1.0));
                for (ox, oy) in &available_offsets {
                    spokes.move_to(at(center.0, center.1));
                    spokes.line_to(at(center.0 + ox * 0.72, center.1 + oy * 0.72));
                }
                if let Ok(path) = spokes.build() {
                    window.paint_path(path, line_color.opacity(0.32));
                }
                if let Some(dir) = active_dir {
                    let (ux, uy) = dir.unit_vector();
                    let (ox, oy) = radial_offset(dir);
                    let mut ray = PathBuilder::stroke(px(2.5));
                    ray.move_to(at(center.0 + ux * 22.0, center.1 + uy * 22.0));
                    ray.line_to(at(center.0 + ox * 0.78, center.1 + oy * 0.78));
                    if let Ok(path) = ray.build() {
                        window.paint_path(path, accent_color.opacity(0.92));
                    }
                    paint_dot(
                        window,
                        at(center.0 + ox * 0.78, center.1 + oy * 0.78),
                        3.5,
                        accent_color.opacity(0.95),
                    );
                }
                if let Some((dx, dy)) = drag_pos {
                    let mut vector = PathBuilder::stroke(px(1.5)).dash_array(&[px(4.0), px(3.0)]);
                    vector.move_to(at(center.0, center.1));
                    vector.line_to(at(dx, dy));
                    if let Ok(path) = vector.build() {
                        window.paint_path(
                            path,
                            accent_color.opacity(if left_dead_zone { 0.85 } else { 0.45 }),
                        );
                    }
                    paint_dot(window, at(dx, dy), 5.0, accent_color.opacity(0.18));
                    paint_dot(window, at(dx, dy), 2.5, accent_color.opacity(0.95));
                }
            },
        )
        .size_full();

        let hint = if dragging { "Flick" } else { "Esc" };
        let mut overlay = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, window, cx| {
                    s.radial = None;
                    window.focus(&s.core.flow.focus_handle(cx), cx);
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(center.0 - 122.0))
                    .top(px(center.1 - 112.0))
                    .w(px(244.0))
                    .h(px(224.0))
                    .rounded_full()
                    .border_1()
                    .border_color(t.line)
                    .bg(t.surface.opacity(0.92))
                    .shadow_lg(),
            )
            .child(div().absolute().inset_0().child(paint_layer))
            .child(
                h_flex()
                    .absolute()
                    .left(px(center.0 - 90.0))
                    .top(px(center.1 - 20.0))
                    .w(px(180.0))
                    .justify_center()
                    .child(
                        v_flex()
                            .id("radial-hub")
                            .occlude()
                            .cursor_pointer()
                            .min_w(px(68.0))
                            .max_w(px(168.0))
                            .h(px(40.0))
                            .items_center()
                            .justify_center()
                            .px_2()
                            .rounded_full()
                            .border_1()
                            .border_color(if active_item.is_some() {
                                accent
                            } else {
                                t.line
                            })
                            .bg(t.surface)
                            .shadow_md()
                            .child(
                                div()
                                    .max_w(px(150.0))
                                    .truncate()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.fg_strong)
                                    .child(hub_label),
                            )
                            .child(div().text_size(px(8.0)).text_color(t.muted).child(hint)),
                    ),
            );

        for (index, item) in items.iter().enumerate() {
            let (ox, oy) = radial_offset(item.dir);
            let is_active = radial.active == Some(item.dir);
            let danger = item.danger;
            let disabled = item.disabled;
            let accent = if danger { t.red } else { t.accent };
            let bg = if disabled {
                t.surface
            } else if is_active {
                if danger {
                    t.surface.mix_oklab(t.red, 0.80)
                } else {
                    t.surface.mix_oklab(t.accent, 0.78)
                }
            } else {
                t.surface
            };
            let border = if disabled {
                t.line.opacity(0.6)
            } else if is_active {
                accent
            } else if danger {
                t.red.opacity(0.45)
            } else {
                t.line
            };
            let ink = if disabled {
                t.muted.opacity(0.65)
            } else if is_active {
                if danger { t.red } else { t.fg_strong }
            } else if danger {
                t.red
            } else {
                t.fg
            };
            let label = item.label.clone();
            let dir = item.dir;
            let digit = item.dir.key_digit().to_string();
            let pill = h_flex()
                .id(("radial-item", index))
                .role(Role::Button)
                .aria_label(label.clone())
                .absolute()
                .left(px(center.0 + ox - 54.0))
                .top(px(center.1 + oy - 14.0))
                .w(px(108.0))
                .h(px(28.0))
                .occlude()
                .items_center()
                .gap(px(5.0))
                .px(px(6.0))
                .rounded_full()
                .border_1()
                .border_color(border)
                .bg(bg)
                .shadow_sm()
                .when(!disabled, |el| el.cursor_pointer())
                .when(disabled, |el| el.opacity(0.62))
                .when(!disabled, |el| {
                    el.hover(move |style| {
                        style
                            .bg(if danger {
                                t.red.opacity(0.12)
                            } else {
                                t.button_on
                            })
                            .border_color(accent)
                    })
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(16.0))
                        .rounded_md()
                        .bg(if is_active && !disabled {
                            t.surface
                        } else {
                            t.pane
                        })
                        .text_size(px(9.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if disabled {
                            t.muted.opacity(0.7)
                        } else if is_active {
                            accent
                        } else {
                            t.muted
                        })
                        .child(digit),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(label),
                )
                .when(!disabled, |el| {
                    el.on_mouse_move(cx.listener(move |s, _, _, cx| {
                        let changed = s.radial.as_mut().is_some_and(|radial| {
                            if radial.active != Some(dir) {
                                radial.active = Some(dir);
                                true
                            } else {
                                false
                            }
                        });
                        if changed {
                            cx.notify();
                        }
                    }))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, _, window, cx| {
                        cx.stop_propagation();
                        let Some(radial) = s.radial.as_ref() else {
                            return;
                        };
                        let context = radial.context.clone();
                        let flow_pos = radial.flow_pos;
                        let eligible = {
                            let state = s.core.state.read(cx);
                            items_for_state(&context, state)
                                .into_iter()
                                .find(|item| item.dir == dir && !item.disabled)
                        };
                        if let Some(item) = eligible {
                            let id = item.id;
                            s.radial = None;
                            s.execute_radial_action(&context, id, flow_pos, window, cx);
                        } else {
                            cx.notify();
                        }
                    }),
                );
            overlay = overlay.child(pill);
        }
        Some(overlay.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::{RadialContext, browser_catalog, items_for_state};
    use crate::spaces::architecture::card;
    use gpui_flow::{FlowPoint, FlowState};
    use serde_json::json;

    #[test]
    fn catalog_lists_all_contexts_axes_and_shortcut() {
        let catalog = browser_catalog();
        assert_eq!(catalog["deadZonePx"], json!(24.0));
        assert_eq!(catalog["radiusPx"], json!(88.0));
        assert_eq!(catalog["shortcut"], json!("Shift+R"));
        let contexts = catalog["contexts"].as_object().unwrap();
        assert_eq!(contexts.len(), 4);
        let canvas = contexts["canvas"].as_array().unwrap();
        assert_eq!(canvas.len(), 6);
        assert_eq!(
            canvas
                .iter()
                .map(|item| (
                    item["digit"].as_str().unwrap(),
                    item["id"].as_str().unwrap()
                ))
                .collect::<Vec<_>>(),
            [
                ("1", "add-rectangle"),
                ("2", "add-diamond"),
                ("3", "add-note"),
                ("4", "add-frame"),
                ("5", "fit-view"),
                ("7", "open-layout"),
            ]
        );
        assert_eq!(contexts["node"].as_array().unwrap().len(), 8);
        assert_eq!(contexts["multi"].as_array().unwrap().len(), 6);
        assert_eq!(contexts["edge"].as_array().unwrap().len(), 7);
        let delete = contexts["node"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == "delete")
            .unwrap();
        assert_eq!(delete["danger"], json!(true));
    }

    #[test]
    fn items_depend_on_node_edge_multi_and_interactive_state() {
        let mut shape = card("shape", "Check", "rectangle");
        shape.selected = true;
        let mut locked = card("locked", "Locked", "rectangle");
        locked.selected = true;
        locked.locked = true;
        let mut frame = card("frame", "Frame", "Boundary");
        frame.selected = true;
        frame.collapsed = true;
        let mut multi_a = card("a", "A", "rectangle");
        multi_a.selected = true;
        let mut multi_b = card("b", "B", "rectangle");
        multi_b.selected = true;
        multi_b.locked = true;
        let mut edge = gpui_flow::FlowEdge::new("edge", "shape", "locked");
        edge.selected = true;
        edge.waypoints = vec![FlowPoint::new(10.0, 10.0)];
        let mut state = FlowState::new(vec![shape, locked, frame, multi_a, multi_b], vec![edge]);
        state.interactive = true;

        let node_items = items_for_state(&RadialContext::Node("shape".into()), &state);
        let branch = node_items
            .iter()
            .find(|item| item.id == "branch-right")
            .unwrap();
        assert!(!branch.disabled);
        let cycle = node_items
            .iter()
            .find(|item| item.id == "cycle-shape")
            .unwrap();
        assert_eq!(cycle.label, "Next shape");

        let locked_items = items_for_state(&RadialContext::Node("locked".into()), &state);
        let unlock = locked_items
            .iter()
            .find(|item| item.id == "toggle-lock")
            .unwrap();
        assert_eq!(unlock.label, "Unlock");
        assert!(!unlock.disabled);
        assert!(
            locked_items
                .iter()
                .find(|item| item.id == "delete")
                .unwrap()
                .disabled
        );

        let frame_items = items_for_state(&RadialContext::Node("frame".into()), &state);
        let collapse = frame_items
            .iter()
            .find(|item| item.id == "toggle-collapse")
            .unwrap();
        assert_eq!(collapse.label, "Expand");

        let multi_items = items_for_state(&RadialContext::Multi, &state);
        assert!(!multi_items.is_empty());

        let edge_items = items_for_state(&RadialContext::Edge("edge".into()), &state);
        let bend = edge_items
            .iter()
            .find(|item| item.id == "toggle-bend")
            .unwrap();
        assert_eq!(bend.label, "Clear bend");
        let dashed = edge_items
            .iter()
            .find(|item| item.id == "toggle-dashed")
            .unwrap();
        assert_eq!(dashed.label, "Dashed");

        state.interactive = false;
        let canvas = items_for_state(&RadialContext::Canvas, &state);
        assert!(
            canvas
                .iter()
                .find(|item| item.id == "add-rectangle")
                .unwrap()
                .disabled
        );
        assert!(
            !canvas
                .iter()
                .find(|item| item.id == "fit-view")
                .unwrap()
                .disabled
        );
        assert!(
            !canvas
                .iter()
                .find(|item| item.id == "open-layout")
                .unwrap()
                .disabled
        );
    }
}
