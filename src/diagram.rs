//! Saved graph operations shared by transports. Coordinates are in world units.
use crate::spaces::{
    architecture::{
        CYCLE, Direction,
        brush::Appearance,
        change_shape, eraser,
        formats::{self, BASIC, Drawing, DrawingPage, card, kind},
        ink, notes, placement, recognition,
        stencils::Library,
        tools::{self, LinkDrop},
    },
    builder::document::{Document, write_file},
};
use gpui_flow::{Connection, FlowPoint, FlowState};
use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Board {
    Architecture,
    Builder,
    Mindmap,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn lock(path: &Path) -> Result<fs::File, String> {
    let file = fs::File::options()
        .create(true)
        .append(true)
        .open(path.with_extension("lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock().map_err(|_| "Document busy; retry")?;
    Ok(file)
}

pub fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() <= 24 * 1024 * 1024 => {
            fs::read(path).map(Some).map_err(|e| e.to_string())
        }
        Ok(_) => Err("Expected a regular JSON document up to 24 MiB".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub struct Diagram {
    pub board: Board,
    pub state: FlowState,
    pub assets: Library,
    pub pages: Vec<DrawingPage>,
    pub active_page: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PageAction {
    Switch {
        page_id: String,
    },
    Add {
        name: String,
        #[serde(default)]
        link_node: Option<String>,
        #[serde(default)]
        switch: bool,
    },
    Rename {
        page_id: String,
        name: String,
    },
    Reorder {
        order: Vec<String>,
    },
    Delete {
        page_id: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutPreviewProbe {
    pub preset: gpui_flow::LayoutPreset,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangePreview {
    pub node_ids: Vec<String>,
    pub action: gpui_flow::AlignAction,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GestureProbe {
    pub samples: Vec<FlowPoint>,
    pub zoom: f32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryPreviewProbe {
    pub snapshot_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
#[allow(clippy::large_enum_variant)]
pub enum HistoryAction {
    Capture {
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        created_at: Option<u64>,
    },
    Rename {
        snapshot_id: String,
        label: String,
    },
    Delete {
        snapshot_id: String,
    },
    Restore {
        snapshot_id: String,
    },
    RecoverNode {
        snapshot_id: String,
        node_id: String,
    },
    RecoverEdge {
        snapshot_id: String,
        edge_id: String,
    },
    ApplySnapshot {
        snapshot: gpui_flow::VersionSnapshot,
    },
}

#[derive(Debug, Clone)]
pub struct HistoryActionResult {
    pub scene_changed: bool,
    pub created_snapshot_id: Option<String>,
    pub recovered_nodes: Vec<String>,
    pub recovered_edges: Vec<String>,
    pub previous_snapshot: Option<gpui_flow::VersionSnapshot>,
}

fn unix_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FramePatch {
    pub padding: u16,
    pub gap: u16,
    pub title: gpui_flow::FrameTitleStyle,
    pub background: gpui_flow::FrameBackground,
    pub reflow: gpui_flow::FrameReflow,
    #[serde(default)]
    pub fill: Option<u32>,
    #[serde(default)]
    pub stroke: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameReflowRequest {
    pub id: String,
    #[serde(default)]
    pub constrain_width: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentBinding {
    pub component_id: String,
    #[serde(default)]
    pub overrides: gpui_flow::ComponentOverrides,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub revision: String,
    #[serde(default)]
    pub positions: HashMap<String, FlowPoint>,
    #[serde(default)]
    pub styles: HashMap<String, Appearance>,
    #[serde(default)]
    pub text_styles: HashMap<String, gpui_flow::TextStyle>,
    #[serde(default)]
    labels: HashMap<String, LabelEdit>,
    #[serde(default)]
    sizes: HashMap<String, [f32; 2]>,
    #[serde(default)]
    kinds: HashMap<String, String>,
    #[serde(default)]
    add_nodes: Vec<NewNode>,
    #[serde(default)]
    pub(crate) remove_nodes: HashSet<String>,
    #[serde(default)]
    pub(crate) restore_nodes: HashMap<String, usize>,
    #[serde(default)]
    add_edges: Vec<Arrow>,
    #[serde(default)]
    pub(crate) remove_edges: HashSet<String>,
    #[serde(default)]
    pub(crate) restore_edges: HashMap<String, usize>,
    #[serde(default)]
    edge_labels: HashMap<String, String>,
    #[serde(default)]
    edge_label_layouts: HashMap<String, EdgeLabelLayoutEdit>,
    #[serde(default)]
    edge_routes: HashMap<String, RouteEdit>,
    #[serde(default)]
    end_markers: HashMap<String, gpui_flow::MarkerType>,
    #[serde(default)]
    start_markers: HashMap<String, gpui_flow::MarkerType>,
    #[serde(default)]
    dashes: HashMap<String, bool>,
    #[serde(default)]
    endpoints: HashMap<String, Endpoints>,
    #[serde(default)]
    pub source_cardinalities: HashMap<String, Option<String>>,
    #[serde(default)]
    pub target_cardinalities: HashMap<String, Option<String>>,
    #[serde(default)]
    pub ports: HashMap<String, Vec<gpui_flow::HandleDef>>,
    #[serde(default)]
    pub collapsed: BTreeMap<String, bool>,
    #[serde(default)]
    pub user_hidden: BTreeMap<String, bool>,
    #[serde(default)]
    pub locked: BTreeMap<String, bool>,
    #[serde(default)]
    pub z_indices: BTreeMap<String, i32>,
    #[serde(default)]
    pub parents: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub pinned: BTreeMap<String, bool>,
    #[serde(default)]
    pub frames: HashMap<String, FramePatch>,
    #[serde(default)]
    pub reflow_frames: Vec<FrameReflowRequest>,
    #[serde(default)]
    pub layout_constraints: Option<Vec<gpui_flow::LayoutConstraint>>,
    #[serde(default)]
    pub paper: Option<gpui_flow::Paper>,
    #[serde(default)]
    pub style: Option<gpui_flow::VisualStyle>,
    #[serde(default)]
    pub design_system: Option<gpui_flow::DesignSystem>,
    #[serde(default)]
    pub tool_defaults: Option<gpui_flow::ToolDefaults>,
    #[serde(default)]
    pub semantic_roles: HashMap<String, Option<gpui_flow::SemanticRole>>,
    #[serde(default)]
    pub bookmarks: Option<Vec<gpui_flow::ViewportBookmark>>,
    #[serde(default)]
    pub expanded_trunks: Option<Vec<String>>,
    #[serde(default)]
    pub layout_preview: Option<LayoutPreviewProbe>,
    #[serde(default)]
    pub arrange_preview: Option<ArrangePreview>,
    #[serde(default)]
    pub gesture_preview: Option<GestureProbe>,
    #[serde(default)]
    pub history_preview: Option<HistoryPreviewProbe>,
    #[serde(default)]
    pub history_action: Option<HistoryAction>,
    #[serde(default)]
    pub presentation_frames: Option<Vec<gpui_flow::PresentationFrame>>,
    #[serde(default)]
    pub components: Option<Vec<gpui_flow::ComponentDef>>,
    #[serde(default)]
    pub component_bindings: HashMap<String, Option<ComponentBinding>>,
    #[serde(default)]
    pub generate_presentation: Option<bool>,
    #[serde(default)]
    pub link_pages: HashMap<String, Option<String>>,
    #[serde(default)]
    pub page_action: Option<PageAction>,
    pub focus_edge: Option<String>,
    pub pick_edge: Option<EdgePick>,
    #[serde(default)]
    pub drag_label: Option<LabelDragProbe>,
    pub probe: Option<Probe>,
    pub(crate) insert: Option<crate::spaces::architecture::insertion::Probe>,
    pub(crate) recognize: Option<PencilProbe>,
    pub(crate) erase: Option<EraseProbe>,
}

impl Layout {
    pub(crate) fn has_preview_probe(&self) -> bool {
        self.layout_preview.is_some()
            || self.arrange_preview.is_some()
            || self.gesture_preview.is_some()
            || self.history_preview.is_some()
            || self.generate_presentation == Some(true)
    }

    pub(crate) fn has_edits(&self) -> bool {
        !self.positions.is_empty()
            || !self.styles.is_empty()
            || !self.text_styles.is_empty()
            || !self.labels.is_empty()
            || !self.sizes.is_empty()
            || !self.kinds.is_empty()
            || !self.add_nodes.is_empty()
            || !self.remove_nodes.is_empty()
            || !self.restore_nodes.is_empty()
            || !self.add_edges.is_empty()
            || !self.remove_edges.is_empty()
            || !self.restore_edges.is_empty()
            || !self.edge_labels.is_empty()
            || !self.edge_label_layouts.is_empty()
            || !self.edge_routes.is_empty()
            || !self.end_markers.is_empty()
            || !self.start_markers.is_empty()
            || !self.dashes.is_empty()
            || !self.endpoints.is_empty()
            || !self.source_cardinalities.is_empty()
            || !self.target_cardinalities.is_empty()
            || !self.ports.is_empty()
            || !self.collapsed.is_empty()
            || !self.user_hidden.is_empty()
            || !self.locked.is_empty()
            || !self.z_indices.is_empty()
            || !self.parents.is_empty()
            || !self.pinned.is_empty()
            || !self.frames.is_empty()
            || !self.reflow_frames.is_empty()
            || self.layout_constraints.is_some()
            || self.paper.is_some()
            || self.style.is_some()
            || self.design_system.is_some()
            || self.tool_defaults.is_some()
            || !self.semantic_roles.is_empty()
            || self.bookmarks.is_some()
            || self.expanded_trunks.is_some()
            || self.has_preview_probe()
            || self.history_action.is_some()
            || self.presentation_frames.is_some()
            || self.components.is_some()
            || !self.component_bindings.is_empty()
            || !self.link_pages.is_empty()
            || self.page_action.is_some()
            || self.focus_edge.is_some()
            || self.pick_edge.is_some()
            || self.drag_label.is_some()
            || self.probe.is_some()
            || self.insert.is_some()
            || self.recognize.is_some()
            || self.erase.is_some()
    }

    pub(crate) fn has_invalid_stroke_pressures(&self) -> bool {
        self.add_nodes.iter().any(|draft| {
            if draft.pressures.is_some() && (draft.kind != "pencil" || draft.ink.is_some()) {
                return true;
            }
            if let Some(pressures) = &draft.pressures
                && let Some(samples) = &draft.samples
                && (pressures.len() != samples.len()
                    || pressures
                        .iter()
                        .any(|&p| !p.is_finite() || !(0.0..=1.0).contains(&p)))
            {
                return true;
            }
            draft.ink.as_ref().is_some_and(|saved| {
                !gpui_flow::is_valid_stroke_pressures(&saved.points, &saved.pressures)
            })
        })
    }

    pub(crate) fn edits_component_node(&self, state: &FlowState) -> bool {
        self.labels
            .keys()
            .chain(self.styles.keys())
            .chain(self.text_styles.keys())
            .chain(self.frames.keys())
            .chain(self.sizes.keys())
            .any(|id| {
                state
                    .nodes
                    .iter()
                    .any(|node| node.id.as_ref() == id && node.component_id.is_some())
            })
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EraseProbe {
    samples: Vec<FlowPoint>,
    zoom: f32,
    whole: bool,
}

pub(crate) struct Sweep {
    pub cuts: Vec<(String, Vec<gpui_flow::FlowNode>)>,
    pub links: HashSet<gpui_flow::EdgeId>,
}

impl EraseProbe {
    pub(crate) fn preview(self, state: &FlowState) -> Result<Sweep, String> {
        if !self.zoom.is_finite()
            || self.zoom <= 0.
            || self.zoom > 5.
            || self.samples.len() > ink::MAX_POINTS
            || !self.samples.iter().copied().all(valid_position)
        {
            return Err("Invalid eraser sweep".into());
        }
        let radius = eraser::RADIUS / self.zoom;
        let brush =
            eraser::sweep(&self.samples, radius, 16384).ok_or("Empty or oversized eraser sweep")?;
        let mut changes = Vec::new();
        let mut count = state.nodes.len();
        for n in &state.nodes {
            if !ink::editable(n)
                || !n.deletable
                || n.parent_id.is_some()
                || !browser_node(&n.id, kind(n))
                || state
                    .edges
                    .iter()
                    .any(|e| e.source == n.id || e.target == n.id)
                || state
                    .nodes
                    .iter()
                    .any(|other| other.parent_id.as_ref() == Some(&n.id))
            {
                continue;
            }
            if let Some(parts) = eraser::pieces(state, n, &brush, radius, self.whole) {
                count = count - 1 + parts.len();
                if count > 2000
                    || parts
                        .iter()
                        .any(|p| p.stroke_points.len() > ink::MAX_POINTS)
                {
                    return Err("Too many stroke fragments".into());
                }
                changes.push((n.id.to_string(), parts));
            }
        }
        Ok(Sweep {
            cuts: changes,
            links: eraser::hit_links(state, &brush, radius),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PencilProbe {
    samples: Vec<FlowPoint>,
    zoom: f32,
}

impl PencilProbe {
    pub(crate) fn preview(self) -> Result<Value, String> {
        if !self.zoom.is_finite()
            || self.zoom <= 0.
            || !(2..=ink::MAX_POINTS).contains(&self.samples.len())
            || !self.samples.iter().copied().all(valid_position)
        {
            return Err("Invalid pencil preview".into());
        }
        let shape = recognition::recognize(&self.samples, self.zoom)
            .map(|(kind, p, w, h)| json!({"kind":kind,"x":p.x,"y":p.y,"width":w,"height":h}));
        Ok(json!({"shape":shape}))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteEdit {
    edge_type: gpui_flow::EdgeType,
    waypoints: Vec<FlowPoint>,
}

impl RouteEdit {
    fn valid(&self) -> bool {
        use gpui_flow::EdgeType::*;
        let distance = |v: f32| (0.0..=1e6).contains(&v);
        self.waypoints.iter().all(|&p| valid_position(p))
            && match self.edge_type {
                Straight | SimpleBezier => true,
                Step { offset } => distance(offset),
                SmoothStep {
                    offset,
                    border_radius,
                } => distance(offset) && distance(border_radius),
                Bezier { curvature } => (0.0..=100.).contains(&curvature),
            }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgePick {
    point: FlowPoint,
    zoom: f32,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EdgeLabelLayoutEdit {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub placement: Option<gpui_flow::EdgeLabelPlacement>,
    #[serde(default)]
    pub extra_labels: Vec<gpui_flow::EdgeLabel>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LabelDragProbe {
    pub edge: String,
    pub target: String, // "primary" or extra label id
    pub point: FlowPoint,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arrow {
    id: String,
    source: String,
    target: String,
    #[serde(default)]
    source_handle: Option<String>,
    #[serde(default)]
    target_handle: Option<String>,
    #[serde(default)]
    source_cardinality: Option<String>,
    #[serde(default)]
    target_cardinality: Option<String>,
    direction: Option<Direction>,
    inherit: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Probe {
    source: Option<String>,
    #[serde(default)]
    pub source_handle: Option<String>,
    start: Option<FlowPoint>,
    point: FlowPoint,
    zoom: f32,
    tool: Option<String>,
    #[serde(default)]
    shift: bool,
    reconnect: Option<Reconnect>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reconnect {
    id: String,
    end: End,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
enum End {
    Source,
    Target,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoints {
    source: String,
    target: String,
    #[serde(default)]
    source_handle: Option<String>,
    #[serde(default)]
    target_handle: Option<String>,
}

pub(crate) fn reconnectable(e: &gpui_flow::FlowEdge) -> bool {
    e.selectable && !e.hidden && !e.temporary
}

fn connection(edge: &gpui_flow::FlowEdge) -> Connection {
    Connection {
        source: edge.source.clone(),
        target: edge.target.clone(),
        source_handle: edge.source_handle.clone(),
        target_handle: edge.target_handle.clone(),
    }
}

fn nearest_named_port(
    state: &FlowState,
    point: FlowPoint,
    zoom: f32,
    desired_type: gpui_flow::HandleType,
    ignore_node: Option<&str>,
) -> Option<(SharedString, SharedString, FlowPoint)> {
    let radius = 22.0 / zoom.max(0.25);
    let mut best: Option<(f32, SharedString, SharedString, FlowPoint)> = None;
    for node in &state.nodes {
        if node.hidden
            || node.user_hidden
            || node.locked
            || kind(node) == "Boundary"
            || ignore_node.is_some_and(|id| id == node.id.as_ref())
        {
            continue;
        }
        for (index, handle) in node.handles.iter().enumerate() {
            let Some(id) = handle.id.as_ref() else {
                continue;
            };
            if !handle.is_connectable || handle.handle_type != desired_type {
                continue;
            }
            let Some(position) = gpui_flow::node_handle_world_position(node, index) else {
                continue;
            };
            let distance = (position.x - point.x).hypot(position.y - point.y);
            if distance <= radius
                && best
                    .as_ref()
                    .is_none_or(|(closest, ..)| distance < *closest)
            {
                best = Some((distance, node.id.clone(), id.clone(), position));
            }
        }
    }
    best.map(|(_, node, handle, position)| (node, handle, position))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewNode {
    id: String,
    kind: String,
    samples: Option<Vec<FlowPoint>>,
    #[serde(default)]
    pub pressures: Option<Vec<f32>>,
    ink: Option<SavedInk>,
    appearance: Option<Appearance>,
    position: FlowPoint,
    #[serde(default)]
    size: Option<[f32; 2]>,
    text: String,
    sketch: bool,
    #[serde(default)]
    wrap: bool,
    #[serde(default)]
    pub frame: Option<FramePatch>,
    #[serde(default)]
    pub component_id: Option<String>,
    #[serde(default)]
    pub component_overrides: gpui_flow::ComponentOverrides,
    #[serde(default)]
    pub semantic_role: Option<gpui_flow::SemanticRole>,
    #[serde(default)]
    pub stroke_color: Option<u32>,
    #[serde(default)]
    pub stroke_width: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedInk {
    points: Vec<FlowPoint>,
    #[serde(default)]
    pub pressures: Vec<f32>,
    stroke: Option<u32>,
    z: i32,
    index: usize,
    selected: bool,
}

fn valid_browser_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && !id.chars().any(char::is_control)
}

fn browser_node(id: &str, kind: &str) -> bool {
    if ink::is_stroke(kind) {
        return id.starts_with("ink-") || id.starts_with("stroke-");
    }
    if kind == "text" {
        return id.starts_with("note-");
    }
    if kind == "Boundary" {
        return id.starts_with("frame-") && valid_browser_id(id);
    }
    id.starts_with("web-") && valid_browser_id(id) && valid_browser_kind(kind)
}

fn valid_browser_kind(kind: &str) -> bool {
    !kind.is_empty()
        && kind.len() <= 80
        && !kind.chars().any(char::is_control)
        && !ink::is_stroke(kind)
        && kind != "text"
        && kind != "Boundary"
}

fn valid_text(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

fn handle_exists(state: &FlowState, node_id: &str, handle: &Option<SharedString>) -> bool {
    state.nodes.iter().any(|node| {
        node.id.as_ref() == node_id
            && handle.as_ref().is_none_or(|id| {
                node.handles
                    .iter()
                    .any(|candidate| candidate.id.as_ref() == Some(id))
            })
    })
}

fn normalize_cardinality(value: Option<String>) -> Result<Option<SharedString>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !gpui_flow::is_valid_cardinality(trimmed) {
        return Err("Invalid connector cardinality".into());
    }
    Ok(Some(trimmed.to_owned().into()))
}

fn valid_size(size: [f32; 2]) -> bool {
    size.iter().all(|v| (1.0..=1e6).contains(v))
}

fn valid_position(point: FlowPoint) -> bool {
    (-1e6..=1e6).contains(&point.x) && (-1e6..=1e6).contains(&point.y)
}

fn validate_components(list: &[gpui_flow::ComponentDef]) -> Result<(), String> {
    if list.len() > gpui_flow::MAX_COMPONENTS {
        return Err(format!(
            "At most {} components are allowed",
            gpui_flow::MAX_COMPONENTS
        ));
    }
    let mut ids = HashSet::new();
    for def in list {
        if !def.is_valid() {
            return Err("Component definition is invalid".into());
        }
        if !ids.insert(def.id.as_str()) {
            return Err("Component IDs must be unique".into());
        }
    }
    Ok(())
}

fn validate_component_bindings(
    nodes: &[gpui_flow::FlowNode],
    components: &[gpui_flow::ComponentDef],
    bindings: &HashMap<String, Option<ComponentBinding>>,
    locked_overrides: &BTreeMap<String, bool>,
) -> Result<(), String> {
    for (id, binding) in bindings {
        let Some(node) = nodes.iter().find(|node| node.id.as_ref() == id.as_str()) else {
            return Err("Cannot update component binding on missing node".into());
        };
        let locked = locked_overrides.get(id).copied().unwrap_or(node.locked);
        if locked {
            return Err("Cannot update component binding on locked node".into());
        }
        if let Some(binding) = binding
            && (!gpui_flow::is_valid_component_id(&binding.component_id)
                || !components.iter().any(|def| def.id == binding.component_id))
        {
            return Err("Unknown component for binding".into());
        }
    }
    Ok(())
}

fn apply_component_list(state: &mut FlowState, components: Vec<gpui_flow::ComponentDef>) {
    state.set_components(components);
    let ids: HashSet<String> = state.components.iter().map(|def| def.id.clone()).collect();
    for node in &mut state.nodes {
        if let Some(component_id) = node.component_id.as_deref()
            && !ids.contains(component_id)
        {
            node.component_id = None;
            node.component_overrides.clear();
        }
    }
}

fn apply_component_bindings(
    state: &mut FlowState,
    bindings: HashMap<String, Option<ComponentBinding>>,
) -> Vec<usize> {
    let mut changed = Vec::new();
    for (id, binding) in bindings {
        let Some(index) = state.nodes.iter().position(|node| node.id.as_ref() == id) else {
            continue;
        };
        let node = &mut state.nodes[index];
        if let Some(binding) = binding {
            node.component_id = Some(binding.component_id.into());
            node.component_overrides = binding.overrides;
        } else {
            node.component_id = None;
            node.component_overrides.clear();
        }
        changed.push(index);
    }
    changed
}

fn validate_bookmarks(list: &[gpui_flow::ViewportBookmark]) -> Result<(), String> {
    if list.len() > gpui_flow::MAX_BOOKMARKS {
        return Err(format!(
            "At most {} viewport bookmarks are allowed",
            gpui_flow::MAX_BOOKMARKS
        ));
    }
    let mut ids = HashSet::new();
    for bookmark in list {
        if !bookmark.is_valid() {
            return Err("Viewport bookmark has an invalid name, ID or viewport".into());
        }
        if !ids.insert(bookmark.id.as_str()) {
            return Err("Viewport bookmark IDs must be unique".into());
        }
    }
    Ok(())
}

fn validate_trunks(list: &[String]) -> Result<(), String> {
    if list.len() > gpui_flow::MAX_EXPANDED_TRUNKS {
        return Err(format!(
            "At most {} expanded trunks are allowed",
            gpui_flow::MAX_EXPANDED_TRUNKS
        ));
    }
    let mut ids = HashSet::new();
    for id in list {
        if !gpui_flow::is_valid_trunk_id(id) {
            return Err("Shared trunk ID is invalid".into());
        }
        if !ids.insert(id.as_str()) {
            return Err("Shared trunk IDs must be unique".into());
        }
    }
    Ok(())
}

fn frame_style_from_patch(patch: &FramePatch) -> gpui_flow::FrameStyle {
    gpui_flow::FrameStyle {
        padding: patch.padding,
        gap: patch.gap,
        title: patch.title,
        background: patch.background,
        reflow: patch.reflow,
    }
}

fn validate_frame_patch(patch: &FramePatch) -> Result<gpui_flow::FrameStyle, String> {
    let style = frame_style_from_patch(patch);
    if patch.padding > gpui_flow::MAX_FRAME_PADDING {
        return Err(format!(
            "Frame padding must be at most {}",
            gpui_flow::MAX_FRAME_PADDING
        ));
    }
    if !(gpui_flow::MIN_FRAME_GAP..=gpui_flow::MAX_FRAME_GAP).contains(&patch.gap) {
        return Err(format!(
            "Frame gap must be between {} and {}",
            gpui_flow::MIN_FRAME_GAP,
            gpui_flow::MAX_FRAME_GAP
        ));
    }
    if patch.fill.is_some_and(|color| color > 0xffffff)
        || patch.stroke.is_some_and(|color| color > 0xffffff)
    {
        return Err("Invalid frame colour".into());
    }
    Ok(style)
}

pub fn trunks_json(state: &gpui_flow::FlowState) -> Vec<Value> {
    gpui_flow::edges::detect_trunks(state)
        .into_iter()
        .map(|trunk| {
            let count = trunk.edge_ids.len();
            json!({
                "id": trunk.id,
                "edgeIds": trunk.edge_ids,
                "expanded": trunk.expanded,
                "count": count,
                "badge": {"x": trunk.badge_center.x, "y": trunk.badge_center.y},
                "bidirectional": trunk.bidirectional,
            })
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LabelEdit {
    text: String,
}

fn apply_visual_style(state: &mut FlowState, style: gpui_flow::VisualStyle) {
    state.style = style;
    for node in &mut state.nodes {
        node.sketch = false;
        if kind(node) == "text" {
            notes::grow_for(node, style);
        }
    }
    for edge in &mut state.edges {
        edge.sketch = false;
    }
}

impl Diagram {
    pub fn trunks_json(state: &gpui_flow::FlowState) -> Vec<Value> {
        trunks_json(state)
    }

    pub fn load(board: Board, path: &Path) -> Result<Self, String> {
        let bytes = read(path)?.ok_or("Document not found")?;
        Self::decode(board, &bytes)
    }

    pub fn decode(board: Board, bytes: &[u8]) -> Result<Self, String> {
        let (doc, assets, pages, active_page) = match board {
            Board::Architecture => {
                let decoded = Drawing::decode_full(bytes)?;
                (
                    decoded.graph,
                    decoded.assets,
                    decoded.pages,
                    decoded.active_page,
                )
            }
            Board::Builder | Board::Mindmap => (
                Document::decode(bytes)?,
                Library::new(),
                Vec::new(),
                formats::DEFAULT_PAGE_ID.to_owned(),
            ),
        };
        let presentation_frames = doc.presentation_frames;
        let components = doc.components;
        let design_system = doc.design_system;
        let tool_defaults = doc.tool_defaults;
        let versions = doc.versions;
        let mut state = FlowState::new(doc.nodes, doc.edges);
        state.sync_boundary_collapse();
        state.viewport = doc.viewport;
        state.paper = doc.paper.unwrap_or_default();
        state.style = doc.style;
        state.design_system = design_system;
        state.tool_defaults = tool_defaults;
        state.bookmarks = doc.bookmarks;
        state.set_expanded_trunks(doc.expanded_trunks);
        state.set_layout_constraints(doc.layout_constraints);
        state.presentation_frames = presentation_frames;
        state.set_components(components);
        state.set_version_snapshots(versions);
        Ok(Self {
            board,
            state,
            assets,
            pages,
            active_page,
            revision: digest(bytes),
        })
    }

    pub fn describe(&self, name: &str) -> Value {
        let mut artwork = serde_json::Map::new();
        let mut nodes = Vec::with_capacity(self.state.nodes.len());
        for n in &self.state.nodes {
            let (width, height) = n.dimensions();
            let mut node = json!({
                "id":n.id,"label":n.label,"kind":n.node_type,"parent":n.parent_id,
                "x":n.position.x,"y":n.position.y,"width":width,"height":height,
                "z":n.z_index,"hidden":n.hidden,"draggable":n.draggable,"connectable":n.connectable,
                "fill":n.fill_color,"stroke":n.stroke_color,"sketch":n.sketch,
                "shape_style":n.shape_style,
                "frame_style":n.frame_style,
                "user_hidden":n.user_hidden,"locked":n.locked,"pinned":n.pinned,
                "shape":n.shape,"handles":n.handles,"stroke_points":n.stroke_points,
                "link_page":n.link_page,
                "semantic_role":n.semantic_role,
                "component_id":n.component_id,"component_overrides":n.component_overrides
            });
            if let Some(key) = n.node_type.as_deref()
                && let Some(icon) = self.assets.get(key)
            {
                artwork
                    .entry(key)
                    .or_insert_with(|| json!(icon.asset.data_uri()));
                node["asset"] = json!(key);
                node["kind"] = json!(format!("{}:{}", icon.asset.family, icon.asset.name));
            }
            nodes.push(node);
        }
        let pages: Vec<Value> = self
            .pages
            .iter()
            .map(|page| {
                let node_count = if page.id == self.active_page {
                    self.state.nodes.len()
                } else {
                    page.graph.nodes.len()
                };
                json!({"id":page.id,"name":page.name,"nodeCount":node_count})
            })
            .collect();
        json!({"name":name,"board":self.board,"revision":self.revision,"nodes":nodes,
            "edges":self.state.edges,"assets":artwork,"viewport":self.state.viewport,
            "paper":self.state.paper,"style":self.state.active_visual_style().id(),
            "design_system":self.state.design_system,
            "tool_defaults":self.state.tool_defaults,
            "bookmarks":self.state.bookmarks,
            "expanded_trunks":self.state.expanded_trunks,
            "layout_constraints":self.state.layout_constraints,
            "presentation_frames":self.state.presentation_frames,
            "components":self.state.components,
            "pages":pages,"active_page":self.active_page,
            "trunks":Self::trunks_json(&self.state),
            "versions":crate::web::scene::versions_json(self),
            "collaborators":self.state.collaborators})
    }

    pub fn preview_arrow(&mut self, probe: Probe) -> Result<Value, String> {
        if self.board != Board::Architecture
            || !valid_position(probe.point)
            || !probe.zoom.is_finite()
            || probe.zoom <= 0.
        {
            return Err("Invalid connection preview".into());
        }
        let s = &mut self.state;
        if let Some(reconnect) = probe.reconnect {
            if probe.source.is_none()
                || probe.start.is_some()
                || probe.tool.is_some()
                || probe.shift
            {
                return Err("Invalid connection preview".into());
            }
            let index = s
                .edges
                .iter()
                .position(|e| e.id.as_ref() == reconnect.id && reconnectable(e))
                .ok_or("Unknown connector")?;
            let edge = &s.edges[index];
            let fixed_node = match reconnect.end {
                End::Source => edge.target.clone(),
                End::Target => edge.source.clone(),
            };
            let desired_type = match reconnect.end {
                End::Source => gpui_flow::HandleType::Source,
                End::Target => gpui_flow::HandleType::Target,
            };
            let mut candidate = connection(edge);
            if let Some((node_id, port_id, position)) = nearest_named_port(
                s,
                probe.point,
                probe.zoom,
                desired_type,
                Some(fixed_node.as_str()),
            ) {
                match reconnect.end {
                    End::Source => {
                        candidate.source = node_id.clone();
                        candidate.source_handle = Some(port_id.clone());
                    }
                    End::Target => {
                        candidate.target = node_id.clone();
                        candidate.target_handle = Some(port_id.clone());
                    }
                }
                if !s.is_valid_reconnection(&candidate, Some(&s.edges[index].id)) {
                    return Ok(json!({"state":"blocked"}));
                }
                let edge = &mut s.edges[index];
                edge.source = candidate.source;
                edge.target = candidate.target;
                edge.source_handle = candidate.source_handle;
                edge.target_handle = candidate.target_handle;
                if edge.source_handle.is_some() || edge.target_handle.is_some() {
                    edge.floating = false;
                }
                return Ok(json!({
                    "state": "attached",
                    "target": node_id,
                    "handle": port_id,
                    "handleType": desired_type,
                    "point": [position.x, position.y],
                }));
            }
            let Some(node) = tools::snap_node(s, probe.point, probe.zoom) else {
                return Ok(json!({"state":"loose"}));
            };
            let current_end = match reconnect.end {
                End::Source => candidate.source.clone(),
                End::Target => candidate.target.clone(),
            };
            if current_end == node {
                return Ok(json!({"state":"blocked"}));
            }
            match reconnect.end {
                End::Source => {
                    candidate.source = node.clone();
                    candidate.source_handle = None;
                }
                End::Target => {
                    candidate.target = node.clone();
                    candidate.target_handle = None;
                }
            }
            if !s.is_valid_reconnection(&candidate, Some(&s.edges[index].id)) {
                return Ok(json!({"state":"blocked"}));
            }
            let edge = &mut s.edges[index];
            edge.source = candidate.source;
            edge.target = candidate.target;
            edge.source_handle = candidate.source_handle;
            edge.target_handle = candidate.target_handle;
            if edge.source_handle.is_some() || edge.target_handle.is_some() {
                edge.floating = false;
            }
            return Ok(json!({"state":"attached","target":node,"handle":null}));
        }
        if let Some(source) = probe.source {
            if probe.start.is_some() || probe.tool.is_some() || probe.shift {
                return Err("Invalid connection preview".into());
            }
            let source_id: SharedString = source.clone().into();
            let source_handle = if let Some(id) = probe.source_handle.as_deref() {
                let Some(node) = s.get_node(&source_id) else {
                    return Err("Invalid connection preview".into());
                };
                if !node
                    .handles
                    .iter()
                    .any(|handle| handle.id.as_deref() == Some(id))
                {
                    return Err("Invalid connection preview".into());
                }
                Some(SharedString::from(id))
            } else {
                None
            };
            if let Some((node_id, port_id, position)) = nearest_named_port(
                s,
                probe.point,
                probe.zoom,
                gpui_flow::HandleType::Target,
                Some(source.as_str()),
            ) {
                let c = Connection {
                    source: source_id,
                    target: node_id.clone(),
                    source_handle,
                    target_handle: Some(port_id.clone()),
                };
                if s.edges.len() >= 5000 || !s.is_valid_connection(&c) {
                    return Ok(json!({"state":"blocked"}));
                }
                let id = s.unique_id("preview");
                tools::append_link(s, &c, id, true);
                return Ok(json!({
                    "state": "attached",
                    "target": node_id,
                    "handle": port_id,
                    "handleType": "Target",
                    "point": [position.x, position.y],
                }));
            }
            let Some(node) = tools::snap_node(s, probe.point, probe.zoom) else {
                return Ok(json!({"state":"loose"}));
            };
            let c = Connection {
                source: source_id,
                target: node,
                source_handle,
                target_handle: None,
            };
            if s.edges.len() >= 5000 || !s.is_valid_connection(&c) {
                return Ok(json!({"state":"blocked"}));
            }
            let id = s.unique_id("preview");
            tools::append_link(s, &c, id, true);
            return Ok(json!({"state":"attached","target":c.target,"handle":null}));
        }
        let Some(start) = probe.start else {
            return Err("Invalid connection preview".into());
        };
        let Some(tool) = probe.tool.as_deref() else {
            return Err("Invalid connection preview".into());
        };
        if !matches!(tool, "arrow" | "line") || !valid_position(start) {
            return Err("Invalid connection preview".into());
        }
        let end = tools::constrained(start, probe.point, tool, probe.shift);
        match tools::link_drop_at_zoom(s, start, end, probe.zoom) {
            LinkDrop::Loose => {
                if (end.x - start.x).hypot(end.y - start.y) < 2. {
                    Ok(json!({"state":"short","end":end}))
                } else {
                    Ok(json!({"state":"loose","end":end}))
                }
            }
            LinkDrop::Attached(c) if s.edges.len() < 5000 => {
                let id = s.unique_id("preview");
                tools::append_link(s, &c, id, tool == "arrow");
                Ok(json!({"state":"attached","source":c.source,"target":c.target,"end":end}))
            }
            _ => Ok(json!({"state":"blocked","end":end})),
        }
    }

    pub fn pick_edge(&self, pick: EdgePick) -> Result<Value, String> {
        use gpui_flow::edges::{compute_edge_label_position, hit_test_edges, layout_edge_labels};
        if self.board != Board::Architecture
            || !valid_position(pick.point)
            || !(0.02..=5.).contains(&pick.zoom)
        {
            return Err("Invalid connector pick".into());
        }
        let s = &self.state;
        let (x, y) = s.viewport.flow_to_screen(pick.point);
        let scale = s.viewport.zoom;
        let placed = layout_edge_labels(s);
        for label in placed.iter().rev() {
            if !s
                .edges
                .iter()
                .any(|e| e.id == label.edge_id && e.selectable && !e.hidden && !e.temporary)
            {
                continue;
            }
            let (cx, cy) = s.viewport.flow_to_screen(label.center);
            if (x - cx).abs() <= scale * label.size.0 * 0.5
                && (y - cy).abs() <= scale * label.size.1 * 0.5
            {
                let label_target = match &label.target {
                    gpui_flow::EdgeLabelTarget::Primary => "primary".to_owned(),
                    gpui_flow::EdgeLabelTarget::Extra(id) => id.to_string(),
                };
                return Ok(json!({
                    "id": label.edge_id,
                    "center": label.center,
                    "labelTarget": label_target,
                }));
            }
        }
        let hit = hit_test_edges(s, x, y, 8. * scale / pick.zoom);
        let Some(edge_id) = hit else {
            return Ok(Value::Null);
        };
        let Some(edge) = s
            .edges
            .iter()
            .find(|e| e.id == edge_id && e.selectable && !e.hidden && !e.temporary)
        else {
            return Ok(Value::Null);
        };
        let Some((cx, cy)) = compute_edge_label_position(s, edge) else {
            return Ok(Value::Null);
        };
        let center = s.viewport.screen_to_flow(cx, cy);
        Ok(json!({"id": edge.id, "center": center, "labelTarget": null}))
    }

    pub fn preview_label_drag(&mut self, probe: LabelDragProbe) -> Result<Value, String> {
        if self.board != Board::Architecture || !valid_position(probe.point) {
            return Err("Invalid connector label drag".into());
        }
        let index = self
            .state
            .edges
            .iter()
            .position(|e| {
                e.id.as_ref() == probe.edge.as_str() && e.selectable && !e.hidden && !e.temporary
            })
            .ok_or("Unknown connector")?;
        let target = if probe.target == "primary" {
            if self.state.edges[index].label.is_none() {
                return Err("Unknown connector label".into());
            }
            gpui_flow::EdgeLabelTarget::Primary
        } else {
            if !self.state.edges[index]
                .extra_labels
                .iter()
                .any(|label| label.id.as_ref() == probe.target.as_str())
            {
                return Err("Unknown connector label".into());
            }
            gpui_flow::EdgeLabelTarget::Extra(probe.target.clone().into())
        };
        let placement = gpui_flow::edges::project_point_to_edge(
            &self.state,
            &self.state.edges[index],
            probe.point,
        )
        .ok_or("Connector has no route")?;
        let edge = &mut self.state.edges[index];
        match &target {
            gpui_flow::EdgeLabelTarget::Primary => edge.label_placement = Some(placement),
            gpui_flow::EdgeLabelTarget::Extra(id) => {
                if let Some(extra) = edge.extra_labels.iter_mut().find(|label| &label.id == id) {
                    extra.t = placement.t;
                    extra.offset_x = placement.offset_x;
                    extra.offset_y = placement.offset_y;
                }
            }
        }
        let placed = gpui_flow::edges::layout_edge_labels(&self.state);
        let center = placed
            .iter()
            .find(|label| label.edge_id.as_ref() == probe.edge.as_str() && label.target == target)
            .map(|label| label.center)
            .ok_or("Connector label could not be placed")?;
        Ok(json!({
            "edge": probe.edge,
            "target": probe.target,
            "placement": placement,
            "x": center.x,
            "y": center.y,
        }))
    }

    pub fn apply_layout(&mut self, mut layout: Layout) -> Result<Vec<usize>, String> {
        let paper = layout.paper.take();
        let style = layout.style.take();
        let design_system = layout.design_system.take();
        let tool_defaults = layout.tool_defaults.take();
        let semantic_roles = std::mem::take(&mut layout.semantic_roles);
        let has_design_edits = design_system.is_some() || !semantic_roles.is_empty();
        let bookmarks = layout.bookmarks.take();
        let expanded_trunks = layout.expanded_trunks.take();
        let presentation_frames = layout.presentation_frames.take();
        let generate_presentation = layout.generate_presentation.take();
        let link_pages = std::mem::take(&mut layout.link_pages);
        let has_link_pages = !link_pages.is_empty();
        let collapsed = std::mem::take(&mut layout.collapsed);
        let user_hidden = std::mem::take(&mut layout.user_hidden);
        let locked = std::mem::take(&mut layout.locked);
        let z_indices = std::mem::take(&mut layout.z_indices);
        let parents = std::mem::take(&mut layout.parents);
        let pinned = std::mem::take(&mut layout.pinned);
        let frames = std::mem::take(&mut layout.frames);
        let reflow_frames = std::mem::take(&mut layout.reflow_frames);
        let frame_positions = layout.positions.clone();
        let frame_sizes = layout.sizes.clone();
        let layout_constraints = layout.layout_constraints.take();
        let components = layout.components.take();
        let component_bindings = std::mem::take(&mut layout.component_bindings);
        let has_components = components.is_some() || !component_bindings.is_empty();
        let removed_ids = layout.remove_nodes.clone();
        let has_pin_edits = !pinned.is_empty() || layout_constraints.is_some();
        let has_layers = !user_hidden.is_empty()
            || !locked.is_empty()
            || !z_indices.is_empty()
            || !parents.is_empty();
        if paper.is_some() && self.board != Board::Architecture {
            return Err("Paper settings require a Draw document".into());
        }
        if style.is_some() && self.board != Board::Architecture {
            return Err("Visual style requires a Draw document".into());
        }
        if has_design_edits && self.board != Board::Architecture {
            return Err("Design systems require a Draw document".into());
        }
        if let Some(ref next) = design_system
            && !next.is_valid()
        {
            return Err("Invalid design system".into());
        }
        if tool_defaults.is_some() && self.board != Board::Architecture {
            return Err("Tool defaults require a Draw document".into());
        }
        if let Some(ref next) = tool_defaults
            && !next.is_valid()
        {
            return Err("Invalid tool defaults".into());
        }
        if semantic_roles
            .keys()
            .any(|id| layout.remove_nodes.contains(id))
        {
            return Err("Unknown node for semantic role".into());
        }
        let added_kinds: HashMap<&str, &str> = layout
            .add_nodes
            .iter()
            .map(|draft| (draft.id.as_str(), draft.kind.as_str()))
            .collect();
        validate_semantic_roles(&self.state.nodes, &added_kinds, &semantic_roles, &locked)?;
        if let Some(ref list) = bookmarks {
            if self.board != Board::Architecture {
                return Err("Viewport bookmarks require a Draw document".into());
            }
            validate_bookmarks(list)?;
        }
        if let Some(ref list) = expanded_trunks {
            if self.board != Board::Architecture {
                return Err("Expanded trunks require a Draw document".into());
            }
            validate_trunks(list)?;
        }
        if !collapsed.is_empty() && self.board != Board::Architecture {
            return Err("Boundary collapse requires a Draw document".into());
        }
        if has_layers && self.board != Board::Architecture {
            return Err("Layer edits require a Draw document".into());
        }
        if !pinned.is_empty() && self.board != Board::Architecture {
            return Err("Layout pins require a Draw document".into());
        }
        if (!frames.is_empty() || !reflow_frames.is_empty()) && self.board != Board::Architecture {
            return Err("Frame edits require a Draw document".into());
        }
        if layout_constraints.is_some() && self.board != Board::Architecture {
            return Err("Layout constraints require a Draw document".into());
        }
        if presentation_frames.is_some() && self.board != Board::Architecture {
            return Err("Presentation frames require a Draw document".into());
        }
        if generate_presentation == Some(true) && self.board != Board::Architecture {
            return Err("Presentation generation requires a Draw document".into());
        }
        if has_link_pages && self.board != Board::Architecture {
            return Err("Linked pages require a Draw document".into());
        }
        if !layout.text_styles.is_empty() && self.board != Board::Architecture {
            return Err("Text styles require a Draw document".into());
        }
        if (!layout.edge_label_layouts.is_empty() || layout.drag_label.is_some())
            && self.board != Board::Architecture
        {
            return Err("Connector labels require a Draw document".into());
        }
        if has_components && self.board != Board::Architecture {
            return Err("Components require a Draw document".into());
        }
        if let Some(ref list) = components {
            validate_components(list)?;
        }
        let has_other_edits = !layout.add_edges.is_empty()
            || !layout.restore_edges.is_empty()
            || !layout.remove_edges.is_empty()
            || !layout.edge_labels.is_empty()
            || !layout.edge_label_layouts.is_empty()
            || !layout.edge_routes.is_empty()
            || !layout.end_markers.is_empty()
            || !layout.start_markers.is_empty()
            || !layout.dashes.is_empty()
            || !layout.endpoints.is_empty()
            || !layout.source_cardinalities.is_empty()
            || !layout.target_cardinalities.is_empty()
            || !layout.ports.is_empty()
            || !layout.add_nodes.is_empty()
            || !layout.remove_nodes.is_empty()
            || !layout.restore_nodes.is_empty()
            || !layout.positions.is_empty()
            || !layout.kinds.is_empty()
            || !layout.sizes.is_empty()
            || !layout.styles.is_empty()
            || !layout.text_styles.is_empty()
            || !layout.labels.is_empty()
            || !frames.is_empty()
            || !reflow_frames.is_empty()
            || layout.probe.is_some()
            || layout.erase.is_some()
            || layout.focus_edge.is_some()
            || layout.pick_edge.is_some()
            || layout.drag_label.is_some()
            || !collapsed.is_empty()
            || has_layers
            || has_link_pages;
        if !has_other_edits
            && !has_pin_edits
            && (paper.is_some()
                || style.is_some()
                || design_system.is_some()
                || tool_defaults.is_some()
                || !semantic_roles.is_empty()
                || bookmarks.is_some()
                || expanded_trunks.is_some()
                || presentation_frames.is_some()
                || has_components)
        {
            if let Some(frames) = &presentation_frames {
                validate_presentation_frames(frames, &self.state.nodes, &self.state.edges)?;
            }
            let next_components = components.as_ref().unwrap_or(&self.state.components);
            validate_component_bindings(
                &self.state.nodes,
                next_components,
                &component_bindings,
                &locked,
            )?;
            if let Some(style) = style {
                apply_visual_style(&mut self.state, style);
            }
            if let Some(paper) = paper {
                self.state.paper = paper;
            }
            if let Some(bookmarks) = bookmarks {
                self.state.bookmarks = bookmarks;
            }
            if let Some(trunks) = expanded_trunks {
                self.state.set_expanded_trunks(trunks);
            }
            if let Some(frames) = presentation_frames {
                self.state.set_presentation_frames(frames);
            }
            if let Some(next) = components {
                apply_component_list(&mut self.state, next);
            }
            if let Some(next) = design_system {
                self.state.design_system = next;
            }
            if let Some(next) = tool_defaults.clone() {
                self.state.tool_defaults = next;
            }
            let mut changed = apply_component_bindings(&mut self.state, component_bindings);
            self.state.sync_component_overrides();
            changed.extend(apply_semantic_roles(&mut self.state.nodes, &semantic_roles));
            changed.sort_unstable();
            changed.dedup();
            return Ok(changed);
        }
        let rollback = (!collapsed.is_empty()
            || has_layers
            || !layout.text_styles.is_empty()
            || !layout.edge_label_layouts.is_empty()
            || !layout.source_cardinalities.is_empty()
            || !layout.target_cardinalities.is_empty()
            || !layout.ports.is_empty()
            || has_pin_edits
            || style.is_some()
            || design_system.is_some()
            || tool_defaults.is_some()
            || !semantic_roles.is_empty()
            || !frames.is_empty()
            || !reflow_frames.is_empty()
            || has_link_pages
            || presentation_frames.is_some()
            || has_components
            || (!removed_ids.is_empty() && layout_constraints.is_none()))
        .then(|| {
            (
                self.state.nodes.clone(),
                self.state.edges.clone(),
                self.state.layout_constraints.clone(),
                self.state.isolated_layer.clone(),
                self.state.presentation_frames.clone(),
                self.state.style,
                self.state.design_system.clone(),
                self.state.tool_defaults.clone(),
                self.state.components.clone(),
            )
        });
        let has_edge_edits = !layout.add_edges.is_empty()
            || !layout.restore_edges.is_empty()
            || !layout.remove_edges.is_empty()
            || !layout.edge_labels.is_empty()
            || !layout.edge_label_layouts.is_empty()
            || !layout.edge_routes.is_empty()
            || !layout.end_markers.is_empty()
            || !layout.start_markers.is_empty()
            || !layout.dashes.is_empty()
            || !layout.endpoints.is_empty()
            || !layout.source_cardinalities.is_empty()
            || !layout.target_cardinalities.is_empty()
            || !layout.ports.is_empty();
        if has_edge_edits
            && (self.board != Board::Architecture
                || layout.remove_edges.len() > self.state.edges.len()
                || self.state.edges.len() - layout.remove_edges.len() + layout.add_edges.len()
                    > 5000)
        {
            return Err("Expected a Draw document with at most 5,000 edges".into());
        }
        if let Some(next) = components {
            apply_component_list(&mut self.state, next);
        }
        let result = if has_edge_edits {
            // A bad endpoint must roll back accompanying moves, creations and removals.
            let nodes = self.state.nodes.clone();
            let edges = self.state.edges.clone();
            let result = (|| {
                let remove = std::mem::take(&mut layout.remove_edges);
                let restore = std::mem::take(&mut layout.restore_edges);
                let add = std::mem::take(&mut layout.add_edges);
                let mut labels = std::mem::take(&mut layout.edge_labels);
                let mut label_layouts = std::mem::take(&mut layout.edge_label_layouts);
                let mut routes = std::mem::take(&mut layout.edge_routes);
                let mut markers = std::mem::take(&mut layout.end_markers);
                let mut start_markers = std::mem::take(&mut layout.start_markers);
                let mut dashes = std::mem::take(&mut layout.dashes);
                let mut endpoints = std::mem::take(&mut layout.endpoints);
                let endpoint_ids: HashSet<String> = endpoints.keys().cloned().collect();
                let mut source_cardinalities = std::mem::take(&mut layout.source_cardinalities);
                let mut target_cardinalities = std::mem::take(&mut layout.target_cardinalities);
                let ports = std::mem::take(&mut layout.ports);
                let mut unplaced: HashSet<_> =
                    layout.add_nodes.iter().map(|n| n.id.clone()).collect();
                self.state
                    .edges
                    .retain(|e| !(eraser::removable(e) && remove.contains(e.id.as_ref())));
                if self.state.edges.len() + remove.len() != edges.len() {
                    return Err("Unknown or protected arrow".into());
                }
                // Detach before removing nodes on undo; validate after adding new targets.
                let mut moved = Vec::new();
                for (i, edge) in self.state.edges.iter_mut().enumerate() {
                    if reconnectable(edge)
                        && let Some(ends) = endpoints.remove(edge.id.as_ref())
                    {
                        edge.source = ends.source.into();
                        edge.target = ends.target.into();
                        edge.source_handle = ends.source_handle.map(Into::into);
                        edge.target_handle = ends.target_handle.map(Into::into);
                        moved.push(i);
                    }
                }
                let mut changed = self.apply_node_batch(layout, &locked)?;
                for (node_id, handles) in ports {
                    let index = self
                        .state
                        .nodes
                        .iter()
                        .position(|node| node.id.as_ref() == node_id.as_str())
                        .ok_or("Unknown port node")?;
                    let node = &self.state.nodes[index];
                    if !crate::web::scene::ports_editable(node) {
                        return Err("Node ports are not editable".into());
                    }
                    if handles.len() > gpui_flow::MAX_NODE_HANDLES {
                        return Err(format!(
                            "Node may have at most {} handles",
                            gpui_flow::MAX_NODE_HANDLES
                        ));
                    }
                    let mut seen = HashSet::new();
                    for handle in &handles {
                        if let Some(id) = handle.id.as_ref()
                            && (!gpui_flow::is_valid_handle_id(id)
                                || !seen.insert((handle.handle_type, id.clone())))
                        {
                            return Err("Invalid or duplicate named port".into());
                        }
                    }
                    let old = &self.state.nodes[index].handles;
                    let removed = |handle_type: gpui_flow::HandleType| -> HashSet<SharedString> {
                        old.iter()
                            .filter(|handle| handle.handle_type == handle_type)
                            .filter_map(|handle| handle.id.clone())
                            .filter(|id| {
                                !handles.iter().any(|candidate| {
                                    candidate.handle_type == handle_type
                                        && candidate.id.as_ref() == Some(id)
                                })
                            })
                            .collect()
                    };
                    let removed_sources = removed(gpui_flow::HandleType::Source);
                    let removed_targets = removed(gpui_flow::HandleType::Target);
                    self.state.nodes[index].handles = handles;
                    for edge in &mut self.state.edges {
                        if endpoint_ids.contains(edge.id.as_ref()) {
                            continue;
                        }
                        if edge.source.as_ref() == node_id.as_str()
                            && edge
                                .source_handle
                                .as_ref()
                                .is_some_and(|id| removed_sources.contains(id))
                        {
                            edge.source_handle = None;
                        }
                        if edge.target.as_ref() == node_id.as_str()
                            && edge
                                .target_handle
                                .as_ref()
                                .is_some_and(|id| removed_targets.contains(id))
                        {
                            edge.target_handle = None;
                        }
                    }
                    changed.push(index);
                }
                if !endpoints.is_empty()
                    || moved.into_iter().any(|i| {
                        let edge = &self.state.edges[i];
                        !handle_exists(&self.state, edge.source.as_str(), &edge.source_handle)
                            || !handle_exists(
                                &self.state,
                                edge.target.as_str(),
                                &edge.target_handle,
                            )
                            || !self
                                .state
                                .is_valid_reconnection(&connection(edge), Some(&edge.id))
                    })
                {
                    return Err("Invalid connector endpoints".into());
                }
                for edge in add {
                    let source_cardinality = normalize_cardinality(edge.source_cardinality)?;
                    let target_cardinality = normalize_cardinality(edge.target_cardinality)?;
                    let c = Connection {
                        source: edge.source.into(),
                        target: edge.target.into(),
                        source_handle: edge.source_handle.map(Into::into),
                        target_handle: edge.target_handle.map(Into::into),
                    };
                    if !handle_exists(&self.state, c.source.as_str(), &c.source_handle)
                        || !handle_exists(&self.state, c.target.as_str(), &c.target_handle)
                    {
                        return Err("Invalid connector handle".into());
                    }
                    let id = gpui_flow::EdgeId::from(edge.id);
                    if let Some(direction) = edge.direction {
                        if !unplaced.remove(c.target.as_ref()) {
                            return Err("Directional placement needs a new target".into());
                        }
                        let source = self
                            .state
                            .get_node(&c.source)
                            .ok_or("Unknown branch source")?;
                        let target = self
                            .state
                            .get_node(&c.target)
                            .ok_or("Unknown branch target")?;
                        let point = placement(&self.state, target, Some(source), direction);
                        if !valid_position(point) {
                            return Err("Branch outside drawing limits".into());
                        }
                        self.state.get_node_mut(&c.target).unwrap().position = point;
                    }
                    if !id.starts_with("arrow-")
                        || id.len() > 80
                        || self.state.get_node(&id).is_some()
                        || !tools::append_link(&mut self.state, &c, id, true)
                    {
                        return Err("Invalid or duplicate arrow".into());
                    }
                    if let Some(outgoing) = self.state.edges.last_mut() {
                        outgoing.source_cardinality = source_cardinality;
                        outgoing.target_cardinality = target_cardinality;
                    }
                    if let Some(id) = edge.inherit {
                        let (outgoing, existing) = self.state.edges.split_last_mut().unwrap();
                        let incoming = existing
                            .iter()
                            .chain(edges.iter().filter(|e| remove.contains(e.id.as_ref())))
                            .find(|e| e.id.as_ref() == id && reconnectable(e))
                            .ok_or("Unknown connector style")?;
                        outgoing.color = incoming.color;
                        outgoing.stroke_width = incoming.stroke_width;
                        outgoing.dashed = incoming.dashed;
                        outgoing.sketch = incoming.sketch;
                        outgoing.floating = incoming.floating;
                        outgoing.animated = incoming.animated;
                        outgoing.particle = incoming.particle;
                    }
                }
                if !restore.is_empty() {
                    // Restored links start at the end of the loaded graph. Reinsert
                    // them in drawing order after other additions and removals.
                    let mut ordered = Vec::new();
                    for (id, index) in restore {
                        let i = self
                            .state
                            .edges
                            .iter()
                            .position(|e| e.id.as_ref() == id)
                            .ok_or("Missing restored connector")?;
                        let edge = self.state.edges.remove(i);
                        if self.state.get_node(&edge.source).is_none()
                            || self.state.get_node(&edge.target).is_none()
                        {
                            return Err("Missing restored endpoint".into());
                        }
                        ordered.push((index, edge));
                    }
                    ordered.sort_by_key(|(i, _)| *i);
                    let mut previous = None;
                    for (i, edge) in ordered {
                        if i > self.state.edges.len() || previous == Some(i) {
                            return Err("Invalid connector order".into());
                        }
                        self.state.edges.insert(i, edge);
                        previous = Some(i);
                    }
                }
                for edge in &mut self.state.edges {
                    if !edge.selectable || edge.hidden || edge.temporary {
                        continue;
                    }
                    if let Some(marker) = markers.remove(edge.id.as_ref()) {
                        edge.marker_end = marker;
                    }
                    if let Some(marker) = start_markers.remove(edge.id.as_ref()) {
                        edge.marker_start = marker;
                    }
                    if let Some(dashed) = dashes.remove(edge.id.as_ref()) {
                        edge.dashed = dashed;
                    }
                    if let Some(value) = source_cardinalities.remove(edge.id.as_ref()) {
                        edge.source_cardinality = normalize_cardinality(value)?;
                    }
                    if let Some(value) = target_cardinalities.remove(edge.id.as_ref()) {
                        edge.target_cardinality = normalize_cardinality(value)?;
                    }
                    if let Some(route) = routes.remove(edge.id.as_ref()) {
                        if !route.valid() {
                            return Err("Invalid connector route".into());
                        }
                        edge.edge_type = route.edge_type;
                        edge.waypoints = route.waypoints;
                    }
                    if let Some(text) = labels.remove(edge.id.as_ref()) {
                        if !valid_text(&text) || text.contains('\n') {
                            return Err("Invalid connector label".into());
                        }
                        edge.label = (!text.trim().is_empty()).then_some(text.into());
                    }
                    if let Some(edit) = label_layouts.remove(edge.id.as_ref()) {
                        if let Some(label) = &edit.label
                            && (!valid_text(label) || label.contains('\n'))
                        {
                            return Err("Invalid connector label".into());
                        }
                        if let Some(placement) = &edit.placement
                            && !placement.is_valid()
                        {
                            return Err("Invalid connector label placement".into());
                        }
                        if edit.extra_labels.len() > gpui_flow::MAX_EDGE_EXTRA_LABELS {
                            return Err(format!(
                                "At most {} additional connector labels are allowed",
                                gpui_flow::MAX_EDGE_EXTRA_LABELS
                            ));
                        }
                        let mut ids = HashSet::new();
                        let mut extra_labels = Vec::with_capacity(edit.extra_labels.len());
                        for extra in edit.extra_labels {
                            if !extra.is_valid()
                                || !ids.insert(extra.id.clone())
                                || !valid_text(&extra.text)
                                || extra.text.contains('\n')
                            {
                                return Err("Invalid additional connector label".into());
                            }
                            if extra.text.trim().is_empty() {
                                continue;
                            }
                            extra_labels.push(extra);
                        }
                        let cleaned_primary = edit.label.and_then(|text| {
                            let trimmed = text.trim();
                            (!trimmed.is_empty()).then_some(text.into())
                        });
                        edge.label = cleaned_primary;
                        edge.label_placement = if edge.label.is_some() {
                            edit.placement
                        } else {
                            None
                        };
                        edge.extra_labels = extra_labels;
                    }
                }
                if !labels.is_empty()
                    || !label_layouts.is_empty()
                    || !routes.is_empty()
                    || !markers.is_empty()
                    || !start_markers.is_empty()
                    || !dashes.is_empty()
                    || !source_cardinalities.is_empty()
                    || !target_cardinalities.is_empty()
                {
                    return Err("Unknown connector".into());
                }
                Ok(changed)
            })();
            if result.is_err() {
                self.state.nodes = nodes;
                self.state.edges = edges;
                self.state.rebuild_lookup();
            }
            result
        } else if layout.probe.is_some()
            || layout.erase.is_some()
            || layout.focus_edge.is_some()
            || layout.pick_edge.is_some()
            || layout.drag_label.is_some()
            || !layout.add_nodes.is_empty()
            || !layout.remove_nodes.is_empty()
            || !layout.restore_nodes.is_empty()
        {
            self.apply_node_batch(layout, &locked)
        } else if !layout.positions.is_empty()
            || !layout.kinds.is_empty()
            || !layout.sizes.is_empty()
            || !layout.styles.is_empty()
            || !layout.text_styles.is_empty()
            || !layout.labels.is_empty()
        {
            self.apply_properties(layout, &locked)
        } else if collapsed.is_empty()
            && !has_layers
            && !has_pin_edits
            && layout.restore_nodes.is_empty()
            && frames.is_empty()
            && reflow_frames.is_empty()
            && paper.is_none()
            && style.is_none()
            && design_system.is_none()
            && tool_defaults.is_none()
            && semantic_roles.is_empty()
            && bookmarks.is_none()
            && expanded_trunks.is_none()
            && !has_link_pages
            && !has_components
        {
            return Err("Supply edits keyed by existing node IDs".into());
        } else {
            Ok(Vec::new())
        };
        let result = result.and_then(|mut changed| {
            let mut extra =
                self.apply_layer_edits(user_hidden, locked.clone(), z_indices, parents)?;
            changed.append(&mut extra);
            if !collapsed.is_empty() {
                let mut extra = apply_boundary_collapse(&mut self.state, &collapsed, &locked)?;
                changed.append(&mut extra);
            }
            if !pinned.is_empty() {
                let mut extra = apply_pin_edits(&mut self.state, pinned, &locked)?;
                changed.append(&mut extra);
            }
            if !frames.is_empty() || !reflow_frames.is_empty() {
                let mut extra = apply_frame_edits(
                    &mut self.state,
                    &frames,
                    &reflow_frames,
                    &frame_positions,
                    &frame_sizes,
                )?;
                changed.append(&mut extra);
            }
            if !link_pages.is_empty() {
                let mut extra = self.apply_link_page_edits(link_pages)?;
                changed.append(&mut extra);
            }
            if !component_bindings.is_empty() {
                validate_component_bindings(
                    &self.state.nodes,
                    &self.state.components,
                    &component_bindings,
                    &locked,
                )?;
                let mut extra = apply_component_bindings(&mut self.state, component_bindings);
                changed.append(&mut extra);
            }
            if let Some(constraints) = layout_constraints {
                validate_layout_constraints(&constraints, &self.state)?;
                self.state.set_layout_constraints(constraints);
            } else if !removed_ids.is_empty() {
                let existing: HashSet<gpui_flow::NodeId> =
                    self.state.nodes.iter().map(|n| n.id.clone()).collect();
                self.state.layout_constraints.retain(|constraint| {
                    existing.contains(&constraint.subject) && existing.contains(&constraint.anchor)
                });
            }
            if let Some(frames) = presentation_frames {
                validate_presentation_frames(&frames, &self.state.nodes, &self.state.edges)?;
                self.state.set_presentation_frames(frames);
            } else {
                prune_presentation_frame_refs(
                    &mut self.state.presentation_frames,
                    &self.state.nodes,
                    &self.state.edges,
                );
            }
            if let Some(next) = design_system {
                self.state.design_system = next;
            }
            if let Some(next) = tool_defaults {
                self.state.tool_defaults = next;
            }
            let mut role_changes = apply_semantic_roles(&mut self.state.nodes, &semantic_roles);
            changed.append(&mut role_changes);
            changed.sort_unstable();
            changed.dedup();
            Ok(changed)
        });
        if result.is_err()
            && let Some((
                nodes,
                edges,
                layout_constraints,
                isolated_layer,
                presentation_frames,
                old_style,
                old_design_system,
                old_tool_defaults,
                old_components,
            )) = rollback
        {
            self.state.nodes = nodes;
            self.state.edges = edges;
            self.state.layout_constraints = layout_constraints;
            self.state.isolated_layer = isolated_layer;
            self.state.presentation_frames = presentation_frames;
            self.state.style = old_style;
            self.state.design_system = old_design_system;
            self.state.tool_defaults = old_tool_defaults;
            self.state.components = old_components;
            self.state.rebuild_lookup();
        }
        if result.is_ok() {
            if let Some(style) = style {
                apply_visual_style(&mut self.state, style);
            }
            if let Some(paper) = paper {
                self.state.paper = paper;
            }
            if let Some(bookmarks) = bookmarks {
                self.state.bookmarks = bookmarks;
            }
            if let Some(trunks) = expanded_trunks {
                self.state.set_expanded_trunks(trunks);
            }
            self.state.sync_component_overrides();
        }
        result
    }

    fn apply_node_batch(
        &mut self,
        mut layout: Layout,
        locked_overrides: &BTreeMap<String, bool>,
    ) -> Result<Vec<usize>, String> {
        let remove = &layout.remove_nodes;
        let state = &self.state;
        if self.board != Board::Architecture
            || remove.len() > state.nodes.len()
            || state.nodes.len() - remove.len() + layout.add_nodes.len() > 2000
        {
            return Err("Expected a Draw document with at most 2,000 nodes".into());
        }
        let removing = |id: &str| remove.contains(id);
        if state
            .edges
            .iter()
            .any(|e| removing(&e.source) || removing(&e.target))
            || state
                .nodes
                .iter()
                .any(|n| n.parent_id.as_deref().is_some_and(removing) && !removing(&n.id))
        {
            return Err("Cannot remove a connected node".into());
        }
        let mut ids: HashSet<_> = state
            .nodes
            .iter()
            .map(|n| n.id.as_ref())
            .chain(state.edges.iter().map(|e| e.id.as_ref()))
            .collect();
        let mut removed = Vec::new();
        for (index, n) in state
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| removing(&n.id))
        {
            let locked = locked_overrides
                .get(n.id.as_str())
                .copied()
                .unwrap_or(n.locked);
            if locked {
                return Err(format!("Layer {} is locked", n.id));
            }
            if !n.deletable {
                return Err("Node cannot be deleted".into());
            }
            removed.push(index);
            if ink::editable(n) {
                ids.remove(n.id.as_ref());
            }
        }
        if removed.len() != remove.len() {
            return Err("Unknown node".into());
        }
        let mut additions = Vec::new();
        let mut restored = Vec::new();
        let added_ids: HashSet<String> = layout
            .add_nodes
            .iter()
            .map(|draft| draft.id.clone())
            .collect();
        let mut added_styles = HashMap::new();
        let mut added_text_styles = HashMap::new();
        for id in &added_ids {
            if let Some(style) = layout.styles.remove(id.as_str()) {
                added_styles.insert(id.clone(), style);
            }
            if let Some(style) = layout.text_styles.remove(id.as_str()) {
                added_text_styles.insert(id.clone(), style);
            }
        }
        for draft in &layout.add_nodes {
            let comp_def = if let Some(component_id) = &draft.component_id {
                if !gpui_flow::is_valid_component_id(component_id) {
                    return Err("Unknown component for new node".into());
                }
                let Some(def) = state.components.iter().find(|def| def.id == *component_id) else {
                    return Err("Unknown component for new node".into());
                };
                Some(def.clone())
            } else {
                if !draft.component_overrides.is_empty() {
                    return Err("Component overrides require a component instance".into());
                }
                None
            };
            let valid_id_and_kind = if let Some(def) = &comp_def {
                let expected_kind = def.node_type.as_deref().unwrap_or("rectangle");
                valid_browser_id(&draft.id)
                    && !ink::is_stroke(&draft.kind)
                    && draft.kind == expected_kind
            } else {
                browser_node(&draft.id, &draft.kind)
            };
            let allows_multiline = draft.kind == "text"
                || (comp_def.is_some()
                    && draft.kind != "Boundary"
                    && !BASIC.iter().any(|(key, _)| *key == draft.kind));
            if !valid_id_and_kind
                || draft
                    .appearance
                    .is_some_and(|a| draft.kind == "text" || !a.valid())
                || (!allows_multiline && draft.text.contains('\n'))
                || draft.id.len() > 80
                || !ids.insert(&draft.id)
                || !valid_position(draft.position)
                || !valid_text(&draft.text)
            {
                return Err("Invalid or duplicate node".into());
            }
            let [w, h] = match draft.size {
                Some(size) if valid_size(size) => size,
                None if draft.kind == "Boundary" => [360.0, 240.0],
                _ => return Err("Invalid or duplicate node".into()),
            };
            let [w, h] = if draft.kind == "Boundary" {
                [
                    w.max(gpui_flow::MIN_FRAME_WIDTH),
                    h.max(gpui_flow::MIN_FRAME_HEIGHT),
                ]
            } else {
                [w, h]
            };
            let frame_style = match &draft.frame {
                Some(patch) => {
                    if draft.kind != "Boundary" {
                        return Err("Invalid frame style".into());
                    }
                    Some(validate_frame_patch(patch)?)
                }
                None => None,
            };
            if draft.pressures.is_some() && draft.kind != "pencil" {
                return Err("Invalid stroke pressures".into());
            }
            if ink::is_stroke(&draft.kind) {
                let samples = match (&draft.samples, &draft.ink) {
                    (Some(samples), None) => samples,
                    (None, Some(saved))
                        if saved.stroke.is_none_or(|c| c <= 0xffffff)
                            && saved.points.iter().all(|p| {
                                (0.0..=1.).contains(&p.x) && (0.0..=1.).contains(&p.y)
                            }) =>
                    {
                        &saved.points
                    }
                    _ => return Err("Expected samples or normalised stroke ink".into()),
                };
                if !(2..=ink::MAX_POINTS).contains(&samples.len())
                    || !samples.iter().copied().all(valid_position)
                    || !draft.text.is_empty()
                    || draft.appearance.is_some()
                    || draft.wrap
                    || w < 8.
                    || h < 8.
                    || draft.stroke_color.is_some_and(|color| color > 0xffffff)
                    || draft
                        .stroke_width
                        .is_some_and(|width| !(1..=12).contains(&width))
                {
                    return Err("Invalid stroke".into());
                }
                if draft.samples.is_some()
                    && draft.kind != "pencil"
                    && (samples.len() != 2
                        || (samples[1].x - samples[0].x).hypot(samples[1].y - samples[0].y) < 2.)
                {
                    return Err("Invalid stroke".into());
                }
                if draft.pressures.is_some() && draft.ink.is_some() {
                    return Err("Invalid stroke pressures".into());
                }
                if let Some(pressures) = &draft.pressures
                    && (pressures.len() != samples.len()
                        || pressures
                            .iter()
                            .any(|&p| !p.is_finite() || !(0.0..=1.0).contains(&p)))
                {
                    return Err("Invalid stroke pressures".into());
                }
                if let Some(saved) = &draft.ink
                    && !gpui_flow::is_valid_stroke_pressures(&saved.points, &saved.pressures)
                {
                    return Err("Invalid stroke pressures".into());
                }
                if let Some(saved) = &draft.ink {
                    let mut node = ink::normalized(
                        &draft.id,
                        &draft.kind,
                        draft.position,
                        [w, h],
                        saved.points.clone(),
                    )
                    .sketch(draft.sketch);
                    node.stroke_color = draft.stroke_color.or(saved.stroke);
                    if let Some(width) = draft.stroke_width {
                        node.shape_style.stroke_width = Some(width);
                    }
                    node.stroke_pressures = saved
                        .pressures
                        .iter()
                        .copied()
                        .map(gpui_flow::clamp_stroke_pressure)
                        .collect();
                    node.z_index = saved.z;
                    node.selected = saved.selected;
                    restored.push((saved.index, node));
                } else {
                    let mut node = match &draft.pressures {
                        Some(pressures) => ink::stroke_with_pressures(
                            &draft.id,
                            &draft.kind,
                            samples,
                            pressures.clone(),
                        ),
                        None => ink::stroke(&draft.id, &draft.kind, samples),
                    }
                    .size(w, h)
                    .sketch(draft.sketch);
                    node.position = draft.position;
                    node.stroke_color = draft.stroke_color;
                    if let Some(width) = draft.stroke_width {
                        node.shape_style.stroke_width = Some(width);
                    }
                    additions.push(node);
                }
                continue;
            }
            if draft.samples.is_some()
                || draft.ink.is_some()
                || draft.stroke_color.is_some()
                || draft.stroke_width.is_some()
            {
                return Err("Only strokes accept samples".into());
            }
            let label = if draft.kind == "Boundary" && draft.text.is_empty() {
                "Frame"
            } else {
                draft.text.as_str()
            };
            let mut node = card(&draft.id, label, &draft.kind)
                .size(w, h)
                .sketch(draft.sketch);
            node.position = draft.position;
            if let Some(def) = &comp_def {
                node.shape = def.shape;
                node.handles = def.handles.clone();
                node.fill_color = def.fill_color;
                node.stroke_color = def.stroke_color;
                node.shape_style = def.shape_style;
                node.text_style = def.text_style;
                node.frame_style = def.frame_style;
                node.connectable = draft.kind != "Boundary" && draft.kind != "text";
                if draft.kind == "Boundary" {
                    let min_z = state
                        .nodes
                        .iter()
                        .chain(additions.iter())
                        .filter(|existing| existing.node_type.as_deref() == Some("Boundary"))
                        .map(|existing| existing.z_index)
                        .min()
                        .unwrap_or(0);
                    node.z_index = min_z.min(0) - 1;
                } else {
                    let max_z = state
                        .nodes
                        .iter()
                        .chain(additions.iter())
                        .filter(|existing| existing.z_index >= 0)
                        .map(|existing| existing.z_index)
                        .max()
                        .unwrap_or(0);
                    node.z_index = (max_z + 1).max(1);
                }
            } else if draft.kind != "Boundary" {
                let max_z = state
                    .nodes
                    .iter()
                    .chain(additions.iter())
                    .filter(|existing| existing.z_index > 0)
                    .map(|existing| existing.z_index)
                    .max()
                    .unwrap_or(0);
                if max_z > 0 {
                    node.z_index = max_z + 1;
                }
            }
            if let Some(style) = frame_style {
                node.frame_style = style;
            }
            if let Some(frame) = &draft.frame {
                node.fill_color = frame.fill;
                node.stroke_color = frame.stroke;
            }
            if let Some(style) = draft.appearance {
                style.apply(&mut node);
            }
            if let Some(style) = added_styles.get(&draft.id) {
                if locked_overrides
                    .get(draft.id.as_str())
                    .copied()
                    .unwrap_or(false)
                {
                    return Err(format!("Layer {} is locked", draft.id));
                }
                if draft.kind == "text" || !formats::simple(&draft.kind) || !style.valid() {
                    return Err(format!("Invalid style for {}", draft.id));
                }
                style.apply(&mut node);
            }
            if let Some(style) = added_text_styles.get(&draft.id) {
                if locked_overrides
                    .get(draft.id.as_str())
                    .copied()
                    .unwrap_or(false)
                {
                    return Err(format!("Layer {} is locked", draft.id));
                }
                if !notes::editable(&node) {
                    return Err(format!("Invalid text style for {}", draft.id));
                }
                node.text_style = *style;
            }
            if draft.wrap && draft.kind == "text" {
                notes::grow(&mut node);
            } else {
                notes::fit(&mut node);
            }
            if let Some(component_id) = &draft.component_id {
                node.component_id = Some(component_id.clone().into());
                node.component_overrides = draft.component_overrides;
            }
            node.semantic_role = draft
                .semantic_role
                .or_else(|| comp_def.as_ref().and_then(|def| def.semantic_role));
            additions.push(node);
        }
        restored.sort_by_key(|(index, _)| *index);
        let remaining = state.nodes.len() - removed.len() + additions.len();
        if restored
            .iter()
            .enumerate()
            .any(|(i, (slot, _))| *slot > remaining + i || (i > 0 && restored[i - 1].0 == *slot))
        {
            return Err("Invalid stroke order".into());
        }
        // Validate property edits against the original graph before installing the new nodes.
        if remove.iter().any(|id| {
            layout.positions.contains_key(id)
                || layout.kinds.contains_key(id)
                || layout.sizes.contains_key(id)
                || layout.styles.contains_key(id)
                || layout.text_styles.contains_key(id)
                || layout.labels.contains_key(id)
        }) {
            return Err("Cannot edit a removed node".into());
        }
        let remove = std::mem::take(&mut layout.remove_nodes);
        let mut changed = if layout.positions.is_empty()
            && layout.kinds.is_empty()
            && layout.sizes.is_empty()
            && layout.styles.is_empty()
            && layout.text_styles.is_empty()
            && layout.labels.is_empty()
        {
            Vec::new()
        } else {
            self.apply_properties(layout, locked_overrides)?
        };
        let nodes = &mut self.state.nodes;
        if !remove.is_empty() {
            for index in &mut changed {
                *index -= removed.partition_point(|i| *i < *index);
            }
            nodes.retain(|n| !remove.contains(n.id.as_ref()));
        }
        changed.extend(nodes.len()..nodes.len() + additions.len());
        nodes.extend(additions);
        for (slot, node) in restored {
            for index in &mut changed {
                if *index >= slot {
                    *index += 1;
                }
            }
            nodes.insert(slot, node);
            changed.push(slot);
        }
        self.state.rebuild_lookup();
        Ok(changed)
    }

    fn apply_properties(
        &mut self,
        layout: Layout,
        locked_overrides: &BTreeMap<String, bool>,
    ) -> Result<Vec<usize>, String> {
        let mut kinds = layout.kinds;
        let mut styles = layout.styles;
        let mut text_styles = layout.text_styles;
        let mut labels = layout.labels;
        let mut sizes = layout.sizes;
        let mut changed = Vec::new();
        let mut positions = layout.positions;
        let mut updates = Vec::with_capacity(positions.len());
        let mut moved_collapsed = Vec::new();
        for (index, node) in self.state.nodes.iter().enumerate() {
            let locked = locked_overrides
                .get(node.id.as_str())
                .copied()
                .unwrap_or(node.locked);
            if locked
                && (positions.contains_key(node.id.as_str())
                    || styles.contains_key(node.id.as_str())
                    || text_styles.contains_key(node.id.as_str())
                    || kinds.contains_key(node.id.as_str())
                    || labels.contains_key(node.id.as_str())
                    || sizes.contains_key(node.id.as_str()))
            {
                return Err(format!("Layer {} is locked", node.id));
            }
            let style = styles.remove(node.id.as_ref());
            let text_style = text_styles.remove(node.id.as_ref());
            if text_style.is_some() && (self.board != Board::Architecture || !notes::editable(node))
            {
                return Err(format!("Invalid text style for {}", node.id));
            }
            let next = kinds.remove(node.id.as_ref());
            if let Some(next) = &next
                && (self.board != Board::Architecture
                    || Appearance::read(node).is_none()
                    || !CYCLE.contains(&kind(node))
                    || !CYCLE.contains(&next.as_str()))
            {
                return Err(format!("Invalid shape for {}", node.id));
            }
            let label = labels.remove(node.id.as_ref());
            let size = if let Some([w, h]) = sizes.remove(node.id.as_ref()) {
                if self.board != Board::Architecture || !valid_size([w, h]) {
                    return Err(format!("Invalid resize for {}", node.id));
                }
                if kind(node) == "Boundary" {
                    if locked || node.collapsed || !node.resizable {
                        return Err(format!("Invalid resize for {}", node.id));
                    }
                    Some((
                        w.max(node.min_width.unwrap_or(160.0)),
                        h.max(node.min_height.unwrap_or(96.0)),
                    ))
                } else if notes::resizable(node) {
                    let origin = node.dimensions();
                    Some(
                        node.resized_dimensions(origin, (w - origin.0, h - origin.1), None, false)
                            .ok_or_else(|| format!("Invalid size limits for {}", node.id))?,
                    )
                } else {
                    return Err(format!("Invalid resize for {}", node.id));
                }
            } else {
                None
            };
            if let Some(style) = style
                && (self.board != Board::Architecture
                    || Appearance::read(node).is_none()
                    || !style.valid())
            {
                return Err(format!("Invalid style for {}", node.id));
            }
            if let Some(edit) = &label {
                let note = kind(node) == "text";
                if self.board != Board::Architecture
                    || !notes::editable(node)
                    || (!note && edit.text.contains(['\n', '\r']))
                    || !valid_text(&edit.text)
                {
                    return Err(format!("Invalid label for {}", node.id));
                }
            }
            if style.is_some()
                || text_style.is_some()
                || label.is_some()
                || size.is_some()
                || next.is_some()
            {
                changed.push((index, style, text_style, label, size, next));
            }
            let Some(point) = positions.remove(node.id.as_ref()) else {
                continue;
            };
            if !node.draggable || !valid_position(point) {
                return Err(format!("Invalid move for {}", node.id));
            }
            if node.collapsed && node.position != point {
                moved_collapsed.push((node.id.clone(), node.position, point));
            }
            updates.push((index, point));
        }
        if !positions.is_empty()
            || !kinds.is_empty()
            || !sizes.is_empty()
            || !styles.is_empty()
            || !text_styles.is_empty()
            || !labels.is_empty()
            || (updates.is_empty() && changed.is_empty())
        {
            return Err("Supply edits keyed by existing node IDs".into());
        }
        for (index, point) in updates {
            self.state.nodes[index].position = point;
        }
        for (boundary_id, old, new) in moved_collapsed {
            let (dx, dy) = (new.x - old.x, new.y - old.y);
            if dx == 0. && dy == 0. {
                continue;
            }
            let descendants: Vec<usize> = {
                let state = &self.state;
                state
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, node)| {
                        node.id != boundary_id
                            && node.hidden
                            && state.is_ancestor(boundary_id.as_str(), node.id.as_str())
                    })
                    .map(|(index, _)| index)
                    .collect()
            };
            for index in descendants {
                self.state.nodes[index].position.x += dx;
                self.state.nodes[index].position.y += dy;
            }
        }
        Ok(changed
            .into_iter()
            .map(|(index, style, text_style, label, size, next)| {
                let node = &mut self.state.nodes[index];
                if let Some(next) = next {
                    change_shape(node, &next);
                }
                if let Some(style) = style {
                    style.apply(node);
                }
                if let Some(style) = text_style {
                    node.text_style = style;
                }
                if let Some(edit) = &label {
                    node.label = notes::replacement(node, &edit.text).into();
                }
                if let Some((w, h)) = size {
                    node.width = Some(w);
                    node.height = Some(h);
                    if kind(node) == "text" {
                        notes::grow(node);
                    }
                } else if label.is_some() {
                    notes::fit(node);
                }
                if text_style.is_some() && kind(node) == "text" {
                    notes::grow(node);
                }
                index
            })
            .collect())
    }

    fn apply_layer_edits(
        &mut self,
        user_hidden: BTreeMap<String, bool>,
        locked: BTreeMap<String, bool>,
        z_indices: BTreeMap<String, i32>,
        parents: BTreeMap<String, Option<String>>,
    ) -> Result<Vec<usize>, String> {
        if user_hidden.is_empty() && locked.is_empty() && z_indices.is_empty() && parents.is_empty()
        {
            return Ok(Vec::new());
        }
        if self.board != Board::Architecture {
            return Err("Layer edits require a Draw document".into());
        }
        {
            let state = &self.state;
            for id in user_hidden
                .keys()
                .chain(locked.keys())
                .chain(z_indices.keys())
                .chain(parents.keys())
            {
                if state.get_node(&id.as_str().into()).is_none() {
                    return Err(format!("Unknown layer {id}"));
                }
            }
            let effective_locked = |id: &str| {
                locked
                    .get(id)
                    .copied()
                    .unwrap_or_else(|| state.get_node(&id.into()).is_some_and(|n| n.locked))
            };
            let mut has_unlocked_z_change = false;
            for (id, z) in &z_indices {
                let node = state
                    .get_node(&id.as_str().into())
                    .ok_or_else(|| format!("Unknown layer {id}"))?;
                if !effective_locked(id) && node.z_index != *z {
                    has_unlocked_z_change = true;
                }
                if kind(node) == "Boundary" {
                    if *z >= 0 {
                        return Err(format!("Boundary {id} must stay on the background plane"));
                    }
                } else if *z < 0 {
                    return Err(format!("Layer {id} must stay on the foreground plane"));
                }
            }
            if !z_indices.is_empty() {
                if !has_unlocked_z_change
                    && let Some(locked_id) = z_indices.keys().find(|id| effective_locked(id))
                {
                    return Err(format!("Layer {locked_id} is locked"));
                }
                // Plane normalization may shift locked siblings' integer z values,
                // but locked layers must keep their exact relative stacking order.
                for bg in [false, true] {
                    let mut before_locked: Vec<(i32, usize, &str)> = state
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            (kind(n) == "Boundary") == bg && effective_locked(n.id.as_str())
                        })
                        .map(|(idx, n)| (n.z_index, idx, n.id.as_str()))
                        .collect();
                    let mut after_locked: Vec<(i32, usize, &str)> = before_locked
                        .iter()
                        .map(|&(old_z, idx, id)| {
                            (z_indices.get(id).copied().unwrap_or(old_z), idx, id)
                        })
                        .collect();
                    before_locked.sort_by_key(|&(z, idx, _)| (z, idx));
                    after_locked.sort_by_key(|&(z, idx, _)| (z, idx));
                    let before_ids: Vec<&str> =
                        before_locked.iter().map(|&(_, _, id)| id).collect();
                    let after_ids: Vec<&str> = after_locked.iter().map(|&(_, _, id)| id).collect();
                    if before_ids != after_ids {
                        return Err("Cannot change stacking order of locked layers".into());
                    }
                }
            }
            for (id, parent) in &parents {
                if effective_locked(id) {
                    return Err(format!("Layer {id} is locked"));
                }
                let Some(parent_id) = parent else {
                    continue;
                };
                if parent_id == id {
                    return Err(format!("Layer {id} cannot contain itself"));
                }
                let parent_node = state
                    .get_node(&parent_id.as_str().into())
                    .ok_or_else(|| format!("Unknown parent boundary {parent_id}"))?;
                if kind(parent_node) != "Boundary" {
                    return Err(format!("Parent {parent_id} is not a boundary"));
                }
                let mut cursor = Some(parent_id.as_str());
                let mut seen = HashSet::new();
                seen.insert(id.as_str());
                let mut depth = 0usize;
                while let Some(pid) = cursor {
                    if !seen.insert(pid) {
                        return Err(format!("Parenting {id} under {parent_id} creates a cycle"));
                    }
                    depth += 1;
                    if depth > 32 {
                        return Err("Group nesting exceeds 32 levels".into());
                    }
                    cursor = layer_parent(state, &parents, pid);
                }
            }
        }
        let index_of: HashMap<String, usize> = self
            .state
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.to_string(), index))
            .collect();
        let before: Vec<LayerSnapshot> = self
            .state
            .nodes
            .iter()
            .map(|node| {
                let boundary = kind(node) == "Boundary";
                LayerSnapshot {
                    hidden: node.hidden,
                    user_hidden: node.user_hidden,
                    locked: node.locked,
                    collapsed: node.collapsed,
                    z_index: node.z_index,
                    parent_id: node.parent_id.clone(),
                    dimensions: node.dimensions(),
                    children: if boundary {
                        self.state.boundary_descendant_count(node.id.as_str())
                    } else {
                        0
                    },
                    proxy: if boundary {
                        self.state.boundary_proxy_edge_count(node.id.as_str())
                    } else {
                        0
                    },
                }
            })
            .collect();
        for (id, hidden) in &user_hidden {
            let Some(&index) = index_of.get(id.as_str()) else {
                continue;
            };
            let node = &mut self.state.nodes[index];
            node.user_hidden = *hidden;
            node.hidden = *hidden;
            if *hidden {
                node.selected = false;
            }
        }
        for (id, is_locked) in &locked {
            if let Some(&index) = index_of.get(id.as_str()) {
                self.state.nodes[index].locked = *is_locked;
            }
        }
        for (id, z) in &z_indices {
            if let Some(&index) = index_of.get(id.as_str()) {
                self.state.nodes[index].z_index = *z;
            }
        }
        for (id, parent) in &parents {
            if let Some(&index) = index_of.get(id.as_str()) {
                self.state.nodes[index].parent_id = parent.as_ref().map(Into::into);
            }
        }
        for (id, parent) in &parents {
            let Some(parent_id) = parent else {
                continue;
            };
            let (Some(&child_index), Some(&parent_index)) =
                (index_of.get(id.as_str()), index_of.get(parent_id.as_str()))
            else {
                continue;
            };
            if kind(&self.state.nodes[child_index]) == "Boundary"
                && kind(&self.state.nodes[parent_index]) == "Boundary"
            {
                if self.state.nodes[child_index].z_index >= 0 {
                    self.state.nodes[child_index].z_index = -1;
                }
                let child_z = self.state.nodes[child_index].z_index;
                let mut required = child_z;
                let mut cursor = Some(parent_index);
                let mut seen = HashSet::new();
                seen.insert(child_index);
                let mut steps = 0;
                while let Some(ancestor_index) = cursor {
                    if steps >= 32 || !seen.insert(ancestor_index) {
                        break;
                    }
                    steps += 1;
                    if self.state.nodes[ancestor_index].z_index >= required {
                        self.state.nodes[ancestor_index].z_index = required.saturating_sub(1);
                    }
                    required = self.state.nodes[ancestor_index].z_index;
                    cursor = self.state.nodes[ancestor_index]
                        .parent_id
                        .as_ref()
                        .and_then(|pid| index_of.get(pid.as_str()).copied());
                }
            }
        }
        let mut unique_parents: Vec<usize> = Vec::new();
        for parent in parents.values().flatten() {
            if let Some(&index) = index_of.get(parent.as_str())
                && !unique_parents.contains(&index)
            {
                unique_parents.push(index);
            }
        }
        for _ in 0..=32 {
            let mut changed = false;
            for &parent_index in &unique_parents {
                if self.state.nodes[parent_index].collapsed {
                    continue;
                }
                let parent_id_str = self.state.nodes[parent_index].id.to_string();
                let child_indices: Vec<usize> = self
                    .state
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, child)| child.parent_id.as_deref() == Some(parent_id_str.as_str()))
                    .map(|(index, _)| index)
                    .collect();
                for child_index in child_indices {
                    let (cpx, cpy, cw, ch) = {
                        let child = &self.state.nodes[child_index];
                        (
                            child.position.x,
                            child.position.y,
                            child.dimensions().0,
                            child.dimensions().1,
                        )
                    };
                    let style = self.state.nodes[parent_index].frame_style;
                    let pad = f32::from(style.padding);
                    let top_pad = style.top_inset();
                    let parent = &mut self.state.nodes[parent_index];
                    let (px, py) = (parent.position.x, parent.position.y);
                    let (pw, ph) = parent.dimensions();
                    let desired_left = px.min(cpx - pad);
                    let desired_top = py.min(cpy - top_pad);
                    let desired_right = (px + pw).max(cpx + cw + pad);
                    let desired_bottom = (py + ph).max(cpy + ch + pad);
                    if desired_left != px
                        || desired_top != py
                        || desired_right != px + pw
                        || desired_bottom != py + ph
                    {
                        parent.position = FlowPoint::new(desired_left, desired_top);
                        parent.width = Some((desired_right - desired_left).max(0.0));
                        parent.height = Some((desired_bottom - desired_top).max(0.0));
                        parent.measured_width = None;
                        parent.measured_height = None;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.state.sync_boundary_collapse();
        let mut changed = Vec::new();
        for (index, node) in self.state.nodes.iter().enumerate() {
            let boundary = kind(node) == "Boundary";
            let snapshot = &before[index];
            let children = if boundary {
                self.state.boundary_descendant_count(node.id.as_str())
            } else {
                0
            };
            let proxy = if boundary {
                self.state.boundary_proxy_edge_count(node.id.as_str())
            } else {
                0
            };
            if node.hidden != snapshot.hidden
                || node.user_hidden != snapshot.user_hidden
                || node.locked != snapshot.locked
                || node.collapsed != snapshot.collapsed
                || node.z_index != snapshot.z_index
                || node.parent_id != snapshot.parent_id
                || node.dimensions() != snapshot.dimensions
                || children != snapshot.children
                || proxy != snapshot.proxy
            {
                changed.push(index);
            }
        }
        Ok(changed)
    }

    pub fn preview_layout(
        &mut self,
        probe: LayoutPreviewProbe,
    ) -> Result<(Vec<usize>, Value), String> {
        if self.board != Board::Architecture {
            return Err("Layouts are only supported in Draw".into());
        }
        let plan = self.state.compute_layout(probe.preset);
        let mut moved_collapsed = Vec::new();
        for node in &self.state.nodes {
            if node.locked || !node.collapsed {
                continue;
            }
            let Some(&target) = plan.positions.get(&node.id) else {
                continue;
            };
            if node.position != target {
                moved_collapsed.push((node.id.clone(), node.position, target));
            }
        }
        for node in &mut self.state.nodes {
            let Some(&target) = plan.positions.get(&node.id) else {
                continue;
            };
            if !node.locked {
                node.position = target;
            }
        }
        let mut painted = Vec::new();
        for (index, node) in self.state.nodes.iter_mut().enumerate() {
            let Some(&(width, height)) = plan.sizes.get(&node.id) else {
                continue;
            };
            if node.locked || node.collapsed {
                continue;
            }
            let (current_width, current_height) = node.dimensions();
            node.width = Some(width);
            node.height = Some(height);
            if (current_width - width).abs() > 0.5 || (current_height - height).abs() > 0.5 {
                painted.push(index);
            }
        }
        for (boundary_id, old, new) in moved_collapsed {
            let (dx, dy) = (new.x - old.x, new.y - old.y);
            if dx == 0. && dy == 0. {
                continue;
            }
            let descendants: Vec<usize> = {
                let state = &self.state;
                state
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, node)| {
                        node.id != boundary_id
                            && node.hidden
                            && state.is_ancestor(boundary_id.as_str(), node.id.as_str())
                    })
                    .map(|(index, _)| index)
                    .collect()
            };
            for index in descendants {
                self.state.nodes[index].position.x += dx;
                self.state.nodes[index].position.y += dy;
            }
        }
        self.state.sync_boundary_collapse();
        let mut sizes_map = serde_json::Map::new();
        for (id, &(width, height)) in &plan.sizes {
            sizes_map.insert(id.to_string(), json!([width, height]));
        }
        let preview = json!({
            "preset": probe.preset.id(),
            "positions": plan.positions,
            "sizes": sizes_map,
            "movedCount": plan.moved_count,
            "pinnedCount": plan.pinned_count,
            "constraintsApplied": plan.constraints_applied,
        });
        Ok((painted, preview))
    }

    pub fn preview_arrange(&mut self, probe: &ArrangePreview) -> Result<Value, String> {
        if self.board != Board::Architecture {
            return Err("Arranging is only supported in Draw".into());
        }
        if probe.node_ids.is_empty() || probe.node_ids.len() > 2048 {
            return Err("Invalid arrange selection".into());
        }
        let mut requested = HashSet::new();
        for id in &probe.node_ids {
            if !self
                .state
                .nodes
                .iter()
                .any(|node| node.id.as_ref() == id.as_str())
            {
                return Err("Unknown arrange node".into());
            }
            requested.insert(id.as_str());
        }
        let before: Vec<FlowPoint> = self.state.nodes.iter().map(|node| node.position).collect();
        self.state.clear_selection();
        for node in &mut self.state.nodes {
            if requested.contains(node.id.as_ref()) {
                node.selected = true;
            }
        }
        let moved = self.state.apply_alignment(probe.action);
        let mut positions = BTreeMap::new();
        for (node, old) in self.state.nodes.iter().zip(before) {
            if (node.position.x - old.x).abs() > 1e-4 || (node.position.y - old.y).abs() > 1e-4 {
                positions.insert(node.id.to_string(), node.position);
            }
        }
        Ok(json!({ "moved": moved, "positions": positions }))
    }

    pub fn preview_gesture(&self, probe: &GestureProbe) -> Result<Value, String> {
        if self.board != Board::Architecture {
            return Err("Gestures are only supported in Draw".into());
        }
        if !probe.zoom.is_finite()
            || probe.zoom <= 0.0
            || probe.samples.len() > ink::MAX_POINTS
            || !probe
                .samples
                .iter()
                .all(|point| point.x.is_finite() && point.y.is_finite())
        {
            return Err("Invalid gesture preview".into());
        }
        let matched =
            gpui_flow::gestures::recognize_gesture(&self.state, &probe.samples, probe.zoom);
        if let Some(g @ gpui_flow::gestures::GestureMatch::AlignLine { .. }) = matched {
            let before: HashMap<String, FlowPoint> = self
                .state
                .nodes
                .iter()
                .map(|node| (node.id.to_string(), node.position))
                .collect();
            let mut working = FlowState::new(self.state.nodes.clone(), self.state.edges.clone());
            working.interactive = self.state.interactive;
            working.nodes_draggable = self.state.nodes_draggable;
            working.node_extent = self.state.node_extent;
            let applied = working.apply_gesture(&g);
            let mut positions = BTreeMap::new();
            for node in &working.nodes {
                if let Some(old) = before.get(node.id.as_ref())
                    && ((node.position.x - old.x).abs() > 1e-4
                        || (node.position.y - old.y).abs() > 1e-4)
                {
                    positions.insert(node.id.to_string(), node.position);
                }
            }
            return Ok(json!({
                "gesture": g,
                "applied": applied,
                "positions": positions,
            }));
        }
        Ok(json!({ "gesture": matched }))
    }

    fn apply_link_page_edits(
        &mut self,
        edits: HashMap<String, Option<String>>,
    ) -> Result<Vec<usize>, String> {
        if self.board != Board::Architecture {
            return Err("Linked pages require a Draw document".into());
        }
        let mut updates = Vec::with_capacity(edits.len());
        for (node_id, target) in edits {
            let index = self
                .state
                .nodes
                .iter()
                .position(|node| node.id.as_ref() == node_id.as_str())
                .ok_or("Unknown node")?;
            let node = &self.state.nodes[index];
            if !crate::web::scene::link_editable(node) {
                return Err("Linked page target is not editable".into());
            }
            let next = match target {
                Some(page_id) => {
                    if page_id == self.active_page {
                        return Err("Cannot link a node to the active page".into());
                    }
                    if !self.pages.iter().any(|page| page.id == page_id) {
                        return Err("Linked page does not exist".into());
                    }
                    Some(SharedString::from(page_id))
                }
                None => None,
            };
            updates.push((index, next));
        }
        let mut changed = Vec::new();
        for (index, next) in updates {
            let node = &mut self.state.nodes[index];
            if node.link_page != next {
                node.link_page = next;
                changed.push(index);
            }
        }
        Ok(changed)
    }

    fn flush_active_page(&mut self) -> Result<(), String> {
        let graph = formats::document(&self.state);
        let page = self
            .pages
            .iter_mut()
            .find(|page| page.id == self.active_page)
            .ok_or("Active page does not exist")?;
        page.graph = graph;
        Ok(())
    }

    fn load_active_page(&mut self) -> Result<(), String> {
        let graph = self
            .pages
            .iter()
            .find(|page| page.id == self.active_page)
            .ok_or("Active page does not exist")?
            .graph
            .clone();
        let paper = graph.paper.unwrap_or_default();
        let style = graph.style;
        let design_system = graph.design_system;
        let tool_defaults = graph.tool_defaults;
        let bookmarks = graph.bookmarks;
        let expanded_trunks = graph.expanded_trunks;
        let layout_constraints = graph.layout_constraints;
        let presentation_frames = graph.presentation_frames;
        let components = graph.components;
        let versions = graph.versions;
        let viewport = graph.viewport;
        let nodes = graph.nodes;
        let edges = graph.edges;
        let state = &mut self.state;
        state.open_document(nodes, edges, viewport);
        state.sync_boundary_collapse();
        state.paper = paper;
        state.style = style;
        state.design_system = design_system;
        state.tool_defaults = tool_defaults;
        state.bookmarks = bookmarks;
        state.set_expanded_trunks(expanded_trunks);
        state.set_layout_constraints(layout_constraints);
        state.presentation_frames = presentation_frames;
        state.set_components(components);
        state.set_version_snapshots(versions);
        Ok(())
    }

    pub fn apply_page_action(
        &mut self,
        action: PageAction,
    ) -> Result<(bool, Option<String>), String> {
        if self.board != Board::Architecture {
            return Err("Page actions require a Draw document".into());
        }
        let backup_pages = self.pages.clone();
        let backup_active = self.active_page.clone();
        let backup_nodes = self.state.nodes.clone();
        let backup_edges = self.state.edges.clone();
        let backup_viewport = self.state.viewport;
        let backup_paper = self.state.paper;
        let backup_style = self.state.style;
        let backup_design_system = self.state.design_system.clone();
        let backup_tool_defaults = self.state.tool_defaults.clone();
        let backup_bookmarks = self.state.bookmarks.clone();
        let backup_trunks = self.state.expanded_trunks.clone();
        let backup_constraints = self.state.layout_constraints.clone();
        let backup_presentation = self.state.presentation_frames.clone();
        let backup_components = self.state.components.clone();
        let backup_versions = self.state.version_snapshots.clone();
        let result = (|| -> Result<(bool, Option<String>), String> {
            self.flush_active_page()?;
            match action {
                PageAction::Switch { page_id } => {
                    if !self.pages.iter().any(|page| page.id == page_id) {
                        return Err("Page does not exist".into());
                    }
                    if page_id == self.active_page {
                        return Ok((false, None));
                    }
                    self.active_page = page_id;
                    self.load_active_page()?;
                    Ok((true, None))
                }
                PageAction::Add {
                    name,
                    link_node,
                    switch,
                } => {
                    let name = name.trim().to_owned();
                    if !gpui_flow::is_valid_page_name(&name) {
                        return Err("Invalid page name".into());
                    }
                    if self.pages.len() >= gpui_flow::MAX_PAGES {
                        return Err(format!(
                            "At most {} pages are allowed",
                            gpui_flow::MAX_PAGES
                        ));
                    }
                    let mut n = 1usize;
                    let id = loop {
                        let candidate = format!("page-{n}");
                        if !self.pages.iter().any(|page| page.id == candidate) {
                            break candidate;
                        }
                        n += 1;
                    };
                    if let Some(node_id) = &link_node {
                        let index = self
                            .state
                            .nodes
                            .iter()
                            .position(|node| node.id.as_ref() == node_id.as_str())
                            .ok_or("Unknown linked node")?;
                        let node = &self.state.nodes[index];
                        if !crate::web::scene::link_editable(node) {
                            return Err("Linked page target is not editable".into());
                        }
                        self.state.nodes[index].link_page = Some(SharedString::from(id.clone()));
                        self.flush_active_page()?;
                    }
                    let current_style = self.state.active_visual_style();
                    let current_design_system = self.state.design_system.clone();
                    let current_tool_defaults = self.state.tool_defaults.clone();
                    self.pages.push(DrawingPage {
                        id: id.clone(),
                        name,
                        graph: formats::empty_page_document()
                            .with_style(current_style)
                            .with_design_system(current_design_system)
                            .with_tool_defaults(current_tool_defaults),
                    });
                    if switch {
                        self.active_page = id.clone();
                        self.load_active_page()?;
                        Ok((true, Some(id)))
                    } else {
                        Ok((false, Some(id)))
                    }
                }
                PageAction::Rename { page_id, name } => {
                    let name = name.trim().to_owned();
                    if !gpui_flow::is_valid_page_name(&name) {
                        return Err("Invalid page name".into());
                    }
                    let page = self
                        .pages
                        .iter_mut()
                        .find(|page| page.id == page_id)
                        .ok_or("Page does not exist")?;
                    page.name = name;
                    Ok((false, None))
                }
                PageAction::Reorder { order } => {
                    if order.len() != self.pages.len() {
                        return Err("Page order must include every page".into());
                    }
                    let mut seen = HashSet::new();
                    let mut indices = Vec::with_capacity(order.len());
                    for id in &order {
                        if !seen.insert(id.as_str()) {
                            return Err("Page order contains duplicates".into());
                        }
                        let index = self
                            .pages
                            .iter()
                            .position(|page| page.id == *id)
                            .ok_or("Page order references an unknown page")?;
                        indices.push(index);
                    }
                    let mut old: Vec<Option<DrawingPage>> = std::mem::take(&mut self.pages)
                        .into_iter()
                        .map(Some)
                        .collect();
                    let mut reordered = Vec::with_capacity(old.len());
                    for index in indices {
                        reordered.push(old[index].take().ok_or("Page order contains duplicates")?);
                    }
                    self.pages = reordered;
                    Ok((false, None))
                }
                PageAction::Delete { page_id } => {
                    if self.pages.len() <= 1 {
                        return Err("A drawing must keep at least one page".into());
                    }
                    let index = self
                        .pages
                        .iter()
                        .position(|page| page.id == page_id)
                        .ok_or("Page does not exist")?;
                    let was_active = self.active_page == page_id;
                    self.pages.remove(index);
                    for page in &mut self.pages {
                        for node in &mut page.graph.nodes {
                            if node.link_page.as_deref() == Some(page_id.as_str()) {
                                node.link_page = None;
                            }
                        }
                    }
                    if was_active {
                        self.active_page = self.pages[0].id.clone();
                        self.load_active_page()?;
                        Ok((true, None))
                    } else {
                        for node in &mut self.state.nodes {
                            if node.link_page.as_deref() == Some(page_id.as_str()) {
                                node.link_page = None;
                            }
                        }
                        self.flush_active_page()?;
                        Ok((false, None))
                    }
                }
            }
        })();
        if result.is_err() {
            self.pages = backup_pages;
            self.active_page = backup_active;
            let state = &mut self.state;
            state.open_document(backup_nodes, backup_edges, backup_viewport);
            state.sync_boundary_collapse();
            state.paper = backup_paper;
            state.style = backup_style;
            state.design_system = backup_design_system;
            state.tool_defaults = backup_tool_defaults;
            state.bookmarks = backup_bookmarks;
            state.set_expanded_trunks(backup_trunks);
            state.set_layout_constraints(backup_constraints);
            state.presentation_frames = backup_presentation;
            state.set_components(backup_components);
            state.set_version_snapshots(backup_versions);
        }
        result
    }

    pub fn preview_history(
        &self,
        probe: &HistoryPreviewProbe,
        name: &str,
    ) -> Result<Value, String> {
        if self.board != Board::Architecture {
            return Err("Version history is only supported in Draw".into());
        }
        let snapshot = self
            .state
            .version_snapshots
            .iter()
            .find(|snapshot| snapshot.id == probe.snapshot_id)
            .cloned()
            .ok_or("Unknown version snapshot.")?;
        let diff = self.state.diff_against_snapshot(&snapshot);
        let diff_json = json!({
            "snapshotId": diff.snapshot_id,
            "nodes": diff.nodes.iter().map(|node| json!({
                "id": node.id,
                "label": node.label,
                "nodeType": node.node_type,
                "status": node.status,
                "summary": node.summary,
                "connectedEdges": node.connected_edges,
            })).collect::<Vec<_>>(),
            "edges": diff.edges.iter().map(|edge| json!({
                "id": edge.id,
                "source": edge.source,
                "target": edge.target,
                "label": edge.label,
                "status": edge.status,
                "summary": edge.summary,
            })).collect::<Vec<_>>(),
            "deletedNodes": diff.deleted_nodes,
            "modifiedNodes": diff.modified_nodes,
            "addedNodes": diff.added_nodes,
            "unchangedNodes": diff.unchanged_nodes,
            "deletedEdges": diff.deleted_edges,
            "modifiedEdges": diff.modified_edges,
            "addedEdges": diff.added_edges,
            "styleChanged": diff.style_changed,
            "paperChanged": diff.paper_changed,
            "designSystemChanged": diff.design_system_changed,
        });
        let mut preview = Diagram {
            board: self.board,
            state: FlowState::new(self.state.nodes.clone(), self.state.edges.clone()),
            assets: self.assets.clone(),
            pages: self.pages.clone(),
            active_page: self.active_page.clone(),
            revision: self.revision.clone(),
        };
        {
            let state = &mut preview.state;
            state.viewport = self.state.viewport;
            state.paper = self.state.paper;
            state.style = self.state.style;
            state.design_system = self.state.design_system.clone();
            state.tool_defaults = self.state.tool_defaults.clone();
            state.bookmarks = self.state.bookmarks.clone();
            state.set_expanded_trunks(self.state.expanded_trunks.clone());
            state.set_layout_constraints(self.state.layout_constraints.clone());
            state.presentation_frames = self.state.presentation_frames.clone();
            state.set_components(self.state.components.clone());
            state.set_version_snapshots(self.state.version_snapshots.clone());
            state.nodes = snapshot.nodes.clone();
            state.edges = snapshot.edges.clone();
            state.paper = snapshot.paper.unwrap_or_default();
            state.style = snapshot.style;
            state.design_system = snapshot.design_system.clone();
            state.tool_defaults = snapshot.tool_defaults.clone();
            state.bookmarks = snapshot.bookmarks.clone();
            state.set_expanded_trunks(snapshot.expanded_trunks.clone());
            state.set_layout_constraints(snapshot.layout_constraints.clone());
            state.presentation_frames = snapshot.presentation_frames.clone();
            state.set_components(snapshot.components.clone());
            state.rebuild_lookup();
            state.sync_boundary_collapse();
        }
        let scene = crate::web::scene::describe(&preview, name);
        Ok(json!({
            "snapshotId": snapshot.id,
            "label": snapshot.label,
            "createdAt": snapshot.created_at,
            "trigger": snapshot.trigger,
            "diff": diff_json,
            "scene": scene,
        }))
    }

    pub fn apply_history_action(
        &mut self,
        action: HistoryAction,
    ) -> Result<HistoryActionResult, String> {
        if self.board != Board::Architecture {
            return Err("Version history is only supported in Draw".into());
        }
        let backup_nodes = self.state.nodes.clone();
        let backup_edges = self.state.edges.clone();
        let backup_viewport = self.state.viewport;
        let backup_paper = self.state.paper;
        let backup_style = self.state.style;
        let backup_design_system = self.state.design_system.clone();
        let backup_tool_defaults = self.state.tool_defaults.clone();
        let backup_bookmarks = self.state.bookmarks.clone();
        let backup_trunks = self.state.expanded_trunks.clone();
        let backup_constraints = self.state.layout_constraints.clone();
        let backup_presentation = self.state.presentation_frames.clone();
        let backup_components = self.state.components.clone();
        let backup_snapshots = self.state.version_snapshots.clone();
        let backup_diff = self.state.version_diff.clone();
        let now = unix_now_secs();
        let result = (|| -> Result<HistoryActionResult, String> {
            let mut result = HistoryActionResult {
                scene_changed: false,
                created_snapshot_id: None,
                recovered_nodes: Vec::new(),
                recovered_edges: Vec::new(),
                previous_snapshot: None,
            };
            match action {
                HistoryAction::Capture { label, created_at } => {
                    let snapshot = self.state.capture_version_snapshot(
                        label.unwrap_or_default(),
                        gpui_flow::SnapshotTrigger::Checkpoint,
                        created_at.unwrap_or(now),
                    );
                    result.created_snapshot_id = Some(snapshot.id);
                }
                HistoryAction::Rename { snapshot_id, label } => {
                    if !self
                        .state
                        .version_snapshots
                        .iter()
                        .any(|snapshot| snapshot.id == snapshot_id)
                    {
                        return Err("Unknown version snapshot.".into());
                    }
                    let trimmed = label.trim();
                    if !gpui_flow::is_valid_snapshot_label(trimmed) {
                        return Err("Invalid snapshot label.".into());
                    }
                    let unchanged = self
                        .state
                        .version_snapshots
                        .iter()
                        .find(|snapshot| snapshot.id == snapshot_id)
                        .is_some_and(|snapshot| snapshot.label == trimmed);
                    if !unchanged {
                        self.state.rename_version_snapshot(&snapshot_id, trimmed);
                    }
                }
                HistoryAction::Delete { snapshot_id } => {
                    if !self.state.delete_version_snapshot(&snapshot_id) {
                        return Err("Unknown version snapshot.".into());
                    }
                }
                HistoryAction::Restore { snapshot_id } => {
                    if !self
                        .state
                        .version_snapshots
                        .iter()
                        .any(|snapshot| snapshot.id == snapshot_id)
                    {
                        return Err("Unknown version snapshot.".into());
                    }
                    let previous = self.state.build_version_snapshot(
                        "previous",
                        "Previous state",
                        gpui_flow::SnapshotTrigger::Auto,
                        now,
                    );
                    result.scene_changed = self.state.restore_version_snapshot(&snapshot_id);
                    result.previous_snapshot = Some(previous);
                }
                HistoryAction::RecoverNode {
                    snapshot_id,
                    node_id,
                } => {
                    let snapshot = self
                        .state
                        .version_snapshots
                        .iter()
                        .find(|snapshot| snapshot.id == snapshot_id)
                        .cloned()
                        .ok_or("Unknown version snapshot.")?;
                    if !snapshot
                        .nodes
                        .iter()
                        .any(|node| node.id.as_ref() == node_id.as_str())
                    {
                        return Err("Unknown node in version snapshot.".into());
                    }
                    let previous = self.state.build_version_snapshot(
                        "previous",
                        "Previous state",
                        gpui_flow::SnapshotTrigger::Auto,
                        now,
                    );
                    let outcome = self
                        .state
                        .recover_node_from_snapshot(&snapshot_id, &node_id.clone().into())
                        .ok_or("Could not recover node.")?;
                    result.recovered_nodes = outcome
                        .recovered_nodes
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    result.recovered_edges = outcome
                        .recovered_edges
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    result.scene_changed =
                        !result.recovered_nodes.is_empty() || !result.recovered_edges.is_empty();
                    result.previous_snapshot = Some(previous);
                }
                HistoryAction::RecoverEdge {
                    snapshot_id,
                    edge_id,
                } => {
                    let snapshot = self
                        .state
                        .version_snapshots
                        .iter()
                        .find(|snapshot| snapshot.id == snapshot_id)
                        .cloned()
                        .ok_or("Unknown version snapshot.")?;
                    let snap_edge = snapshot
                        .edges
                        .iter()
                        .find(|edge| edge.id.as_ref() == edge_id.as_str())
                        .cloned()
                        .ok_or("Unknown edge in version snapshot.")?;
                    for endpoint in [&snap_edge.source, &snap_edge.target] {
                        let live = self.state.nodes.iter().any(|node| node.id == *endpoint);
                        let in_snapshot = snapshot.nodes.iter().any(|node| node.id == *endpoint);
                        if !live && !in_snapshot {
                            return Err("Edge endpoint is unavailable.".into());
                        }
                    }
                    let previous = self.state.build_version_snapshot(
                        "previous",
                        "Previous state",
                        gpui_flow::SnapshotTrigger::Auto,
                        now,
                    );
                    let outcome = self
                        .state
                        .recover_edge_from_snapshot(&snapshot_id, &edge_id.clone().into())
                        .ok_or("Could not recover edge.")?;
                    result.recovered_nodes = outcome
                        .recovered_nodes
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    result.recovered_edges = outcome
                        .recovered_edges
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    result.scene_changed =
                        !result.recovered_nodes.is_empty() || !result.recovered_edges.is_empty();
                    result.previous_snapshot = Some(previous);
                }
                HistoryAction::ApplySnapshot { snapshot } => {
                    if !snapshot.is_valid() {
                        return Err("Invalid version snapshot.".into());
                    }
                    let previous = self.state.build_version_snapshot(
                        "previous",
                        "Previous state",
                        gpui_flow::SnapshotTrigger::Auto,
                        now,
                    );
                    result.scene_changed = self.state.apply_raw_snapshot(&snapshot);
                    result.previous_snapshot = Some(previous);
                }
            }
            Ok(result)
        })();
        if result.is_err() {
            let state = &mut self.state;
            state.nodes = backup_nodes;
            state.edges = backup_edges;
            state.viewport = backup_viewport;
            state.paper = backup_paper;
            state.style = backup_style;
            state.design_system = backup_design_system;
            state.tool_defaults = backup_tool_defaults;
            state.bookmarks = backup_bookmarks;
            state.set_expanded_trunks(backup_trunks);
            state.set_layout_constraints(backup_constraints);
            state.presentation_frames = backup_presentation;
            state.set_components(backup_components);
            state.set_version_snapshots(backup_snapshots);
            state.set_version_diff(backup_diff);
            state.rebuild_lookup();
            state.sync_boundary_collapse();
        }
        result
    }

    pub fn save(&self, path: &Path) -> Result<String, String> {
        let s = &self.state;
        let bytes = match self.board {
            Board::Architecture => {
                Drawing::snapshot_pages(s, &self.assets, &self.pages, &self.active_page)
                    .encode()?
                    .into_bytes()
            }
            Board::Builder | Board::Mindmap => {
                Document::new(s.nodes.clone(), s.edges.clone(), s.viewport).encode()?
            }
        };
        write_file(path, &bytes)?;
        Ok(digest(&bytes))
    }
}

struct LayerSnapshot {
    hidden: bool,
    user_hidden: bool,
    locked: bool,
    collapsed: bool,
    z_index: i32,
    parent_id: Option<gpui_flow::NodeId>,
    dimensions: (f32, f32),
    children: usize,
    proxy: usize,
}

fn layer_parent<'a>(
    state: &'a FlowState,
    parents: &'a BTreeMap<String, Option<String>>,
    id: &str,
) -> Option<&'a str> {
    if let Some(next) = parents.get(id) {
        next.as_deref()
    } else {
        state
            .get_node(&id.into())
            .and_then(|node| node.parent_id.as_deref())
    }
}

fn validate_presentation_frames(
    frames: &[gpui_flow::PresentationFrame],
    nodes: &[gpui_flow::FlowNode],
    edges: &[gpui_flow::FlowEdge],
) -> Result<(), String> {
    if frames.len() > gpui_flow::MAX_PRESENTATION_FRAMES {
        return Err(format!(
            "At most {} presentation frames are allowed",
            gpui_flow::MAX_PRESENTATION_FRAMES
        ));
    }
    let node_ids: HashSet<&str> = nodes.iter().map(|node| node.id.as_ref()).collect();
    let edge_ids: HashSet<&str> = edges.iter().map(|edge| edge.id.as_ref()).collect();
    let mut ids = HashSet::new();
    for frame in frames {
        if !frame.is_valid() {
            return Err("Presentation frame is invalid".into());
        }
        if !ids.insert(frame.id.as_str()) {
            return Err("Presentation frame IDs must be unique".into());
        }
        if let Some(target) = frame.target_node.as_ref()
            && !node_ids.contains(target.as_ref())
        {
            return Err("Presentation frame references an unknown node".into());
        }
        if frame
            .reveal_nodes
            .iter()
            .any(|id| !node_ids.contains(id.as_ref()))
        {
            return Err("Presentation frame references an unknown node".into());
        }
        if frame
            .journey_edges
            .iter()
            .any(|id| !edge_ids.contains(id.as_ref()))
        {
            return Err("Presentation frame references an unknown edge".into());
        }
    }
    Ok(())
}

fn prune_presentation_frame_refs(
    frames: &mut Vec<gpui_flow::PresentationFrame>,
    nodes: &[gpui_flow::FlowNode],
    edges: &[gpui_flow::FlowEdge],
) {
    let node_ids: HashSet<&str> = nodes.iter().map(|node| node.id.as_ref()).collect();
    let edge_ids: HashSet<&str> = edges.iter().map(|edge| edge.id.as_ref()).collect();
    for frame in frames {
        frame
            .reveal_nodes
            .retain(|id| node_ids.contains(id.as_ref()));
        if frame
            .target_node
            .as_ref()
            .is_some_and(|id| !node_ids.contains(id.as_ref()))
        {
            frame.target_node = None;
        }
        frame
            .journey_edges
            .retain(|id| edge_ids.contains(id.as_ref()));
    }
}

fn validate_semantic_roles(
    nodes: &[gpui_flow::FlowNode],
    added: &HashMap<&str, &str>,
    roles: &HashMap<String, Option<gpui_flow::SemanticRole>>,
    locked: &BTreeMap<String, bool>,
) -> Result<(), String> {
    for (id, role) in roles {
        if let Some(node) = nodes.iter().find(|node| node.id.as_ref() == id.as_str()) {
            let effective_locked = locked.get(id).copied().unwrap_or(node.locked);
            if effective_locked {
                return Err(format!("Layer {id} is locked"));
            }
            if !node.stroke_points.is_empty() || ink::is_stroke(kind(node)) {
                return Err("Ink cannot have a semantic role".into());
            }
        } else if let Some(added_kind) = added.get(id.as_str()) {
            if locked.get(id).copied().unwrap_or(false) {
                return Err(format!("Layer {id} is locked"));
            }
            if ink::is_stroke(added_kind) {
                return Err("Ink cannot have a semantic role".into());
            }
        } else {
            return Err(format!("Unknown node for semantic role: {id}"));
        }
        let _ = role;
    }
    Ok(())
}

fn apply_semantic_roles(
    nodes: &mut [gpui_flow::FlowNode],
    roles: &HashMap<String, Option<gpui_flow::SemanticRole>>,
) -> Vec<usize> {
    let mut changed = Vec::new();
    for (id, role) in roles {
        if let Some((index, node)) = nodes
            .iter_mut()
            .enumerate()
            .find(|(_, node)| node.id.as_ref() == id.as_str())
        {
            node.semantic_role = *role;
            changed.push(index);
        }
    }
    changed
}

fn validate_layout_constraints(
    constraints: &[gpui_flow::LayoutConstraint],
    state: &FlowState,
) -> Result<(), String> {
    if constraints.len() > gpui_flow::MAX_LAYOUT_CONSTRAINTS {
        return Err(format!(
            "At most {} layout constraints are allowed",
            gpui_flow::MAX_LAYOUT_CONSTRAINTS
        ));
    }
    let mut ids = HashSet::new();
    let mut relations = HashSet::new();
    for constraint in constraints {
        if !constraint.is_valid() {
            return Err("Layout constraint is invalid".into());
        }
        if !ids.insert(constraint.id.as_str()) {
            return Err("Layout constraint IDs must be unique".into());
        }
        if !state.nodes.iter().any(|node| node.id == constraint.subject)
            || !state.nodes.iter().any(|node| node.id == constraint.anchor)
        {
            return Err("Layout constraint references an unknown node".into());
        }
        if !relations.insert((
            constraint.subject.clone(),
            constraint.anchor.clone(),
            constraint.kind,
        )) {
            return Err("Layout constraints must be unique".into());
        }
    }
    Ok(())
}

fn apply_frame_edits(
    state: &mut FlowState,
    frames: &HashMap<String, FramePatch>,
    reflow_frames: &[FrameReflowRequest],
    positions: &HashMap<String, FlowPoint>,
    sizes: &HashMap<String, [f32; 2]>,
) -> Result<Vec<usize>, String> {
    if frames.is_empty() && reflow_frames.is_empty() {
        return Ok(Vec::new());
    }
    let mut patches = Vec::with_capacity(frames.len());
    for (id, patch) in frames {
        let node = state
            .get_node(&id.as_str().into())
            .ok_or_else(|| format!("Unknown frame {id}"))?;
        if kind(node) != "Boundary" {
            return Err(format!("Node {id} is not a boundary"));
        }
        if node.locked {
            return Err(format!("Boundary {id} is locked"));
        }
        if node.hidden || node.user_hidden {
            return Err(format!("Boundary {id} is hidden"));
        }
        let style = validate_frame_patch(patch)?;
        patches.push((id.clone(), style, patch.fill, patch.stroke));
    }
    let mut requests = Vec::with_capacity(reflow_frames.len());
    for req in reflow_frames {
        let node = state
            .get_node(&req.id.as_str().into())
            .ok_or_else(|| format!("Unknown frame {}", req.id))?;
        if kind(node) != "Boundary" {
            return Err(format!("Node {} is not a boundary", req.id));
        }
        if node.locked {
            return Err(format!("Boundary {} is locked", req.id));
        }
        if node.hidden || node.user_hidden {
            return Err(format!("Boundary {} is hidden", req.id));
        }
        if node.collapsed {
            return Err(format!("Boundary {} is collapsed", req.id));
        }
        if let Some(width) = req.constrain_width
            && (!width.is_finite() || width <= 0.0)
        {
            return Err("Invalid frame width".into());
        }
        requests.push((req.id.clone(), req.constrain_width));
    }
    let before: Vec<_> = state
        .nodes
        .iter()
        .map(|node| {
            (
                node.position,
                node.dimensions(),
                node.fill_color,
                node.stroke_color,
                node.frame_style,
            )
        })
        .collect();
    for (id, style, fill, stroke) in &patches {
        if let Some(node) = state.get_node_mut(&id.as_str().into()) {
            node.frame_style = *style;
            node.fill_color = *fill;
            node.stroke_color = *stroke;
        }
    }
    let depth_of = |state: &FlowState, id: &str| -> usize {
        let mut depth = 0usize;
        let mut cursor = state
            .get_node(&id.into())
            .and_then(|node| node.parent_id.clone());
        while let Some(parent) = cursor {
            depth += 1;
            if depth >= 32 {
                break;
            }
            cursor = state
                .get_node(&parent)
                .and_then(|node| node.parent_id.clone());
        }
        depth
    };
    if !requests.is_empty() {
        let mut order: Vec<(usize, String, Option<f32>)> = requests
            .iter()
            .map(|(id, width)| (depth_of(state, id), id.clone(), *width))
            .collect();
        order.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (_, id, width) in order {
            state.reflow_frame(&id.as_str().into(), width);
        }
    } else if positions.is_empty() && sizes.is_empty() {
        let mut ids: Vec<String> = patches.iter().map(|(id, ..)| id.clone()).collect();
        ids.sort_by(|a, b| {
            depth_of(state, b)
                .cmp(&depth_of(state, a))
                .then_with(|| a.cmp(b))
        });
        for id in ids {
            if state
                .get_node(&id.as_str().into())
                .is_some_and(|node| !node.collapsed)
            {
                state.reflow_frame(&id.as_str().into(), None);
            }
        }
    }
    state.sync_boundary_collapse();
    let mut changed = Vec::new();
    for (index, node) in state.nodes.iter().enumerate() {
        let (position, dimensions, fill_color, stroke_color, frame_style) = before[index];
        if node.position != position
            || node.dimensions() != dimensions
            || node.fill_color != fill_color
            || node.stroke_color != stroke_color
            || node.frame_style != frame_style
        {
            changed.push(index);
        }
    }
    Ok(changed)
}

fn apply_pin_edits(
    state: &mut FlowState,
    pinned: BTreeMap<String, bool>,
    locked_overrides: &BTreeMap<String, bool>,
) -> Result<Vec<usize>, String> {
    let mut updates = Vec::with_capacity(pinned.len());
    for (id, value) in pinned {
        let index = state
            .nodes
            .iter()
            .position(|node| node.id.as_str() == id)
            .ok_or_else(|| format!("Unknown node {id}"))?;
        let locked = locked_overrides
            .get(&id)
            .copied()
            .unwrap_or(state.nodes[index].locked);
        if locked {
            return Err(format!("Layer {id} is locked"));
        }
        updates.push((index, value));
    }
    let mut changed = Vec::with_capacity(updates.len());
    for (index, value) in updates {
        state.nodes[index].pinned = value;
        changed.push(index);
    }
    Ok(changed)
}

fn apply_boundary_collapse(
    state: &mut FlowState,
    collapsed: &BTreeMap<String, bool>,
    locked_overrides: &BTreeMap<String, bool>,
) -> Result<Vec<usize>, String> {
    let before: Vec<(bool, bool, (f32, f32))> = state
        .nodes
        .iter()
        .map(|node| (node.hidden, node.collapsed, node.dimensions()))
        .collect();
    let before_proxy: Vec<usize> = state
        .nodes
        .iter()
        .map(|node| {
            if kind(node) == "Boundary" && !node.hidden {
                state.boundary_proxy_edge_count(node.id.as_str())
            } else {
                0
            }
        })
        .collect();
    let mut entries = Vec::with_capacity(collapsed.len());
    for (id, want) in collapsed {
        let (parent_id, locked) = {
            let node = state
                .get_node(&id.as_str().into())
                .ok_or_else(|| format!("Unknown boundary {id}"))?;
            if kind(node) != "Boundary" {
                return Err(format!("Node {id} is not a boundary"));
            }
            let locked = locked_overrides
                .get(id.as_str())
                .copied()
                .unwrap_or(node.locked);
            (node.parent_id.clone(), locked)
        };
        if locked {
            return Err(format!("Boundary {id} is locked"));
        }
        let mut depth = 0usize;
        let mut cursor = parent_id;
        while let Some(parent_id) = cursor {
            depth += 1;
            if depth >= 32 {
                break;
            }
            cursor = state
                .get_node(&parent_id)
                .and_then(|parent| parent.parent_id.clone());
        }
        entries.push((id.clone(), *want, depth));
    }
    // Expanding runs outermost-first so nested boundaries become visible before
    // they are changed; collapsing runs deepest-first so a hidden child can still
    // record its own collapsed state inside a parent that is about to close.
    entries.sort_by_key(|(_, want, depth)| {
        if *want {
            (1u8, usize::MAX - *depth)
        } else {
            (0u8, *depth)
        }
    });
    for (id, want, _) in entries {
        let node = state
            .get_node(&id.as_str().into())
            .ok_or_else(|| format!("Unknown boundary {id}"))?;
        if node.hidden {
            return Err(format!(
                "Boundary {id} is hidden inside a collapsed boundary"
            ));
        }
        if node.collapsed == want {
            continue;
        }
        if !state.set_boundary_collapsed(&id, want) {
            return Err(format!("Could not change boundary {id}"));
        }
    }
    state.sync_boundary_collapse();
    let mut painted = Vec::new();
    for (index, node) in state.nodes.iter().enumerate() {
        let (was_hidden, was_collapsed, was_size) = before[index];
        if node.hidden != was_hidden
            || node.collapsed != was_collapsed
            || node.dimensions() != was_size
            || (kind(node) == "Boundary"
                && !node.hidden
                && state.boundary_proxy_edge_count(node.id.as_str()) != before_proxy[index])
        {
            painted.push(index);
        }
    }
    Ok(painted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        spaces::architecture::{formats::card, paint},
        web::scene,
    };
    use gpui_flow::FlowNode;

    #[test]
    fn eraser_splits_resized_native_ink_and_restores_it_in_place() {
        let point = FlowPoint::new;
        let original = ink::stroke("stroke-1", "pencil", &[point(4., 4.), point(104., 4.)])
            .size(216., 16.)
            .stroke_color(0x902152)
            .z_index(3);
        let state = FlowState::new(
            vec![original.clone(), card("box", "Keep", "rectangle")],
            vec![],
        );
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let baseline = diagram.state.nodes.clone();
        let sweep = |whole| EraseProbe {
            samples: vec![point(108., -20.), point(108., 40.)],
            zoom: 2.,
            whole,
        };
        let parts = sweep(false)
            .preview(&diagram.state)
            .unwrap()
            .cuts
            .remove(0)
            .1;
        assert_eq!(parts.len(), 2);
        assert!(
            sweep(true).preview(&diagram.state).unwrap().cuts[0]
                .1
                .is_empty()
        );
        let draft = |n: &gpui_flow::FlowNode, index: usize| {
            json!({
                "id":n.id,"kind":"pencil","position":n.position,"size":n.dimensions(),"text":"","sketch":n.sketch,
                "ink":{"points":n.stroke_points,"stroke":n.stroke_color,"z":n.z_index,"index":index,"selected":false}
            })
        };
        let edit = |remove: Vec<&str>, add: Vec<Value>| {
            serde_json::from_value(json!({
                "revision":"test","positions":{},"remove_nodes":remove,"add_nodes":add
            }))
            .unwrap()
        };
        let mut bad = draft(&parts[1], 1);
        bad["ink"]["points"][0]["x"] = json!(1.5);
        assert!(
            diagram
                .apply_layout(edit(vec!["stroke-1"], vec![draft(&parts[0], 0), bad]))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, baseline);
        diagram
            .apply_layout(edit(
                vec!["stroke-1"],
                vec![draft(&parts[0], 0), draft(&parts[1], 1)],
            ))
            .unwrap();
        assert_eq!(&diagram.state.nodes[..2], parts);
        assert!(
            parts
                .iter()
                .all(|n| n.stroke_color == original.stroke_color && n.z_index == 3)
        );
        diagram
            .apply_layout(edit(
                vec!["stroke-1", &parts[1].id],
                vec![draft(&original, 0)],
            ))
            .unwrap();
        assert_eq!(
            Drawing::snapshot(&diagram.state, &diagram.assets)
                .encode()
                .unwrap(),
            saved
        );
    }

    #[test]
    fn pencil_preview_returns_drawing_bounds_and_rejects_invalid_input() {
        let samples = [
            (10., 20.),
            (60., 20.),
            (110., 20.),
            (110., 50.),
            (110., 80.),
            (60., 80.),
            (10., 80.),
            (10., 50.),
            (10., 20.),
        ]
        .map(|(x, y)| FlowPoint::new(x, y));
        let probe = |zoom| PencilProbe {
            samples: samples.to_vec(),
            zoom,
        };
        assert_eq!(
            probe(2.).preview().unwrap()["shape"],
            json!({"kind":"rectangle","x":10.,"y":20.,"width":100.,"height":60.})
        );
        assert!(probe(0.25).preview().unwrap()["shape"].is_null());
        assert!(probe(0.).preview().is_err());
        let mut invalid = probe(1.);
        invalid.samples[1].x = f32::INFINITY;
        assert!(invalid.preview().is_err());
    }

    #[test]
    fn browser_pencil_rejects_invalid_samples_and_preserves_ink_on_resize() {
        let saved = Drawing::snapshot(&FlowState::new(vec![], vec![]), &Library::new())
            .encode()
            .unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let batch = |samples: Value| -> Layout {
            serde_json::from_value(json!({"revision":"test","positions":{},"add_nodes":[{
                "kind":"pencil","id":"ink-one","text":"","sketch":true,
                "position":{"x":20,"y":30},"size":[108,58],"samples":samples
            }]}))
            .unwrap()
        };
        for invalid in [
            json!([]),
            json!([{"x":1,"y":1}]),
            json!([{"x":0,"y":0},{"x":1e8,"y":0}]),
            json!(vec![FlowPoint::default(); ink::MAX_POINTS + 1]),
        ] {
            assert!(diagram.apply_layout(batch(invalid)).is_err());
            assert!(diagram.state.nodes.is_empty());
        }
        let samples = [FlowPoint::new(124., 84.), FlowPoint::new(24., 34.)];
        diagram.apply_layout(batch(json!(samples))).unwrap();
        let expected = ink::stroke("ink-one", "pencil", &samples).sketch(true);
        assert_eq!(diagram.state.nodes[0], expected);
        let change=serde_json::from_value(json!({"revision":"test","positions":{"ink-one":{"x":90,"y":45}},"sizes":{"ink-one":[240,160]}})).unwrap();
        diagram.apply_layout(change).unwrap();
        let stroke = &diagram.state.nodes[0];
        assert_eq!(stroke.dimensions(), (240., 160.));
        assert_eq!(stroke.stroke_points, expected.stroke_points);
        assert!(!stroke.connectable);
    }

    #[test]
    fn browser_shapes_use_draw_handles_and_reject_invalid_batches() {
        let state = FlowState::new(vec![], vec![]);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let shapes = ["rectangle", "diamond", "ellipse", "triangle"];
        let nodes: Vec<_> = shapes
            .iter()
            .enumerate()
            .map(|(i, kind)| {
                json!({
                    "id":format!("web-{i}"),"kind":kind,"position":{"x":200*i,"y":20},
                    "size":[160,88],"text":"Stage","sketch":true
                })
            })
            .collect();
        let batch = json!({"revision":"test","positions":{},"add_nodes":nodes});
        for (key, value) in [
            ("kind", json!("Boundary")),
            ("id", json!("web-0")),
            ("size", json!([0, 20])),
            ("text", json!("Unexpected\ndetails")),
        ] {
            let mut bad = batch.clone();
            bad["add_nodes"][2][key] = value;
            assert!(
                diagram
                    .apply_layout(serde_json::from_value(bad).unwrap())
                    .is_err()
            );
            assert!(diagram.state.nodes.is_empty());
        }
        let changed = diagram
            .apply_layout(serde_json::from_value(batch).unwrap())
            .unwrap();
        assert_eq!(changed, [0, 1, 2, 3]);
        for (i, kind) in shapes.iter().enumerate() {
            let n = &diagram.state.nodes[i];
            let mut expected = card(&format!("web-{i}"), "Stage", kind)
                .size(160., 88.)
                .sketch(true);
            expected.position = FlowPoint::new(200. * i as f32, 20.);
            assert_eq!(n, &expected);
        }
    }

    #[test]
    fn note_creation_and_undo_are_atomic_with_existing_edits() {
        let state = FlowState::new(
            vec![
                card("note-old", "Old", "text"),
                card("shape", "Title", "rectangle"),
            ],
            vec![],
        );
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let batch = json!({"revision":"test","positions":{},"labels":{"shape":{"text":"Updated"}},
            "remove_nodes":["note-old"],"add_nodes":[{"id":"note-new","kind":"text","position":{"x":20,"y":30},"size":[160,44],"text":"One\nTwo\nThree","sketch":true}]});
        let before = diagram.state.nodes.clone();
        for id in ["note-old", "shape", "bad"] {
            let mut invalid = batch.clone();
            invalid["add_nodes"][0]["id"] = json!(id);
            assert!(
                diagram
                    .apply_layout(serde_json::from_value(invalid).unwrap())
                    .is_err()
            );
            assert_eq!(diagram.state.nodes, before);
        }
        let indices = diagram
            .apply_layout(serde_json::from_value(batch).unwrap())
            .unwrap();
        assert_eq!(indices, [0, 1]);
        assert_eq!(diagram.state.nodes[0].label, "Updated");
        let note = diagram.state.get_node(&"note-new".into()).unwrap();
        assert_eq!(note.dimensions(), (160., 96.));
        assert_eq!(note.position, FlowPoint::new(20., 30.));
        assert!(diagram.state.get_node(&"note-old".into()).is_none());
        diagram
            .state
            .edges
            .push(gpui_flow::FlowEdge::new("link", "shape", "note-new"));
        let remove = json!({"revision":"test","positions":{},"remove_nodes":["note-new"]});
        assert!(
            diagram
                .apply_layout(serde_json::from_value(remove).unwrap())
                .is_err()
        );
        assert_eq!(diagram.state.nodes.len(), 2);
    }

    #[test]
    fn changing_shape_keeps_default_fill_and_rejects_ineligible_batches() {
        let mut box_node = card("box", "Review", "rectangle").size(210., 90.);
        box_node.shape_style.stroke_width = Some(4);
        let state = FlowState::new(
            vec![box_node, card("note", "Note", "text")],
            vec![gpui_flow::FlowEdge::new("link", "box", "note")],
        );
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let layout = |kinds: Value| {
            serde_json::from_value(json!({"revision":"test","positions":{},"kinds":kinds})).unwrap()
        };
        let before = diagram.state.nodes.clone();
        let edges = diagram.state.edges.clone();
        for bad in [
            json!({"box":"diamond","note":"rectangle"}),
            json!({"box":"text"}),
            json!({"missing":"ellipse"}),
        ] {
            assert!(diagram.apply_layout(layout(bad)).is_err());
            assert_eq!(diagram.state.nodes, before);
        }
        assert_eq!(
            diagram
                .apply_layout(layout(json!({"box":"diamond"})))
                .unwrap(),
            [0]
        );
        let mut expected = before;
        expected[0].node_type = Some("diamond".into());
        expected[0].fill_color = Some(crate::spaces::architecture::paint::color("rectangle"));
        assert_eq!(diagram.state.nodes, expected);
        assert_eq!(diagram.state.edges, edges);
    }

    #[test]
    fn directional_arrows_avoid_existing_steps_and_cannot_reposition_saved_targets() {
        let mut sibling = card("sibling", "Existing", "rectangle");
        sibling.position = FlowPoint::new(240., 0.);
        let state = FlowState::new(vec![card("start", "Start", "rectangle"), sibling], vec![]);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let mut batch = json!({"revision":"test","positions":{},"add_edges":[{"id":"arrow-step","source":"start","target":"sibling","direction":"right"}]});
        assert!(
            diagram
                .apply_layout(serde_json::from_value(batch.clone()).unwrap())
                .is_err()
        );
        assert_eq!(diagram.state.nodes[1].position, FlowPoint::new(240., 0.));
        batch["add_edges"][0]["target"] = json!("web-next");
        batch["add_nodes"] = json!([{"id":"web-next","kind":"rectangle","position":{"x":240,"y":120},"size":[176,88],"text":"Next","sketch":false}]);
        let changed = diagram
            .apply_layout(serde_json::from_value(batch).unwrap())
            .unwrap();
        assert_eq!(changed, [2]);
        assert_eq!(diagram.state.nodes[2].position, FlowPoint::new(240., 120.));
        assert_eq!(diagram.state.edges[0].target, "web-next");
    }

    #[test]
    fn arrow_batches_validate_against_the_edited_graph_and_roll_back_together() {
        let state = FlowState::new(vec![card("start", "Start", "ellipse").sketch(true)], vec![]);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let batch = json!({"revision":"test","positions":{"start":{"x":30,"y":40}},
            "add_nodes":[{"id":"web-end","kind":"rectangle","position":{"x":300,"y":40},"size":[160,88],"text":"End","sketch":true}],
            "add_edges":[{"id":"arrow-1","source":"start","target":"web-end"}],
            "edge_labels":{"arrow-1":"Accept & send"}});
        let before = diagram.state.nodes.clone();
        for target in ["missing", "start", "web-end"] {
            let mut invalid = batch.clone();
            invalid["add_edges"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"arrow-2","source":"start","target":target}));
            assert!(
                diagram
                    .apply_layout(serde_json::from_value(invalid).unwrap())
                    .is_err()
            );
            assert_eq!(diagram.state.nodes, before);
            assert!(diagram.state.edges.is_empty());
            assert!(diagram.state.get_node(&"web-end".into()).is_none());
        }
        diagram
            .apply_layout(serde_json::from_value(batch).unwrap())
            .unwrap();
        let edge = &diagram.state.edges[0];
        assert!(edge.floating && edge.sketch);
        assert_eq!(edge.label.as_deref(), Some("Accept & send"));
        let (x, y) = gpui_flow::edges::compute_edge_label_position(&diagram.state, edge).unwrap();
        let point = diagram.state.viewport.screen_to_flow(x, y);
        assert_eq!(
            diagram.pick_edge(EdgePick { point, zoom: 2. }).unwrap()["id"],
            "arrow-1"
        );
        assert_eq!(edge.marker_end, gpui_flow::MarkerType::ArrowClosed);
        let original = edge.clone();
        let invalid = json!({"revision":"test","positions":{},
            "end_markers":{"arrow-1":"None","missing":"Diamond"}});
        assert!(
            diagram
                .apply_layout(serde_json::from_value(invalid).unwrap())
                .is_err()
        );
        assert_eq!(diagram.state.edges[0], original);
        let edit = json!({"revision":"test","positions":{},"end_markers":{"arrow-1":"None"}});
        diagram
            .apply_layout(serde_json::from_value(edit).unwrap())
            .unwrap();
        assert_eq!(
            diagram.state.edges[0],
            original.marker_end(gpui_flow::MarkerType::None)
        );
        let before = diagram.state.nodes.clone();
        for labels in [
            json!({"arrow-1":"bad\nlabel"}),
            json!({"arrow-1":"new","unknown":"oops"}),
        ] {
            let edit = json!({"revision":"test","positions":{"start":{"x":500,"y":30}},"edge_labels":labels});
            assert!(
                diagram
                    .apply_layout(serde_json::from_value(edit).unwrap())
                    .is_err()
            );
            assert_eq!(diagram.state.nodes, before);
            assert_eq!(
                diagram.state.edges[0].label.as_deref(),
                Some("Accept & send")
            );
        }
        let undo = json!({"revision":"test","positions":{},"remove_nodes":["web-end"],"remove_edges":["arrow-1"]});
        diagram
            .apply_layout(serde_json::from_value(undo).unwrap())
            .unwrap();
        assert_eq!(diagram.state.nodes.len(), 1);
        assert!(diagram.state.edges.is_empty());
    }

    #[test]
    fn inserting_a_step_copies_stroke_but_not_the_source_marker_or_label() {
        let nodes = ["a", "b", "c"].map(|id| card(id, id, "rectangle"));
        let mut edge = gpui_flow::FlowEdge::new("paid", "a", "b")
            .label("Paid")
            .marker_start(gpui_flow::MarkerType::Diamond);
        edge.color = Some(0x1290ab);
        edge.stroke_width = Some(4.);
        edge.dashed = true;
        edge.sketch = true;
        let state = FlowState::new(nodes.into(), vec![edge.clone()]);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let insert = |inherit: &str| -> Layout {
            serde_json::from_value(json!({"revision":"test","positions":{},
                "endpoints":{"paid":{"source":"a","target":"c"}},
                "add_edges":[{"id":"arrow-next","source":"c","target":"b","inherit":inherit}]}))
            .unwrap()
        };
        assert!(diagram.apply_layout(insert("missing")).is_err());
        assert_eq!(diagram.state.edges, state.edges);
        diagram.apply_layout(insert("paid")).unwrap();
        let mut incoming = edge.clone();
        incoming.target = "c".into();
        let mut outgoing = edge;
        outgoing.id = "arrow-next".into();
        outgoing.source = "c".into();
        outgoing.label = None;
        outgoing.marker_start = gpui_flow::MarkerType::None;
        outgoing.edge_type = gpui_flow::EdgeType::Straight;
        assert_eq!(diagram.state.edges, [incoming, outgoing]);
    }

    #[test]
    fn reconnect_validates_the_final_graph_and_rolls_back_invalid_edits() {
        let nodes = ["a", "b", "c"].map(|id| card(id, id, "rectangle"));
        let edges = vec![
            gpui_flow::FlowEdge::new("first", "a", "b").label("Approved"),
            gpui_flow::FlowEdge::new("second", "a", "c"),
        ];
        let state = FlowState::new(nodes.into(), edges);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let edit = |ends: Value| -> Layout {
            serde_json::from_value(
                json!({"revision":"test","positions":{"a":{"x":42,"y":50}},"endpoints":ends}),
            )
            .unwrap()
        };
        let original = diagram.state.edges.clone();
        for target in ["a", "c", "missing"] {
            assert!(
                diagram
                    .apply_layout(edit(json!({"first":{"source":"a","target":target}})))
                    .is_err()
            );
            assert_eq!(diagram.state.edges, original);
            assert_eq!(diagram.state.nodes[0].position, state.nodes[0].position);
        }
        let swap =
            json!({"first":{"source":"a","target":"c"},"second":{"source":"a","target":"b"}});
        diagram.state.edges[0].selectable = false;
        assert!(diagram.apply_layout(edit(swap.clone())).is_err());
        diagram.state.edges[0].selectable = true;
        diagram.apply_layout(edit(swap)).unwrap();
        let mut expected = original;
        expected[0].target = "c".into();
        expected[1].target = "b".into();
        assert_eq!(diagram.state.edges, expected);
    }

    #[test]
    fn route_changes_are_atomic_and_can_restore_manual_bends() {
        let mut target = card("end", "End", "rectangle");
        target.position = FlowPoint::new(380., 200.);
        let link = gpui_flow::FlowEdge::new("link", "start", "end")
            .label("Approved")
            .waypoints(vec![FlowPoint::new(250., 90.)]);
        let state = FlowState::new(
            vec![card("start", "Start", "rectangle"), target],
            vec![link],
        );
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let original = diagram.state.edges[0].clone();
        let edit = |route: Value| -> Layout {
            serde_json::from_value(
                json!({"revision":"test","positions":{},"edge_routes":{"link":route}}),
            )
            .unwrap()
        };
        let mut invalid = edit(json!({"edge_type":"Straight","waypoints":[{"x":1e8,"y":0}]}));
        invalid
            .positions
            .insert("start".into(), FlowPoint::new(20., 30.));
        assert!(diagram.apply_layout(invalid).is_err());
        assert_eq!(diagram.state.nodes[0].position, state.nodes[0].position);
        assert_eq!(diagram.state.edges[0], original);
        diagram
            .apply_layout(edit(
                json!({"edge_type":crate::flow_space::ELBOW,"waypoints":[]}),
            ))
            .unwrap();
        let mut expected = original.clone();
        expected.edge_type = crate::flow_space::ELBOW;
        expected.waypoints.clear();
        assert_eq!(diagram.state.edges[0], expected);
        diagram
            .apply_layout(edit(
                json!({"edge_type":original.edge_type,"waypoints":original.waypoints}),
            ))
            .unwrap();
        assert_eq!(diagram.state.edges[0], original);
    }

    #[test]
    fn resize_limits_and_note_reflow_apply_atomically() {
        let state = FlowState::new(
            vec![
                card("box", "Review", "rectangle").size(200., 100.),
                card("note", "Check address", "text")
                    .size(192., 56.)
                    .sketch(true),
                card("fixed", "Fixed", "diamond").resizable(false),
            ],
            vec![],
        );
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let layout = |sizes: Value| {
            serde_json::from_value(
                json!({"revision":"test","positions":{"box":{"x":50,"y":60}},"sizes":sizes}),
            )
            .unwrap()
        };
        let before = diagram.state.nodes.clone();
        for invalid in [
            json!({"fixed":[100,60]}),
            json!({"missing":[80,80]}),
            json!({"note":[0,44]}),
        ] {
            assert!(diagram.apply_layout(layout(invalid)).is_err());
            assert_eq!(diagram.state.nodes, before);
        }
        let changed = diagram
            .apply_layout(layout(json!({"box":[10,20],"note":[104,56]})))
            .unwrap();
        assert_eq!(changed, [0, 1]);
        let nodes = &diagram.state.nodes;
        assert_eq!(nodes[0].dimensions(), (64., 44.));
        assert_eq!(nodes[1].dimensions(), (104., 68.));
        assert_eq!(nodes[1].position, before[1].position);
        assert_eq!(nodes[1].label, before[1].label);
    }

    #[test]
    fn draw_label_batch_preserves_details_and_fits_notes_before_routing() {
        let mut state = FlowState::new(
            vec![
                card("app", "Orders\nRust\nHandles payments", "Container"),
                card("note", "Check", "text").size(110., 44.).sketch(true),
                card("locked", "Locked", "rectangle"),
            ],
            vec![],
        );
        state.nodes[2].draggable = false;
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let layout = |labels: Value| {
            serde_json::from_value(
                json!({"revision":"test","positions":{"app":{"x":40,"y":20}},"labels":labels}),
            )
            .unwrap()
        };
        let original = diagram.state.nodes.clone();
        for bad in [
            json!({"app":{"text":"Overwrite\ndetail"}}),
            json!({"locked":{"text":"Edit"}}),
            json!({"missing":{"text":"Edit"}}),
        ] {
            assert!(diagram.apply_layout(layout(bad)).is_err());
            assert_eq!(diagram.state.nodes, original);
        }
        let text = "Check & verify\nConfirm the customer's delivery address";
        let changed = diagram
            .apply_layout(layout(
                json!({"app":{"text":"Checkout"},"note":{"text":text}}),
            ))
            .unwrap();
        assert_eq!(changed, [0, 1]);
        let nodes = &diagram.state.nodes;
        assert_eq!(nodes[0].label, "Checkout\nRust\nHandles payments");
        assert_eq!(nodes[0].position.x, 40.);
        assert_eq!(nodes[1].label, text);
        assert_eq!(nodes[1].dimensions().0, 110.);
        assert!(nodes[1].dimensions().1 > 100.);
        let mut restore = layout(json!({"note":{"text":"Check"}}));
        restore.sizes.insert("note".into(), [110., 44.]);
        diagram.apply_layout(restore).unwrap();
        assert_eq!(diagram.state.nodes[1], original[1]);
    }

    fn shape(id: &str, x: f32, y: f32) -> gpui_flow::FlowNode {
        let mut node = card(id, id, "rectangle");
        node.position = FlowPoint::new(x, y);
        node
    }

    fn diagram_with(nodes: Vec<gpui_flow::FlowNode>, edges: Vec<gpui_flow::FlowEdge>) -> Diagram {
        let saved = Drawing::snapshot(&FlowState::new(nodes, edges), &Library::new())
            .encode()
            .unwrap();
        Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap()
    }

    fn layout_edit(value: Value) -> Layout {
        let mut body = value;
        body["revision"] = json!("test");
        if body.get("positions").is_none() {
            body["positions"] = json!({});
        }
        serde_json::from_value(body).unwrap()
    }

    fn constraint_value(id: &str, subject: &str, anchor: &str, kind: &str) -> Value {
        json!({"id": id, "subject": subject, "anchor": anchor, "kind": kind})
    }

    fn bookmark(id: &str, name: &str, zoom: f32) -> gpui_flow::ViewportBookmark {
        gpui_flow::ViewportBookmark {
            id: id.into(),
            name: name.into(),
            viewport: gpui_flow::Viewport {
                x: 10.,
                y: -20.,
                zoom,
            },
        }
    }

    fn preview(diagram: &mut Diagram, value: Value) -> Result<Value, String> {
        let probe: Probe = serde_json::from_value(value).unwrap();
        diagram.preview_arrow(probe)
    }

    #[test]
    fn arrow_and_line_preview_handles_attachment_loose_blocked_and_short_drops() {
        let nodes = || vec![shape("a", 0., 0.), shape("b", 300., 0.)];

        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":296,"y":10},"zoom":2.,"tool":"arrow"})
            )
            .unwrap(),
            json!({"state":"attached","source":"a","target":"b","end":{"x":296.,"y":10.}})
        );
        assert_eq!(d.state.edges.len(), 1);
        assert_eq!(d.state.edges[0].source, "a");
        assert_eq!(d.state.edges[0].target, "b");
        assert_eq!(
            d.state.edges[0].marker_end,
            gpui_flow::MarkerType::ArrowClosed
        );

        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":296,"y":10},"zoom":2.,"tool":"line"})
            )
            .unwrap(),
            json!({"state":"attached","source":"a","target":"b","end":{"x":296.,"y":10.}})
        );
        assert_eq!(d.state.edges.len(), 1);
        assert_eq!(d.state.edges[0].marker_end, gpui_flow::MarkerType::None);

        for (point_x, zoom, state) in [
            (296., 2., "attached"),
            (294., 2., "loose"),
            (296., 4., "loose"),
            (292., 1., "attached"),
        ] {
            let mut d = diagram_with(nodes(), vec![]);
            let result = preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":point_x,"y":10},"zoom":zoom,"tool":"arrow"}),
            )
            .unwrap();
            assert_eq!(result["state"], state, "x={point_x} zoom={zoom}");
        }

        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":20,"y":20},"zoom":1.,"tool":"arrow"})
            )
            .unwrap(),
            json!({"state":"blocked","end":{"x":20.,"y":20.}})
        );
        assert!(d.state.edges.is_empty());

        let mut d = diagram_with(nodes(), vec![gpui_flow::FlowEdge::new("link", "a", "b")]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":350,"y":20},"zoom":1.,"tool":"arrow"})
            )
            .unwrap(),
            json!({"state":"blocked","end":{"x":350.,"y":20.}})
        );

        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":50,"y":-50},"point":{"x":350,"y":20},"zoom":1.,"tool":"arrow"})
            )
            .unwrap(),
            json!({"state":"loose","end":{"x":350.,"y":20.}})
        );
        assert!(d.state.edges.is_empty());

        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":250,"y":10},"zoom":1.,"tool":"line"})
            )
            .unwrap(),
            json!({"state":"loose","end":{"x":250.,"y":10.}})
        );

        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":50,"y":-50},"point":{"x":51,"y":-50},"zoom":1.,"tool":"arrow"})
            )
            .unwrap(),
            json!({"state":"short","end":{"x":51.,"y":-50.}})
        );
    }

    #[test]
    fn arrow_and_line_preview_applies_shift_constraint() {
        let mut d = diagram_with(vec![shape("a", 0., 0.), shape("b", 300., 300.)], vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":330,"y":250},"zoom":1.,"tool":"arrow","shift":false})
            )
            .unwrap()["state"],
            "loose"
        );
        let attached = preview(
            &mut d,
            json!({"start":{"x":10,"y":10},"point":{"x":330,"y":250},"zoom":1.,"tool":"arrow","shift":true}),
        )
        .unwrap();
        assert_eq!(attached["state"], "attached");
        assert_eq!(attached["source"], "a");
        assert_eq!(attached["target"], "b");
        let expected = 10. + 400. / 2f32.sqrt();
        let (x, y) = (
            attached["end"]["x"].as_f64().unwrap(),
            attached["end"]["y"].as_f64().unwrap(),
        );
        assert!((x - f64::from(expected)).abs() < 1e-3);
        assert!((y - f64::from(expected)).abs() < 1e-3);

        let mut d = diagram_with(vec![shape("a", 0., 0.), shape("b", 300., 150.)], vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"start":{"x":10,"y":10},"point":{"x":330,"y":230},"zoom":1.,"tool":"line"})
            )
            .unwrap()["target"],
            "b"
        );
        let loose = preview(
            &mut d,
            json!({"start":{"x":10,"y":10},"point":{"x":330,"y":230},"zoom":1.,"tool":"line","shift":true}),
        )
        .unwrap();
        assert_eq!(loose["state"], "loose");
        let end = &loose["end"];
        assert!(end["x"].as_f64().unwrap() > 284. && end["x"].as_f64().unwrap() < 285.);
    }

    #[test]
    fn connection_preview_preserves_drag_and_reconnect_modes_and_rejects_mixed_probes() {
        let nodes = || vec![shape("a", 0., 0.), shape("b", 300., 0.)];
        let mut d = diagram_with(nodes(), vec![]);
        assert_eq!(
            preview(
                &mut d,
                json!({"source":"a","point":{"x":350,"y":20},"zoom":1.})
            )
            .unwrap(),
            json!({"state":"attached","target":"b","handle":null})
        );
        assert_eq!(d.state.edges.len(), 1);
        assert_eq!(
            d.state.edges[0].marker_end,
            gpui_flow::MarkerType::ArrowClosed
        );
        assert_eq!(
            preview(
                &mut d,
                json!({"source":"a","point":{"x":250,"y":200},"zoom":1.})
            )
            .unwrap(),
            json!({"state":"loose"})
        );
        assert_eq!(
            preview(
                &mut d,
                json!({"source":"a","point":{"x":20,"y":20},"zoom":1.})
            )
            .unwrap(),
            json!({"state":"blocked"})
        );
        for bad in [
            json!({"source":"a","start":{"x":10,"y":10},"point":{"x":350,"y":20},"zoom":1.}),
            json!({"source":"a","point":{"x":350,"y":20},"zoom":1.,"tool":"arrow"}),
            json!({"source":"a","point":{"x":350,"y":20},"zoom":1.,"shift":true}),
            json!({"start":{"x":10,"y":10},"point":{"x":350,"y":20},"zoom":1.}),
            json!({"start":{"x":10,"y":10},"point":{"x":350,"y":20},"zoom":1.,"tool":"pencil"}),
            json!({"start":{"x":10,"y":10},"point":{"x":350,"y":20},"zoom":1.,"tool":"rectangle"}),
            json!({"start":{"x":1e8,"y":10},"point":{"x":350,"y":20},"zoom":1.,"tool":"arrow"}),
            json!({"point":{"x":350,"y":20},"zoom":1.}),
            json!({"start":{"x":10,"y":10},"point":{"x":350,"y":20},"zoom":0.,"tool":"arrow"}),
        ] {
            assert!(preview(&mut d, bad).is_err());
        }

        let mut d = diagram_with(
            vec![
                shape("a", 0., 0.),
                shape("b", 300., 0.),
                shape("c", 600., 0.),
            ],
            vec![gpui_flow::FlowEdge::new("link", "a", "b")],
        );
        assert_eq!(
            preview(
                &mut d,
                json!({"source":"a","point":{"x":650,"y":20},"zoom":1.,"reconnect":{"id":"link","end":"target"}})
            )
            .unwrap(),
            json!({"state":"attached","target":"c","handle":null})
        );
        assert_eq!(d.state.edges[0].target, "c");
        assert_eq!(
            preview(
                &mut d,
                json!({"source":"c","point":{"x":100,"y":200},"zoom":1.,"reconnect":{"id":"link","end":"source"}})
            )
            .unwrap(),
            json!({"state":"loose"})
        );
        assert_eq!(
            preview(
                &mut d,
                json!({"source":"a","point":{"x":20,"y":20},"zoom":1.,"reconnect":{"id":"link","end":"target"}})
            )
            .unwrap(),
            json!({"state":"blocked"})
        );
        for bad in [
            json!({"point":{"x":650,"y":20},"zoom":1.,"reconnect":{"id":"link","end":"target"}}),
            json!({"source":"a","start":{"x":10,"y":10},"point":{"x":650,"y":20},"zoom":1.,"reconnect":{"id":"link","end":"target"}}),
            json!({"source":"a","point":{"x":650,"y":20},"zoom":1.,"tool":"arrow","reconnect":{"id":"link","end":"target"}}),
            json!({"source":"a","point":{"x":650,"y":20},"zoom":1.,"shift":true,"reconnect":{"id":"link","end":"target"}}),
        ] {
            assert!(preview(&mut d, bad).is_err());
        }
    }

    #[test]
    fn loose_arrow_and_line_creation_validates_input_and_exposes_browser_metadata() {
        let mut d = diagram_with(vec![], vec![]);
        let batch = |kind: &str, id: &str, samples: Value| -> Layout {
            serde_json::from_value(json!({"revision":"test","positions":{},"add_nodes":[{
                "kind":kind,"id":id,"text":"","sketch":false,
                "position":{"x":0,"y":0},"size":[32,32],"samples":samples
            }]}))
            .unwrap()
        };
        for (kind, id, samples) in [
            ("arrow", "ink-arrow", json!([{"x":0,"y":0}])),
            ("arrow", "ink-arrow", json!([{"x":0,"y":0},{"x":1,"y":0}])),
            (
                "line",
                "stroke-line",
                json!([{"x":0,"y":0},{"x":10,"y":0},{"x":20,"y":0}]),
            ),
            ("line", "stroke-line", json!([{"x":0,"y":0},{"x":1,"y":1}])),
            ("arrow", "arrow-one", json!([{"x":0,"y":0},{"x":100,"y":0}])),
            ("line", "web-one", json!([{"x":0,"y":0},{"x":100,"y":0}])),
        ] {
            assert!(d.apply_layout(batch(kind, id, samples)).is_err());
            assert!(d.state.nodes.is_empty());
        }

        let arrow_samples = [FlowPoint::new(100., 100.), FlowPoint::new(200., 100.)];
        let line_samples = [FlowPoint::new(100., 200.), FlowPoint::new(200., 200.)];
        let layout: Layout = serde_json::from_value(json!({
            "revision":"test","positions":{},
            "add_nodes":[
                {"kind":"arrow","id":"ink-arrow","text":"","sketch":true,
                    "position":{"x":90,"y":90},"size":[120,20],"samples":arrow_samples},
                {"kind":"line","id":"stroke-line","text":"","sketch":false,
                    "position":{"x":96,"y":196},"size":[108,8],"samples":line_samples}
            ]
        }))
        .unwrap();
        assert_eq!(d.apply_layout(layout).unwrap(), [0, 1]);
        assert_eq!(
            d.state.nodes[0],
            ink::stroke("ink-arrow", "arrow", &arrow_samples).sketch(true)
        );
        assert_eq!(
            d.state.nodes[1],
            ink::stroke("stroke-line", "line", &line_samples).sketch(false)
        );

        let scene = scene::describe(&d, "ink");
        assert_eq!(scene["pencil"]["arrowPadding"], json!(10.));
        for index in 0..2 {
            let node = &scene["nodes"][index];
            assert_eq!(node["selected"], json!(false));
            assert_eq!(node["resize"]["minWidth"], json!(8.));
            assert_eq!(node["resize"]["minHeight"], json!(8.));
        }
        let path = |node: &Value| {
            let svg = node["symbol"].as_str().unwrap();
            let start = svg.find("d=\"").unwrap() + 3;
            let end = svg[start..].find('"').unwrap() + start;
            svg[start..end].to_owned()
        };
        assert!(path(&scene["nodes"][0]).contains('l'));
        assert!(!path(&scene["nodes"][1]).contains('l'));
    }

    #[test]
    fn loose_arrow_and_line_move_resize_and_erase_whole_without_splitting() {
        let point = FlowPoint::new;
        let arrow = ink::stroke(
            "ink-arrow",
            "arrow",
            &[point(100., 100.), point(200., 100.)],
        )
        .sketch(true)
        .stroke_color(0x902152)
        .z_index(3);
        let line = ink::stroke(
            "stroke-line",
            "line",
            &[point(100., 200.), point(200., 200.)],
        )
        .stroke_color(0x1290ab)
        .z_index(1);
        let mut d = diagram_with(vec![arrow.clone(), line.clone()], vec![]);
        let edit: Layout = serde_json::from_value(json!({
            "revision":"test",
            "positions":{"ink-arrow":{"x":40,"y":50},"stroke-line":{"x":10,"y":20}},
            "sizes":{"ink-arrow":[240,80],"stroke-line":[220,40]}
        }))
        .unwrap();
        assert_eq!(d.apply_layout(edit).unwrap(), [0, 1]);
        let moved_arrow = &d.state.nodes[0];
        let moved_line = &d.state.nodes[1];
        assert_eq!(moved_arrow.dimensions(), (240., 80.));
        assert_eq!(moved_arrow.position, FlowPoint::new(40., 50.));
        assert_eq!(moved_arrow.stroke_points, arrow.stroke_points);
        assert_eq!(moved_line.dimensions(), (220., 40.));
        assert_eq!(moved_line.position, FlowPoint::new(10., 20.));
        assert_eq!(moved_line.stroke_points, line.stroke_points);

        let cuts = |diagram: &Diagram, samples: Vec<FlowPoint>, whole: bool| {
            EraseProbe {
                samples,
                zoom: 1.,
                whole,
            }
            .preview(&diagram.state)
            .unwrap()
            .cuts
        };
        let arrow_sweep = vec![point(160., 85.), point(160., 95.)];
        for whole in [false, true] {
            let result = cuts(&d, arrow_sweep.clone(), whole);
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].0, "ink-arrow");
            assert!(result[0].1.is_empty());
        }
        let line_sweep = vec![point(100., 35.), point(100., 45.)];
        for whole in [false, true] {
            let result = cuts(&d, line_sweep.clone(), whole);
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].0, "stroke-line");
            assert!(result[0].1.is_empty());
        }
    }

    #[test]
    fn loose_arrow_and_line_restore_in_place_with_exact_saved_ink() {
        let point = FlowPoint::new;
        let arrow = ink::stroke(
            "ink-arrow",
            "arrow",
            &[point(100., 100.), point(200., 100.)],
        )
        .sketch(true)
        .stroke_color(0x902152)
        .z_index(3);
        let mut line = ink::stroke(
            "stroke-line",
            "line",
            &[point(100., 200.), point(200., 200.)],
        )
        .sketch(false)
        .stroke_color(0x1290ab)
        .z_index(1);
        line.selected = true;
        let state = FlowState::new(vec![card("box", "Box", "rectangle"), arrow, line], vec![]);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut d = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let baseline = d.state.nodes.clone();
        let draft = |n: &FlowNode, index: usize| {
            json!({
                "id":n.id,"kind":kind(n),"position":n.position,"size":n.dimensions(),
                "text":"","sketch":n.sketch,
                "ink":{"points":n.stroke_points,"stroke":n.stroke_color,"z":n.z_index,
                    "index":index,"selected":n.selected}
            })
        };
        let layout: Layout = serde_json::from_value(json!({
            "revision":"test","positions":{},
            "remove_nodes":["ink-arrow","stroke-line"],
            "add_nodes":[draft(&d.state.nodes[2], 2), draft(&d.state.nodes[1], 1)]
        }))
        .unwrap();
        assert_eq!(d.apply_layout(layout).unwrap(), [1, 2]);
        assert_eq!(
            d.state
                .nodes
                .iter()
                .map(|n| n.id.as_ref())
                .collect::<Vec<_>>(),
            ["box", "ink-arrow", "stroke-line"]
        );
        let encoded = Drawing::snapshot(&d.state, &d.assets).encode().unwrap();
        assert_eq!(encoded, saved);
        let reopened = Diagram::decode(Board::Architecture, encoded.as_bytes()).unwrap();
        assert_eq!(reopened.state.nodes, baseline);
        assert_eq!(d.state.nodes[1].stroke_color, Some(0x902152));
        assert_eq!(d.state.nodes[1].z_index, 3);
        assert!(d.state.nodes[1].sketch);
        assert_eq!(d.state.nodes[2].stroke_color, Some(0x1290ab));
        assert_eq!(d.state.nodes[2].z_index, 1);
        assert!(!d.state.nodes[2].sketch);
        assert!(d.state.nodes[2].selected);
    }

    #[test]
    fn dashes_and_markers_apply_to_existing_and_new_edges_preserving_edits() {
        let link = gpui_flow::FlowEdge::new("link", "a", "b")
            .label("Approved")
            .waypoints(vec![FlowPoint::new(150., -40.)]);
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 300., 0.)], vec![link]);
        let original = diagram.state.edges[0].clone();
        let batch: Layout = serde_json::from_value(json!({
            "revision":"test",
            "positions":{"a":{"x":20,"y":30}},
            "add_nodes":[{"id":"web-c","kind":"rectangle","position":{"x":600,"y":0},"size":[160,88],"text":"Next","sketch":true}],
            "add_edges":[{"id":"arrow-1","source":"b","target":"web-c"}],
            "edge_labels":{"arrow-1":"Follow-up"},
            "edge_routes":{"arrow-1":{"edge_type":crate::flow_space::ELBOW,"waypoints":[{"x":520,"y":-30}]}},
            "start_markers":{"link":"Diamond","arrow-1":"ArrowOpen"},
            "end_markers":{"link":"ArrowOpen","arrow-1":"Diamond"},
            "dashes":{"link":true,"arrow-1":true}
        }))
        .unwrap();
        diagram.apply_layout(batch).unwrap();
        let index = |diagram: &Diagram, id: &str| {
            diagram
                .state
                .edges
                .iter()
                .position(|e| e.id.as_ref() == id)
                .unwrap()
        };
        let link = &diagram.state.edges[index(&diagram, "link")];
        assert_eq!(link.label.as_deref(), Some("Approved"));
        assert_eq!(link.waypoints, vec![FlowPoint::new(150., -40.)]);
        assert_eq!(link.edge_type, original.edge_type);
        assert_eq!(link.color, original.color);
        assert_eq!(link.stroke_width, original.stroke_width);
        assert_eq!(link.marker_start, gpui_flow::MarkerType::Diamond);
        assert_eq!(link.marker_end, gpui_flow::MarkerType::ArrowOpen);
        assert!(link.dashed);
        let added = &diagram.state.edges[index(&diagram, "arrow-1")];
        assert_eq!(added.label.as_deref(), Some("Follow-up"));
        assert_eq!(added.waypoints, vec![FlowPoint::new(520., -30.)]);
        assert_eq!(added.edge_type, crate::flow_space::ELBOW);
        assert_eq!(added.marker_start, gpui_flow::MarkerType::ArrowOpen);
        assert_eq!(added.marker_end, gpui_flow::MarkerType::Diamond);
        assert!(added.dashed);
        assert_eq!(
            diagram.state.get_node(&"a".into()).unwrap().position,
            FlowPoint::new(20., 30.)
        );

        for marker in [
            gpui_flow::MarkerType::Diamond,
            gpui_flow::MarkerType::ArrowOpen,
            gpui_flow::MarkerType::ArrowClosed,
            gpui_flow::MarkerType::None,
        ] {
            let edit: Layout = serde_json::from_value(json!({
                "revision":"test",
                "positions":{},
                "start_markers":{"link":marker,"arrow-1":marker},
                "end_markers":{"link":marker,"arrow-1":marker},
                "dashes":{"link":false,"arrow-1":false}
            }))
            .unwrap();
            diagram.apply_layout(edit).unwrap();
            for id in ["link", "arrow-1"] {
                let edge = &diagram.state.edges[index(&diagram, id)];
                assert_eq!(edge.marker_start, marker, "{id} start");
                assert_eq!(edge.marker_end, marker, "{id} end");
                assert!(!edge.dashed, "{id} dashed");
            }
            let link = &diagram.state.edges[index(&diagram, "link")];
            assert_eq!(link.label.as_deref(), Some("Approved"));
            assert_eq!(link.waypoints, vec![FlowPoint::new(150., -40.)]);
            assert_eq!(link.edge_type, original.edge_type);
            let added = &diagram.state.edges[index(&diagram, "arrow-1")];
            assert_eq!(added.label.as_deref(), Some("Follow-up"));
            assert_eq!(added.waypoints, vec![FlowPoint::new(520., -30.)]);
            assert_eq!(added.edge_type, crate::flow_space::ELBOW);
        }
    }

    #[test]
    fn invalid_dash_and_start_marker_references_roll_back_the_whole_batch() {
        let edges = vec![
            gpui_flow::FlowEdge::new("link", "a", "b").label("Keep"),
            gpui_flow::FlowEdge::new("locked", "b", "c"),
        ];
        let mut diagram = diagram_with(
            vec![
                shape("a", 0., 0.),
                shape("b", 300., 0.),
                shape("c", 600., 0.),
            ],
            edges,
        );
        diagram.state.edges[1].selectable = false;
        let nodes_before = diagram.state.nodes.clone();
        let edges_before = diagram.state.edges.clone();
        let invalid_batches = [
            json!({
                "revision":"test",
                "positions":{"a":{"x":40,"y":50}},
                "edge_labels":{"link":"Changed"},
                "end_markers":{"link":"Diamond"},
                "dashes":{"link":true,"unknown":true}
            }),
            json!({
                "revision":"test",
                "positions":{"a":{"x":40,"y":50}},
                "edge_labels":{"link":"Changed"},
                "start_markers":{"link":"ArrowOpen"},
                "dashes":{"link":true,"locked":true}
            }),
            json!({
                "revision":"test",
                "positions":{"a":{"x":40,"y":50}},
                "edge_labels":{"link":"Changed"},
                "end_markers":{"link":"Diamond"},
                "start_markers":{"link":"ArrowOpen","unknown":"Diamond"}
            }),
            json!({
                "revision":"test",
                "positions":{"a":{"x":40,"y":50}},
                "edge_labels":{"link":"Changed"},
                "end_markers":{"link":"Diamond"},
                "dashes":{"link":true},
                "start_markers":{"link":"ArrowOpen","locked":"Diamond"}
            }),
        ];
        for invalid in invalid_batches {
            assert!(
                diagram
                    .apply_layout(serde_json::from_value(invalid).unwrap())
                    .is_err()
            );
            assert_eq!(diagram.state.nodes, nodes_before);
            assert_eq!(diagram.state.edges, edges_before);
        }
        let valid: Layout = serde_json::from_value(json!({
            "revision":"test",
            "positions":{"a":{"x":40,"y":50}},
            "dashes":{"link":true},
            "start_markers":{"link":"Diamond"},
            "end_markers":{"link":"ArrowOpen"}
        }))
        .unwrap();
        diagram.apply_layout(valid).unwrap();
        assert!(diagram.state.edges[0].dashed);
        assert_eq!(
            diagram.state.edges[0].marker_start,
            gpui_flow::MarkerType::Diamond
        );
        assert_eq!(
            diagram.state.edges[0].marker_end,
            gpui_flow::MarkerType::ArrowOpen
        );
        assert_eq!(diagram.state.edges[0].label.as_deref(), Some("Keep"));
        assert_eq!(
            diagram.state.get_node(&"a".into()).unwrap().position,
            FlowPoint::new(40., 50.)
        );
        assert_eq!(diagram.state.edges[1], edges_before[1]);
    }

    #[test]
    fn scene_exposes_marker_cycle_and_renders_dashes_and_both_markers() {
        let mut edge = gpui_flow::FlowEdge::new("link", "a", "b")
            .marker_start(gpui_flow::MarkerType::Diamond)
            .marker_end(gpui_flow::MarkerType::ArrowOpen);
        edge.dashed = true;
        let diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 300., 0.)], vec![edge]);
        let scene = scene::describe(&diagram, "markers");
        assert_eq!(
            scene["markers"],
            json!(["None", "ArrowClosed", "ArrowOpen", "Diamond"])
        );
        assert_eq!(scene["arrowHead"], json!("ArrowClosed"));
        let svg = scene::connections(&diagram);
        assert!(svg.contains(r#"stroke-dasharray="7 5""#));
        assert!(svg.contains(r#"d="M 0 0 L -6 -4 L -12 0 L -6 4 Z""#));
        assert!(svg.contains(r#"d="M -9 -4 L 0 0 L -9 4""#));
        assert_eq!(scene["connections"], json!(svg));
    }

    #[test]
    fn paper_defaults_omit_field_and_saved_paper_round_trips() {
        let lib = Library::new();
        let state = FlowState::new(vec![shape("a", 0., 0.)], vec![]);
        let json = Drawing::snapshot(&state, &lib).encode().unwrap();
        assert!(!json.contains("\"paper\""));
        let diagram = Diagram::decode(Board::Architecture, json.as_bytes()).unwrap();
        assert_eq!(diagram.state.paper, gpui_flow::Paper::default());
        assert_eq!(
            diagram.describe("default")["paper"],
            json!({"pattern": "dots", "tone": "theme"})
        );

        let paper = gpui_flow::Paper {
            pattern: gpui_flow::PaperPattern::Lines,
            tone: gpui_flow::PaperTone::Warm,
        };
        let mut state = FlowState::new(vec![shape("a", 0., 0.)], vec![]);
        state.paper = paper;
        let json = Drawing::snapshot(&state, &lib).encode().unwrap();
        assert!(json.contains(r#""paper":{"pattern":"lines","tone":"warm"}"#));
        let diagram = Diagram::decode(Board::Architecture, json.as_bytes()).unwrap();
        assert_eq!(diagram.state.paper, paper);
        assert_eq!(
            diagram.describe("warm")["paper"],
            json!({"pattern": "lines", "tone": "warm"})
        );
    }

    #[test]
    fn paper_layout_applies_for_architecture_only_and_on_success() {
        let mut diagram = diagram_with(vec![shape("a", 0., 0.)], vec![]);
        let previous = gpui_flow::Paper {
            pattern: gpui_flow::PaperPattern::Plain,
            tone: gpui_flow::PaperTone::Cool,
        };
        let layout = |paper: gpui_flow::Paper| -> Layout {
            serde_json::from_value(json!({
                "revision": "test",
                "positions": {},
                "paper": paper
            }))
            .unwrap()
        };
        assert!(diagram.apply_layout(layout(previous)).unwrap().is_empty());
        assert_eq!(diagram.state.paper, previous);

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder.apply_layout(layout(previous)).unwrap_err(),
            "Paper settings require a Draw document"
        );
        assert_eq!(builder.state.paper, gpui_flow::Paper::default());

        let invalid: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {"missing": {"x": 12., "y": 24.}},
            "paper": {
                "pattern": "lines",
                "tone": "warm"
            }
        }))
        .unwrap();
        assert!(diagram.apply_layout(invalid).is_err());
        assert_eq!(diagram.state.paper, previous);
    }

    #[test]
    fn tool_defaults_apply_persist_validate_and_roll_back_atomically() {
        let mut diagram = diagram_with(vec![shape("a", 0., 0.)], vec![]);
        let defaults = gpui_flow::ToolDefaults {
            rectangle: gpui_flow::ShapeToolDefaults {
                fill: Some(0xdceaff),
                stroke: Some(0x147565),
                stroke_width: Some(3),
            },
            diamond: gpui_flow::ShapeToolDefaults {
                fill: Some(0xffefbb),
                ..Default::default()
            },
            arrow: gpui_flow::ConnectorToolDefaults {
                route: Some(gpui_flow::ConnectorRoute::Elbow),
                dashed: Some(true),
                start_marker: Some(gpui_flow::MarkerType::Diamond),
                end_marker: Some(gpui_flow::MarkerType::ArrowOpen),
            },
            pencil: gpui_flow::PencilToolDefaults {
                color: Some(0x147565),
                width: Some(5),
                recognize: Some(false),
                taper: Some(false),
                smoothing: Some(true),
                gestures: None,
            },
            eraser: gpui_flow::EraserToolDefaults { whole: Some(true) },
            note: gpui_flow::NoteToolDefaults {
                font: Some(gpui_flow::TextFont::Hand),
                size: Some(gpui_flow::TextSize::Large),
            },
            sticky: Some(true),
            ..Default::default()
        };
        let layout = |tool_defaults: Value| -> Layout {
            serde_json::from_value(json!({
                "revision": "test",
                "positions": {},
                "tool_defaults": tool_defaults
            }))
            .unwrap()
        };
        assert!(
            diagram
                .apply_layout(layout(json!(defaults)))
                .unwrap()
                .is_empty()
        );
        assert_eq!(diagram.state.tool_defaults, defaults);
        let described = diagram.describe("defaults");
        assert_eq!(
            described["tool_defaults"],
            serde_json::to_value(&defaults).unwrap()
        );

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("defaults.json");
        diagram.save(&path).unwrap();
        let mut reopened = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reopened.state.tool_defaults, defaults);
        let scene = scene::describe(&reopened, "defaults");
        assert_eq!(
            scene["toolDefaults"],
            serde_json::to_value(&defaults).unwrap()
        );
        assert_eq!(scene["workspaceDefaults"], json!({}));
        assert_eq!(
            scene["resolvedDefaults"],
            serde_json::to_value(gpui_flow::ToolDefaults::resolve(
                &gpui_flow::ToolDefaults::default(),
                &defaults
            ))
            .unwrap()
        );

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder.apply_layout(layout(json!(defaults))).unwrap_err(),
            "Tool defaults require a Draw document"
        );
        assert_eq!(
            builder.state.tool_defaults,
            gpui_flow::ToolDefaults::default()
        );

        let nodes_before = reopened.state.nodes.clone();
        for invalid in [
            json!({"rectangle": {"stroke_width": 0}}),
            json!({"rectangle": {"stroke_width": 13}}),
            json!({"rectangle": {"fill": 16777216}}),
            json!({"diamond": {"stroke": 16777216}}),
            json!({"pencil": {"color": 16777216}}),
            json!({"pencil": {"width": 13}}),
        ] {
            assert_eq!(
                reopened.apply_layout(layout(invalid)).unwrap_err(),
                "Invalid tool defaults"
            );
            assert_eq!(reopened.state.tool_defaults, defaults);
            assert_eq!(reopened.state.nodes, nodes_before);
        }

        let conflicting: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {"missing": {"x": 12., "y": 24.}},
            "tool_defaults": {
                "rectangle": {"fill": 15262719, "stroke_width": 3}
            }
        }))
        .unwrap();
        assert!(reopened.apply_layout(conflicting).is_err());
        assert_eq!(reopened.state.tool_defaults, defaults);
        assert_eq!(reopened.state.nodes, nodes_before);

        let action: PageAction = serde_json::from_value(json!({
            "kind": "add",
            "name": "Details",
            "switch": false
        }))
        .unwrap();
        let (switched, created) = reopened.apply_page_action(action).unwrap();
        assert!(!switched);
        let created = created.unwrap();
        let page = reopened
            .pages
            .iter()
            .find(|page| page.id == created)
            .unwrap();
        assert_eq!(page.graph.tool_defaults, defaults);
        let page_defaults = page.graph.tool_defaults.clone();
        let mut other = gpui_flow::ToolDefaults::default();
        other.rectangle.fill = Some(0xabcdef);
        let flush: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {},
            "tool_defaults": other
        }))
        .unwrap();
        reopened.apply_layout(flush).unwrap();
        let action: PageAction = serde_json::from_value(json!({
            "kind": "switch",
            "page_id": created
        }))
        .unwrap();
        reopened.apply_page_action(action).unwrap();
        assert_eq!(reopened.state.tool_defaults, page_defaults);
    }

    #[test]
    fn scene_paper_is_transparent_with_tone_halos_and_metadata() {
        let label_edge = || {
            gpui_flow::FlowEdge::new("link", "a", "b")
                .label("Keep")
                .marker_end(gpui_flow::MarkerType::ArrowClosed)
        };
        for (tone, halo, key) in [
            (gpui_flow::PaperTone::Warm, r##"stroke="#f6ecd8""##, "warm"),
            (gpui_flow::PaperTone::Cool, r##"stroke="#ecf3fb""##, "cool"),
        ] {
            let mut diagram = diagram_with(
                vec![shape("a", 0., 0.), shape("b", 300., 0.)],
                vec![label_edge()],
            );
            diagram.state.paper = gpui_flow::Paper {
                pattern: gpui_flow::PaperPattern::Lines,
                tone,
            };
            let svg = scene::connections(&diagram);
            assert!(!svg.contains("<rect"));
            assert!(svg.contains(halo));
            let scene = scene::describe(&diagram, "paper");
            assert_eq!(scene["paper"], json!({"pattern": "lines", "tone": key}));
            assert_eq!(scene["gridBase"], json!(gpui_flow::GRID_BASE_WORLD));
            for (tone, name) in [
                (gpui_flow::PaperTone::Theme, "theme"),
                (gpui_flow::PaperTone::Warm, "warm"),
                (gpui_flow::PaperTone::Cool, "cool"),
            ] {
                let (bg, major, minor) = gpui_flow::Paper {
                    tone,
                    ..Default::default()
                }
                .resolve_colors(0xf8fafc, 0xcbd5e1);
                assert_eq!(
                    scene["paperPalette"][name],
                    json!({"bg": bg, "major": major, "minor": minor})
                );
            }
        }
    }

    #[test]
    fn batch_layout_add_and_undo_remove_edges_with_nodes_atomically() {
        let mut diagram = diagram_with(vec![], vec![]);
        let batch = json!({
            "revision": "test",
            "positions": {},
            "add_nodes": [
                {"id":"web-check","kind":"diamond","position":{"x":-210,"y":-44},"size":[160,88],"text":"Check?","sketch":false},
                {"id":"web-yes","kind":"rectangle","position":{"x":50,"y":-116},"size":[160,88],"text":"Continue","sketch":false},
                {"id":"web-no","kind":"rectangle","position":{"x":50,"y":28},"size":[160,88],"text":"Fallback","sketch":false}
            ],
            "add_edges": [
                {"id":"arrow-yes","source":"web-check","target":"web-yes"},
                {"id":"arrow-no","source":"web-check","target":"web-no"}
            ],
            "edge_labels": {"arrow-yes":"Yes","arrow-no":"No"}
        });
        let changed = diagram
            .apply_layout(serde_json::from_value::<Layout>(batch).unwrap())
            .unwrap();
        assert_eq!(changed.len(), 3);
        assert_eq!(diagram.state.nodes.len(), 3);
        assert_eq!(diagram.state.edges.len(), 2);
        let labels: Vec<_> = diagram
            .state
            .edges
            .iter()
            .map(|edge| edge.label.as_deref())
            .collect();
        assert_eq!(labels, [Some("Yes"), Some("No")]);
        assert!(
            diagram
                .state
                .edges
                .iter()
                .all(|edge| edge.source == "web-check")
        );
        let scene = scene::describe(&diagram, "slash-layout");
        assert_eq!(scene["slash"]["shapes"].as_array().unwrap().len(), 6);
        assert!(
            scene["slash"]["shapes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|shape| shape["title"] == json!("Frame"))
        );
        assert_eq!(scene["slash"]["layouts"].as_array().unwrap().len(), 4);
        let undo = json!({
            "revision": "test",
            "positions": {},
            "remove_edges": ["arrow-yes", "arrow-no"],
            "remove_nodes": ["web-check", "web-yes", "web-no"]
        });
        diagram
            .apply_layout(serde_json::from_value::<Layout>(undo).unwrap())
            .unwrap();
        assert!(diagram.state.nodes.is_empty());
        assert!(diagram.state.edges.is_empty());
    }

    #[test]
    fn scene_exposes_search_taxonomy_and_edge_ids_in_connections() {
        let nodes = vec![
            card("db", "Orders\nPostgreSQL", "ContainerDb"),
            card("pay", "Payments", "System_Ext"),
            card("group", "Storefront", "Boundary"),
            card("check", "Valid?", "diamond"),
        ];
        let edge = gpui_flow::FlowEdge::new("rel-1", "db", "pay");
        let diagram = diagram_with(nodes, vec![edge]);
        let scene = scene::describe(&diagram, "search-taxonomy");
        let kinds = &scene["search"]["kinds"];
        for (kind, badge) in [
            ("ContainerDb", "Database"),
            ("System_Ext", "External"),
            ("Boundary", "Boundary"),
            ("diamond", "Decision"),
        ] {
            assert_eq!(kinds[kind]["badge"], json!(badge), "{kind}");
            assert!(
                kinds[kind]["terms"]
                    .as_array()
                    .is_some_and(|terms| !terms.is_empty()),
                "{kind} terms"
            );
        }
        let edge_terms = scene["search"]["edgeTerms"].as_array().unwrap();
        assert!(edge_terms.iter().any(|term| term == "connector"));
        assert!(edge_terms.iter().any(|term| term == "edge"));
        let connections = scene["connections"].as_str().unwrap();
        assert!(
            connections.contains("data-edge-id=\"rel-1\""),
            "connections should expose edge ids: {connections}"
        );
    }

    #[test]
    fn bookmark_empty_defaults_omit_field_and_saved_bookmarks_round_trip() {
        let lib = Library::new();
        let state = FlowState::new(vec![shape("a", 0., 0.)], vec![]);
        let json = Drawing::snapshot(&state, &lib).encode().unwrap();
        assert!(!json.contains("\"bookmarks\""));
        let diagram = Diagram::decode(Board::Architecture, json.as_bytes()).unwrap();
        assert!(diagram.state.bookmarks.is_empty());
        assert_eq!(diagram.describe("default")["bookmarks"], json!([]));

        let bookmarks = vec![
            bookmark("overview", "Overview", 1.5),
            bookmark("detail", "Detail", 0.75),
        ];
        let mut state = FlowState::new(vec![shape("a", 0., 0.)], vec![]);
        state.bookmarks = bookmarks.clone();
        let json = Drawing::snapshot(&state, &lib).encode().unwrap();
        assert!(json.contains("\"bookmarks\""));
        let diagram = Diagram::decode(Board::Architecture, json.as_bytes()).unwrap();
        assert_eq!(diagram.state.bookmarks, bookmarks);
        assert_eq!(diagram.describe("saved")["bookmarks"], json!(bookmarks));
    }

    #[test]
    fn bookmarks_layout_requires_draw_document_and_rolls_back_invalid_requests() {
        let mut diagram = diagram_with(vec![shape("a", 0., 0.)], vec![]);
        let previous = bookmark("overview", "Overview", 1.5);
        let layout = |bookmarks: Value| -> Layout {
            serde_json::from_value(json!({
                "revision": "test",
                "positions": {},
                "bookmarks": bookmarks
            }))
            .unwrap()
        };
        assert!(
            diagram
                .apply_layout(layout(json!([previous.clone()])))
                .unwrap()
                .is_empty()
        );
        assert_eq!(diagram.state.bookmarks, vec![previous.clone()]);

        let replacement = bookmark("detail", "Detail", 0.75);
        assert!(
            diagram
                .apply_layout(layout(json!([replacement.clone()])))
                .unwrap()
                .is_empty()
        );
        assert_eq!(diagram.state.bookmarks, vec![replacement.clone()]);

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder
                .apply_layout(layout(json!([replacement.clone()])))
                .unwrap_err(),
            "Viewport bookmarks require a Draw document"
        );
        assert!(builder.state.bookmarks.is_empty());

        let invalid = [
            json!([{ "id": "blank", "name": "   ", "viewport": {"x": 0., "y": 0., "zoom": 1.} }]),
            json!([{ "id": "zero", "name": "Zero", "viewport": {"x": 0., "y": 0., "zoom": 0.} }]),
            json!([{ "id": "negative", "name": "Negative", "viewport": {"x": 0., "y": 0., "zoom": -1.} }]),
            json!([
                { "id": "same", "name": "One", "viewport": {"x": 0., "y": 0., "zoom": 1.} },
                { "id": "same", "name": "Two", "viewport": {"x": 0., "y": 0., "zoom": 1.} }
            ]),
        ];
        for value in invalid {
            assert!(diagram.apply_layout(layout(value)).is_err());
            assert_eq!(diagram.state.bookmarks, vec![replacement.clone()]);
        }
        let too_many: Vec<_> = (0..=gpui_flow::MAX_BOOKMARKS)
            .map(|i| {
                json!({
                    "id": format!("view-{i}"),
                    "name": format!("View {i}"),
                    "viewport": {"x": 0., "y": 0., "zoom": 1.}
                })
            })
            .collect();
        assert!(diagram.apply_layout(layout(json!(too_many))).is_err());
        assert_eq!(diagram.state.bookmarks, vec![replacement.clone()]);

        let conflicting: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {"missing": {"x": 12., "y": 24.}},
            "bookmarks": [previous]
        }))
        .unwrap();
        assert!(diagram.apply_layout(conflicting).is_err());
        assert_eq!(diagram.state.bookmarks, vec![replacement]);
    }

    #[test]
    fn scene_exposes_camera_transition_duration_and_bookmark_limit() {
        let diagram = diagram_with(vec![shape("a", 0., 0.)], vec![]);
        let scene = scene::describe(&diagram, "camera");
        assert_eq!(
            scene["cameraTransitionMs"],
            json!(gpui_flow::CAMERA_TRANSITION_MS)
        );
        assert_eq!(scene["maxBookmarks"], json!(gpui_flow::MAX_BOOKMARKS));
    }

    #[test]
    fn scene_exposes_regions_bookmarks_and_collaborators_for_minimap() {
        let mut region = card("region", "Region", "Boundary").size(320., 180.);
        region.position = FlowPoint::new(40., 60.);
        let mut child = card("child", "Child", "rectangle");
        child.parent_id = Some("region".into());
        child.position = FlowPoint::new(80., 110.);

        let mut diagram = diagram_with(vec![region, child], vec![]);
        assert_eq!(
            scene::describe(&diagram, "empty")["collaborators"],
            json!([])
        );

        let bookmarks = vec![bookmark("overview", "Overview", 1.25)];
        let cursor = FlowPoint::new(12., 34.);
        let viewport = gpui_flow::Viewport {
            x: -5.,
            y: 15.,
            zoom: 0.75,
        };
        diagram.state.bookmarks = bookmarks.clone();
        diagram
            .state
            .set_collaborators(vec![gpui_flow::CollaboratorPresence {
                id: "alice".into(),
                name: "Alice".into(),
                color: 0x0f766e,
                cursor: Some(cursor),
                selection: vec!["child".into()],
                viewport: Some(viewport),
            }]);

        let scene = scene::describe(&diagram, "minimap");
        let region = scene["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "region")
            .unwrap();
        assert_eq!(region["kind"], json!("Boundary"));
        assert_eq!(region["label"], json!("Region"));
        assert_eq!(region["x"], json!(40.));
        assert_eq!(region["y"], json!(60.));
        assert_eq!(region["width"], json!(320.));
        assert_eq!(region["height"], json!(180.));
        let child = scene["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "child")
            .unwrap();
        assert_eq!(child["parent"], json!("region"));
        assert_eq!(scene["bookmarks"], json!(bookmarks));
        assert_eq!(
            scene["collaborators"],
            json!([{
                "id": "alice",
                "name": "Alice",
                "color": 0x0f766e,
                "cursor": {"x": 12., "y": 34.},
                "selection": ["child"],
                "viewport": {"x": -5., "y": 15., "zoom": 0.75}
            }])
        );
    }

    #[test]
    fn boundary_child_counts_visible_descendants_and_guards_cycles() {
        let mut outer = card("outer", "Outer", "Boundary");
        outer.position = FlowPoint::new(0., 0.);
        let mut inner = card("inner", "Inner", "Boundary");
        inner.parent_id = Some("outer".into());
        let mut direct = card("direct", "Direct", "rectangle");
        direct.parent_id = Some("outer".into());
        let mut nested = card("nested", "Nested", "rectangle");
        nested.parent_id = Some("inner".into());
        let mut hidden = card("hidden", "Hidden", "rectangle");
        hidden.parent_id = Some("inner".into());
        hidden.hidden = true;
        let outside = card("outside", "Outside", "rectangle");

        let nodes = vec![outer, inner, direct, nested, hidden, outside];
        assert_eq!(paint::boundary_child_count(&nodes, "outer"), 2);
        assert_eq!(paint::boundary_child_count(&nodes, "inner"), 1);
        assert_eq!(paint::boundary_child_count(&nodes, "outside"), 0);

        let mut a = card("cycle-a", "A", "rectangle");
        a.parent_id = Some("cycle-b".into());
        let mut b = card("cycle-b", "B", "rectangle");
        b.parent_id = Some("cycle-a".into());
        let mut self_ref = card("self", "Self", "rectangle");
        self_ref.parent_id = Some("self".into());
        let cyclic = vec![a, b, self_ref];
        assert_eq!(paint::boundary_child_count(&cyclic, "missing"), 0);
        assert_eq!(paint::boundary_child_count(&cyclic, "cycle-a"), 2);
        assert_eq!(paint::boundary_child_count(&cyclic, "self"), 1);
    }

    #[test]
    fn fragments_tag_semantic_detail_layers() {
        let lib = Library::new();
        let boundary = card("region", "Storefront", "Boundary");
        let boundary_svg = paint::fragment(&boundary, &lib);
        assert!(boundary_svg.contains(
            r#"<text x="12" y="22" text-anchor="start" data-detail="system">Storefront</text>"#
        ));

        let basic = card("step", "Receive", "rectangle");
        let basic_svg = paint::fragment(&basic, &lib);
        assert!(basic_svg.contains(r#"data-detail="system">Receive</text>"#));

        let note = card(
            "note",
            "Queue retry
Second line",
            "text",
        )
        .size(180., 80.);
        let note_svg = paint::fragment(&note, &lib);
        assert!(note_svg.contains(r#"data-detail="system">Queue retry</text>"#));
        assert!(note_svg.contains(r#"data-detail="service">Second line</text>"#));

        let container = card(
            "api",
            "Orders API
Rust
Handles orders",
            "Container",
        );
        let container_svg = paint::fragment(&container, &lib);
        assert!(container_svg.contains(
            r#"<text x="88" y="37" data-detail="system" data-y-system="49" data-y-service="41" data-y-detail="37">Orders API</text>"#
        ));
        assert!(container_svg.contains(
            r#"<text x="88" y="51" font-size="10" data-detail="service" data-y-service="55" data-y-detail="51">Container · Rust</text>"#
        ));
        assert!(container_svg.contains(
            r#"<text x="88" y="64" font-size="10" data-detail="detail">Handles orders</text>"#
        ));
        assert!(!container_svg.contains("<tspan"));

        let person = card(
            "user",
            "Customer
Web user",
            "Person",
        );
        let person_svg = paint::fragment(&person, &lib);
        assert!(person_svg.contains(
            r#"<text x="88" y="55" data-detail="system" data-y-system="59" data-y-service="52" data-y-detail="55">Customer</text>"#
        ));
        assert!(person_svg.contains(
            r#"<text x="88" y="69" font-size="10" data-detail="service" data-y-service="66" data-y-detail="69">Person · Web user</text>"#
        ));
        assert!(!person_svg.contains(r#"data-detail="detail""#));
    }

    #[test]
    fn scene_exposes_semantic_zoom_and_layered_c4_symbols() {
        let mut boundary = card("shop", "Storefront", "Boundary").size(320., 180.);
        boundary.position = FlowPoint::new(0., 0.);
        let mut container = card(
            "api",
            "Orders API
Rust
Handles orders",
            "Container",
        );
        container.parent_id = Some("shop".into());
        container.position = FlowPoint::new(40., 60.);
        let diagram = diagram_with(vec![boundary, container], vec![]);
        let scene = scene::describe(&diagram, "semantic");
        assert_eq!(
            scene["semanticZoom"]["systemMax"],
            json!(gpui_flow::SEMANTIC_SYSTEM_MAX_ZOOM)
        );
        assert_eq!(
            scene["semanticZoom"]["serviceMax"],
            json!(gpui_flow::SEMANTIC_SERVICE_MAX_ZOOM)
        );
        assert!((scene["semanticZoom"]["systemMax"].as_f64().unwrap() - 0.55).abs() < 1e-6);
        assert!((scene["semanticZoom"]["serviceMax"].as_f64().unwrap() - 0.90).abs() < 1e-6);
        let nodes = scene["nodes"].as_array().unwrap();
        let card = nodes.iter().find(|n| n["id"] == "api").unwrap();
        let symbol = card["symbol"].as_str().unwrap();
        assert!(symbol.contains(
            r#"data-detail="system" data-y-system="49" data-y-service="41" data-y-detail="37">Orders API</text>"#
        ));
        assert!(symbol.contains(
            r#"data-detail="service" data-y-service="55" data-y-detail="51">Container · Rust</text>"#
        ));
        assert!(symbol.contains(r#"data-detail="detail">Handles orders</text>"#));
        let boundary = nodes.iter().find(|n| n["id"] == "shop").unwrap();
        assert!(
            boundary["symbol"]
                .as_str()
                .unwrap()
                .contains(r#"data-detail="system""#)
        );
    }

    #[test]
    fn boundary_collapse_proxies_edges_updates_scene_and_round_trips() {
        let mut group = card("group", "Storefront", "Boundary").size(480., 320.);
        group.position = FlowPoint::new(0., 0.);
        group.stroke_color = Some(0x147eba);
        let mut a = card("a", "Web app", "rectangle");
        a.parent_id = Some("group".into());
        a.position = FlowPoint::new(40., 60.);
        let mut b = card("b", "Orders API", "rectangle");
        b.parent_id = Some("group".into());
        b.position = FlowPoint::new(240., 60.);
        let mut out = card("out", "Payments", "rectangle");
        out.position = FlowPoint::new(720., 60.);
        let mut diagram = diagram_with(
            vec![group, a, b, out],
            vec![
                gpui_flow::FlowEdge::new("internal", "a", "b"),
                gpui_flow::FlowEdge::new("external", "a", "out"),
            ],
        );
        let layout = |collapsed: Value| -> Layout {
            serde_json::from_value(json!({
                "revision": "test",
                "positions": {},
                "collapsed": collapsed
            }))
            .unwrap()
        };
        let baseline_connections = scene::connections(&diagram);
        let baseline = scene::describe(&diagram, "boundary");
        let boundary_node = baseline["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "group")
            .unwrap();
        assert_eq!(boundary_node["collapsed"], json!(false));
        assert_eq!(boundary_node["childCount"], json!(2));
        assert_eq!(boundary_node["proxyCount"], json!(0));
        assert_eq!(
            scene::visibility(&diagram)["group"],
            json!({"hidden": false, "userHidden": false, "locked": false, "pinned": false, "collapsed": false, "z": -1, "parent": null, "label": "Storefront", "linkPage": null, "linkEditable": true, "textEditable": true, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": true, "childCount": 2, "proxyCount": 0, "frame": {"padding": 24, "gap": gpui_flow::DEFAULT_FRAME_GAP, "title": "inline", "background": "tinted", "reflow": "none", "fill": null, "stroke": 0x147eba}, "resize": {"minWidth": 160.0, "minHeight": 96.0, "maxWidth": null, "maxHeight": null, "ratio": false}})
        );
        assert_eq!(
            scene::visibility(&diagram)["a"],
            json!({"hidden": false, "userHidden": false, "locked": false, "pinned": false, "collapsed": false, "z": 0, "parent": "group", "label": "Web app", "linkPage": null, "linkEditable": true, "textEditable": true, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": true, "appearance": {"fill": null, "stroke": null, "style": {"stroke_width": null, "opacity": 100, "radius": null}, "sketch": false}, "resolved": {"fill": 14478079, "stroke": 2504530, "style": {"stroke_width": null, "opacity": 100, "radius": null}, "sketch": false}, "handles": [{"id": null, "handle_type": "Target", "position": "Left", "is_connectable": true, "max_connections": null, "color": null}, {"id": null, "handle_type": "Source", "position": "Right", "is_connectable": true, "max_connections": null, "color": null}], "portsEditable": true})
        );
        assert!(scene::highlight(&mut diagram, "external").unwrap()["endpoints"].is_object());

        let changed = diagram
            .apply_layout(layout(json!({"group": true})))
            .unwrap();
        assert_eq!(changed, vec![0, 1, 2]);
        let state = &diagram.state;
        let group = state.get_node(&"group".into()).unwrap();
        assert!(group.collapsed);
        assert_eq!(
            group.dimensions(),
            (
                gpui_flow::COLLAPSED_BOUNDARY_WIDTH,
                gpui_flow::COLLAPSED_BOUNDARY_HEIGHT
            )
        );
        assert_eq!(group.expanded_size, Some((480., 320.)));
        assert!(state.get_node(&"a".into()).unwrap().hidden);
        assert!(state.get_node(&"b".into()).unwrap().hidden);
        let internal = state.edges.iter().find(|e| e.id == "internal").unwrap();
        assert!(internal.hidden);
        let external = state.edges.iter().find(|e| e.id == "external").unwrap();
        assert!(!external.hidden);
        assert!(state.is_edge_proxied(external));

        let collapsed_scene = scene::describe(&diagram, "boundary");
        let boundary_node = collapsed_scene["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "group")
            .unwrap();
        assert_eq!(boundary_node["collapsed"], json!(true));
        assert_eq!(boundary_node["childCount"], json!(2));
        assert_eq!(boundary_node["proxyCount"], json!(1));
        let boundary_symbol = boundary_node["symbol"].as_str().unwrap();
        assert!(boundary_symbol.contains("Storefront</text>"));
        assert!(boundary_symbol.contains("2 items · 1 link</text>"));
        let child = collapsed_scene["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "a")
            .unwrap();
        assert!(child["symbol"].is_string());
        assert!(child["editableLabel"].is_boolean());
        assert_eq!(
            scene::visibility(&diagram),
            json!({
                "group": {"hidden": false, "userHidden": false, "locked": false, "pinned": false, "collapsed": true, "z": -1, "parent": null, "label": "Storefront", "linkPage": null, "linkEditable": true, "textEditable": true, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": true, "childCount": 2, "proxyCount": 1, "frame": {"padding": 24, "gap": gpui_flow::DEFAULT_FRAME_GAP, "title": "inline", "background": "tinted", "reflow": "none", "fill": null, "stroke": 0x147eba}, "resize": {"minWidth": 160.0, "minHeight": 96.0, "maxWidth": null, "maxHeight": null, "ratio": false}},
                "a": {"hidden": true, "userHidden": false, "locked": false, "pinned": false, "collapsed": false, "z": 0, "parent": "group", "label": "Web app", "linkPage": null, "linkEditable": false, "textEditable": false, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": false, "handles": [{"id": null, "handle_type": "Target", "position": "Left", "is_connectable": true, "max_connections": null, "color": null}, {"id": null, "handle_type": "Source", "position": "Right", "is_connectable": true, "max_connections": null, "color": null}], "portsEditable": false},
                "b": {"hidden": true, "userHidden": false, "locked": false, "pinned": false, "collapsed": false, "z": 0, "parent": "group", "label": "Orders API", "linkPage": null, "linkEditable": false, "textEditable": false, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": false, "handles": [{"id": null, "handle_type": "Target", "position": "Left", "is_connectable": true, "max_connections": null, "color": null}, {"id": null, "handle_type": "Source", "position": "Right", "is_connectable": true, "max_connections": null, "color": null}], "portsEditable": false},
                "out": {"hidden": false, "userHidden": false, "locked": false, "pinned": false, "collapsed": false, "z": 0, "parent": null, "label": "Payments", "linkPage": null, "linkEditable": true, "textEditable": true, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": true, "appearance": {"fill": null, "stroke": null, "style": {"stroke_width": null, "opacity": 100, "radius": null}, "sketch": false}, "resolved": {"fill": 14478079, "stroke": 2504530, "style": {"stroke_width": null, "opacity": 100, "radius": null}, "sketch": false}, "handles": [{"id": null, "handle_type": "Target", "position": "Left", "is_connectable": true, "max_connections": null, "color": null}, {"id": null, "handle_type": "Source", "position": "Right", "is_connectable": true, "max_connections": null, "color": null}], "portsEditable": true},
                "components": [],
                "designSystem": {}
            })
        );
        let collapsed_connections = scene::connections(&diagram);
        assert_ne!(collapsed_connections, baseline_connections);
        let highlighted = scene::highlight(&mut diagram, "external").unwrap();
        assert!(highlighted["endpoints"].is_null());
        let symbols = scene::symbols(&diagram, &changed);
        assert!(
            symbols["group"]
                .as_str()
                .unwrap()
                .contains("2 items · 1 link</text>")
        );
        assert!(symbols["a"].is_string());
        assert!(symbols["b"].is_string());
        assert!(symbols.get("out").is_none());

        let saved = Drawing::snapshot(&diagram.state, &diagram.assets)
            .encode()
            .unwrap();
        let mut reopened = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        assert_eq!(scene::visibility(&reopened), scene::visibility(&diagram));
        let group = reopened.state.get_node(&"group".into()).unwrap();
        assert!(group.collapsed);
        assert_eq!(group.expanded_size, Some((480., 320.)));
        assert!(reopened.state.get_node(&"a".into()).unwrap().hidden);
        assert!(reopened.state.get_node(&"b".into()).unwrap().hidden);
        assert!(
            reopened
                .state
                .edges
                .iter()
                .find(|e| e.id == "internal")
                .unwrap()
                .hidden
        );
        let external = reopened
            .state
            .edges
            .iter()
            .find(|e| e.id == "external")
            .unwrap();
        assert!(!external.hidden);
        assert!(reopened.state.is_edge_proxied(external));

        let expanded = reopened
            .apply_layout(layout(json!({"group": false})))
            .unwrap();
        assert_eq!(expanded, vec![0, 1, 2]);
        let group = reopened.state.get_node(&"group".into()).unwrap();
        assert!(!group.collapsed);
        assert_eq!(group.dimensions(), (480., 320.));
        assert_eq!(group.expanded_size, None);
        assert!(!reopened.state.get_node(&"a".into()).unwrap().hidden);
        assert!(!reopened.state.get_node(&"b".into()).unwrap().hidden);
        assert!(reopened.state.edges.iter().all(|e| !e.hidden));
        assert!(
            reopened
                .state
                .edges
                .iter()
                .all(|e| !reopened.state.is_edge_proxied(e))
        );
        assert_eq!(
            scene::visibility(&reopened)["group"],
            json!({"hidden": false, "userHidden": false, "locked": false, "pinned": false, "collapsed": false, "z": -1, "parent": null, "label": "Storefront", "linkPage": null, "linkEditable": true, "textEditable": true, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": true, "childCount": 2, "proxyCount": 0, "frame": {"padding": 24, "gap": gpui_flow::DEFAULT_FRAME_GAP, "title": "inline", "background": "tinted", "reflow": "none", "fill": null, "stroke": 0x147eba}, "resize": {"minWidth": 160.0, "minHeight": 96.0, "maxWidth": null, "maxHeight": null, "ratio": false}})
        );
        let reopened_scene = scene::describe(&reopened, "boundary");
        let boundary_node = reopened_scene["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "group")
            .unwrap();
        assert_eq!(boundary_node["collapsed"], json!(false));
        assert!(
            boundary_node["symbol"]
                .as_str()
                .unwrap()
                .contains(r#"data-detail="system">Storefront</text>"#)
        );
        assert!(scene::highlight(&mut reopened, "external").unwrap()["endpoints"].is_object());
    }

    #[test]
    fn boundary_collapse_rejects_invalid_batches_atomically_and_non_draw_boards() {
        let mut outer = card("outer", "Outer", "Boundary").size(640., 420.);
        outer.position = FlowPoint::new(0., 0.);
        let mut inner = card("inner", "Inner", "Boundary").size(280., 180.);
        inner.parent_id = Some("outer".into());
        inner.position = FlowPoint::new(40., 60.);
        let mut deep = card("deep", "Deep", "rectangle");
        deep.parent_id = Some("inner".into());
        deep.position = FlowPoint::new(80., 110.);
        let mut out = card("out", "Out", "rectangle");
        out.position = FlowPoint::new(760., 60.);
        let mut diagram = diagram_with(
            vec![outer, inner, deep, out],
            vec![gpui_flow::FlowEdge::new("link", "deep", "out")],
        );
        let layout = |value: Value| -> Layout {
            serde_json::from_value(json!({
                "revision": "test",
                "positions": {},
                "collapsed": value
            }))
            .unwrap()
        };
        let before_nodes = diagram.state.nodes.clone();
        let before_edges = diagram.state.edges.clone();
        for invalid in [
            json!({"outer": true, "deep": true}),
            json!({"outer": true, "missing": true}),
            json!({"missing": false}),
            json!({"deep": false}),
        ] {
            assert!(diagram.apply_layout(layout(invalid)).is_err());
            assert_eq!(diagram.state.nodes, before_nodes);
            assert_eq!(diagram.state.edges, before_edges);
        }
        let with_move: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {"out": {"x": 123., "y": 45.}},
            "collapsed": {"outer": true, "deep": true}
        }))
        .unwrap();
        assert!(diagram.apply_layout(with_move).is_err());
        assert_eq!(diagram.state.nodes, before_nodes);
        assert_eq!(diagram.state.edges, before_edges);

        let changed = diagram
            .apply_layout(layout(json!({"outer": true, "inner": true})))
            .unwrap();
        assert!(changed.contains(&0));
        assert!(diagram.state.get_node(&"outer".into()).unwrap().collapsed);
        let inner = diagram.state.get_node(&"inner".into()).unwrap();
        assert!(inner.collapsed);
        assert!(inner.hidden);
        assert!(diagram.state.get_node(&"deep".into()).unwrap().hidden);

        let nodes = diagram.state.nodes.clone();
        let edges = diagram.state.edges.clone();
        assert!(
            diagram
                .apply_layout(layout(json!({"inner": false})))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, nodes);
        assert_eq!(diagram.state.edges, edges);

        let expanded = diagram
            .apply_layout(layout(json!({"outer": false, "inner": false})))
            .unwrap();
        assert!(expanded.contains(&0));
        assert!(!diagram.state.get_node(&"outer".into()).unwrap().collapsed);
        let inner = diagram.state.get_node(&"inner".into()).unwrap();
        assert!(!inner.collapsed);
        assert!(!inner.hidden);
        assert!(!diagram.state.get_node(&"deep".into()).unwrap().hidden);
        assert!(!diagram.state.is_edge_proxied(&diagram.state.edges[0]));

        for board in [Board::Builder, Board::Mindmap] {
            let mut other = Diagram {
                board,
                state: FlowState::new(vec![], vec![]),
                assets: Library::new(),
                pages: Vec::new(),
                active_page: formats::DEFAULT_PAGE_ID.to_owned(),
                revision: String::new(),
            };
            let error = other
                .apply_layout(layout(json!({"outer": true})))
                .unwrap_err();
            assert_eq!(error, "Boundary collapse requires a Draw document");
            assert!(other.state.nodes.is_empty());
        }
    }

    #[test]
    fn layer_edits_apply_atomically_persist_and_enforce_locks() {
        let mut group = card("group", "Group", "Boundary").size(420., 280.);
        group.position = FlowPoint::new(0., 0.);
        group.z_index = -5;
        let mut inner = card("inner", "Inner", "Boundary").size(240., 180.);
        inner.parent_id = Some("group".into());
        inner.position = FlowPoint::new(30., 40.);
        inner.z_index = -3;
        let mut a = card("a", "Alpha", "rectangle");
        a.position = FlowPoint::new(40., 60.);
        let mut b = card("b", "Beta", "rectangle");
        b.position = FlowPoint::new(300., 60.);
        let mut c = card("c", "Gamma\nPostgreSQL", "SystemDb");
        c.position = FlowPoint::new(700., 60.);
        let mut diagram = diagram_with(
            vec![group, inner, a, b, c],
            vec![gpui_flow::FlowEdge::new("link", "a", "c")],
        );
        let layout = |body: Value| -> Layout {
            let mut value = json!({"revision": "test", "positions": {}});
            if let Some(fields) = body.as_object() {
                for (key, item) in fields {
                    value[key] = item.clone();
                }
            }
            serde_json::from_value(value).unwrap()
        };

        let changed = diagram
            .apply_layout(layout(json!({
                "user_hidden": {"b": true},
                "locked": {"a": true},
                "z_indices": {"c": 7, "group": -8, "inner": -4},
                "parents": {"b": "group", "c": "inner"}
            })))
            .unwrap();
        assert!(changed.contains(&1));
        assert!(changed.contains(&3));
        let state = &diagram.state;
        let b_node = state.get_node(&"b".into()).unwrap();
        assert!(b_node.user_hidden && b_node.hidden);
        assert_eq!(b_node.parent_id.as_deref(), Some("group"));
        assert!(state.get_node(&"a".into()).unwrap().locked);
        assert_eq!(state.get_node(&"c".into()).unwrap().z_index, 7);
        assert_eq!(
            state.get_node(&"c".into()).unwrap().parent_id.as_deref(),
            Some("inner")
        );
        assert_eq!(state.get_node(&"group".into()).unwrap().z_index, -8);
        assert_eq!(state.get_node(&"inner".into()).unwrap().z_index, -4);
        assert!(state.get_node(&"group".into()).unwrap().dimensions().0 > 420.);

        let described = diagram.describe("layers");
        let described_nodes = described["nodes"].as_array().unwrap();
        let b_json = described_nodes.iter().find(|n| n["id"] == "b").unwrap();
        assert_eq!(b_json["user_hidden"], json!(true));
        let a_json = described_nodes.iter().find(|n| n["id"] == "a").unwrap();
        assert_eq!(a_json["locked"], json!(true));

        let scene = scene::describe(&diagram, "layers");
        let scene_nodes = scene["nodes"].as_array().unwrap();
        let b_scene = scene_nodes.iter().find(|n| n["id"] == "b").unwrap();
        assert_eq!(b_scene["userHidden"], json!(true));
        assert_eq!(b_scene["locked"], json!(false));
        assert!(
            b_scene["symbol"]
                .as_str()
                .is_some_and(|svg| svg.contains("Beta"))
        );
        let a_scene = scene_nodes.iter().find(|n| n["id"] == "a").unwrap();
        assert_eq!(a_scene["locked"], json!(true));
        assert_eq!(a_scene["editableLabel"], json!(false));
        assert!(a_scene["appearance"].is_null());
        assert!(
            a_scene["symbol"]
                .as_str()
                .unwrap()
                .contains(r#"data-lock="1""#)
        );
        let visibility = scene::visibility(&diagram);
        assert_eq!(
            visibility["b"],
            json!({"hidden": true, "userHidden": true, "locked": false, "pinned": false, "collapsed": false, "z": 0, "parent": "group", "label": "Beta", "linkPage": null, "linkEditable": false, "textEditable": false, "textStyle": {}, "semanticRole": null, "componentId": null, "componentName": null, "componentOverrides": {}, "componentEditable": false, "handles": [{"id": null, "handle_type": "Target", "position": "Left", "is_connectable": true, "max_connections": null, "color": null}, {"id": null, "handle_type": "Source", "position": "Right", "is_connectable": true, "max_connections": null, "color": null}], "portsEditable": false})
        );
        assert_eq!(visibility["c"]["z"], json!(7));
        assert_eq!(visibility["c"]["parent"], json!("inner"));

        let mut locked_boundary = card("locked-group", "Locked group", "Boundary").locked(true);
        locked_boundary.position = FlowPoint::new(0., 0.);
        let boundary_svg = paint::fragment(&locked_boundary, &diagram.assets);
        assert!(boundary_svg.contains(r#"data-lock="1""#));
        locked_boundary.collapsed = true;
        let collapsed_svg = paint::fragment_with_counts(&locked_boundary, &diagram.assets, 2, 1);
        assert!(collapsed_svg.contains(r#"data-lock="1""#));

        let saved = Drawing::snapshot(&diagram.state, &diagram.assets)
            .encode()
            .unwrap();
        let reopened = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        let state = &reopened.state;
        assert!(state.get_node(&"b".into()).unwrap().user_hidden);
        assert!(state.get_node(&"b".into()).unwrap().hidden);
        assert!(state.get_node(&"a".into()).unwrap().locked);
        assert_eq!(state.get_node(&"c".into()).unwrap().z_index, 7);
        assert_eq!(
            state.get_node(&"c".into()).unwrap().parent_id.as_deref(),
            Some("inner")
        );

        let snapshot_nodes = diagram.state.nodes.clone();
        let snapshot_edges = diagram.state.edges.clone();
        for bad in [
            json!({"user_hidden": {"missing": true}}),
            json!({"z_indices": {"a": 3}}),
            json!({"parents": {"a": "inner"}}),
            json!({"z_indices": {"inner": 0}}),
            json!({"z_indices": {"c": -1}}),
            json!({"parents": {"c": "a"}}),
            json!({"parents": {"inner": "inner"}}),
            json!({"parents": {"b": "missing"}}),
            json!({"parents": {"group": "inner", "inner": "group"}}),
            json!({"user_hidden": {"b": false}, "z_indices": {"inner": 0}}),
            json!({"positions": {"a": {"x": 90., "y": 90.}}, "user_hidden": {"a": true}}),
            json!({"labels": {"a": {"text": "Nope"}}}),
            json!({"sizes": {"a": [220., 120.]}}),
        ] {
            assert!(
                diagram.apply_layout(layout(bad)).is_err(),
                "expected layer batch rejection"
            );
            assert_eq!(diagram.state.nodes, snapshot_nodes);
            assert_eq!(diagram.state.edges, snapshot_edges);
        }

        diagram
            .apply_layout(layout(json!({"locked": {"group": true}})))
            .unwrap();
        let locked_group_nodes = diagram.state.nodes.clone();
        let locked_group_edges = diagram.state.edges.clone();
        assert!(
            diagram
                .apply_layout(layout(json!({
                    "collapsed": {"group": true},
                    "user_hidden": {"c": true}
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, locked_group_nodes);
        assert_eq!(diagram.state.edges, locked_group_edges);

        assert!(
            diagram
                .apply_layout(layout(json!({
                    "locked": {"a": false},
                    "positions": {"a": {"x": 120., "y": 90.}}
                })))
                .is_ok()
        );
        let a = diagram.state.get_node(&"a".into()).unwrap();
        assert!(!a.locked);
        assert_eq!(a.position, FlowPoint::new(120., 90.));

        for board in [Board::Builder, Board::Mindmap] {
            let mut other = Diagram {
                board,
                state: FlowState::new(vec![card("x", "X", "rectangle")], vec![]),
                assets: Library::new(),
                pages: Vec::new(),
                active_page: formats::DEFAULT_PAGE_ID.to_owned(),
                revision: String::new(),
            };
            for body in [
                json!({"user_hidden": {"x": true}}),
                json!({"locked": {"x": true}}),
                json!({"z_indices": {"x": 1}}),
                json!({"parents": {"x": null}}),
            ] {
                let error = other.apply_layout(layout(body)).unwrap_err();
                assert_eq!(error, "Layer edits require a Draw document");
            }
        }
    }

    #[test]
    fn reparenting_boundaries_keeps_nested_z_order_and_expands_parent() {
        let mut outer = card("outer", "Outer", "Boundary").size(240., 180.);
        outer.position = FlowPoint::new(0., 0.);
        outer.z_index = -1;
        let mut inner = card("inner", "Inner", "Boundary").size(180., 120.);
        inner.position = FlowPoint::new(500., 260.);
        inner.z_index = -1;
        let mut diagram = diagram_with(vec![outer, inner], vec![]);
        let layout: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {},
            "parents": {"inner": "outer"}
        }))
        .unwrap();
        let changed = diagram.apply_layout(layout).unwrap();
        assert!(changed.contains(&0));
        assert!(changed.contains(&1));
        let outer = diagram.state.get_node(&"outer".into()).unwrap();
        let inner = diagram.state.get_node(&"inner".into()).unwrap();
        assert_eq!(inner.parent_id.as_deref(), Some("outer"));
        assert!(outer.z_index < inner.z_index && inner.z_index < 0);
        assert_eq!((outer.z_index, inner.z_index), (-2, -1));
        assert_eq!(outer.position, FlowPoint::new(0., 0.));
        assert!(outer.dimensions().0 >= 500. + 180. + 24.);
        assert!(outer.dimensions().1 >= 260. + 120. + 24.);
    }

    #[test]
    fn obstacle_aware_routing_detours_respects_manual_bends_and_keeps_insertion() {
        let mut a = card("a", "Orders API", "Container").size(160., 80.);
        a.position = FlowPoint::new(0., 100.);
        let mut b = card("b", "Orders DB", "ContainerDb").size(160., 80.);
        b.position = FlowPoint::new(260., 100.);
        let mut c = card("c", "Stripe API", "System_Ext").size(160., 80.);
        c.position = FlowPoint::new(520., 100.);
        let mut edge = gpui_flow::FlowEdge::new("e1", "a", "c").label("Charge");
        crate::spaces::architecture::formats::connector(&mut edge);
        let mut diagram = diagram_with(vec![a, b, c], vec![edge]);

        // Automatic SmoothStep route must detour above or below intermediate card `b` (y: 100..180).
        let bounds = gpui_flow::edges::edge_world_bounds(&diagram.state, &diagram.state.edges[0])
            .expect("edge bounds");
        assert!(
            bounds.min_y < 95. || bounds.max_y > 185.,
            "expected obstacle-aware detour around middle card, got y={}..{}",
            bounds.min_y,
            bounds.max_y
        );
        let svg_auto = crate::web::scene::connections(&diagram);
        assert!(svg_auto.contains("data-edge-id=\"e1\""));
        // Center of middle card must NOT hit the detoured connector.
        assert_eq!(
            gpui_flow::edges::hit_test_edges(&diagram.state, 340., 140., 6.),
            None
        );

        // Adding a manual bend through (340, 140) must be respected verbatim.
        let bend_layout: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {},
            "edge_routes": {
                "e1": {
                    "edge_type": {"SmoothStep": {"border_radius": 8.0, "offset": 18.0}},
                    "waypoints": [{"x": 340.0, "y": 140.0}]
                }
            }
        }))
        .unwrap();
        diagram.apply_layout(bend_layout).unwrap();
        assert_eq!(
            gpui_flow::edges::hit_test_edges(&diagram.state, 340., 140., 4.),
            Some("e1".into())
        );
        let svg_manual = crate::web::scene::connections(&diagram);
        assert!(
            svg_manual.contains("L 340 140"),
            "manual waypoint must remain verbatim in SVG: {svg_manual}"
        );

        // Clearing manual bends restores obstacle avoidance immediately.
        let clear_layout: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {},
            "edge_routes": {
                "e1": {
                    "edge_type": {"SmoothStep": {"border_radius": 8.0, "offset": 18.0}},
                    "waypoints": []
                }
            }
        }))
        .unwrap();
        diagram.apply_layout(clear_layout).unwrap();
        assert_eq!(
            gpui_flow::edges::hit_test_edges(&diagram.state, 340., 140., 6.),
            None
        );

        // Dragging an eligible standalone basic shape onto a direct connector must still
        // detect insertion cleanly (obstacle avoidance ignores the dragged candidate).
        let mut s1 = card("s1", "Start", "rectangle").size(140., 70.);
        s1.position = FlowPoint::new(0., 360.);
        let mut s2 = card("s2", "End", "rectangle").size(140., 70.);
        s2.position = FlowPoint::new(420., 360.);
        let mut mid = card("mid", "Check", "diamond").size(120., 70.);
        mid.position = FlowPoint::new(220., 360.);
        let mut link = gpui_flow::FlowEdge::new("e2", "s1", "s2").label("Next");
        crate::spaces::architecture::formats::connector(&mut link);
        let mut insert_diagram = diagram_with(vec![s1, s2, mid], vec![link]);
        let probe: crate::spaces::architecture::insertion::Probe =
            serde_json::from_value(json!({"node": "mid", "zoom": 1.0})).unwrap();
        let preview = probe.preview(&mut insert_diagram.state);
        assert!(
            preview.is_some(),
            "insertion probe must still hit connector through dragged candidate"
        );
    }

    #[test]
    fn connector_label_layouts_apply_atomically_and_validate() {
        use gpui_flow::{EdgeLabel, EdgeLabelPlacement, EdgeType, FlowEdge};
        let edge = FlowEdge::new("e", "a", "b")
            .edge_type(EdgeType::Straight)
            .label("Primary");
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 500., 0.)], vec![edge]);
        let parse = |value: Value| -> Layout { serde_json::from_value(value).unwrap() };
        let edit = parse(json!({
            "revision":"test","positions":{},
            "edge_label_layouts":{"e":{
                "label":"Primary",
                "placement":{"t":0.3,"offset_x":5.0,"offset_y":-4.0},
                "extra_labels":[
                    {"id":"lbl-1","text":"1:N","t":0.22},
                    {"id":"lbl-2","text":"HTTPS","t":0.78,"offset_x":10.0,"offset_y":-6.0},
                    {"id":"lbl-blank","text":"   ","t":0.5}
                ]
            }}
        }));
        diagram.apply_layout(edit).unwrap();
        let e = &diagram.state.edges[0];
        assert_eq!(e.label.as_deref(), Some("Primary"));
        assert_eq!(
            e.label_placement,
            Some(EdgeLabelPlacement {
                t: 0.3,
                offset_x: 5.0,
                offset_y: -4.0
            })
        );
        assert_eq!(e.extra_labels.len(), 2);
        assert_eq!(e.extra_labels[0], EdgeLabel::new("lbl-1", "1:N", 0.22));
        let mut second = EdgeLabel::new("lbl-2", "HTTPS", 0.78);
        second.offset_x = 10.0;
        second.offset_y = -6.0;
        assert_eq!(e.extra_labels[1], second);

        // Clearing the primary label also drops its placement; blank extras are dropped.
        let update = parse(json!({
            "revision":"test","positions":{},
            "edge_label_layouts":{"e":{
                "label":null,
                "placement":{"t":0.4},
                "extra_labels":[
                    {"id":"lbl-2","text":"gRPC","t":0.78,"offset_x":10.0,"offset_y":-6.0},
                    {"id":"lbl-3","text":"","t":0.5}
                ]
            }}
        }));
        diagram.apply_layout(update).unwrap();
        let e = &diagram.state.edges[0];
        assert_eq!(e.label, None);
        assert_eq!(e.label_placement, None);
        assert_eq!(e.extra_labels.len(), 1);
        assert_eq!(e.extra_labels[0].id, "lbl-2");
        assert_eq!(e.extra_labels[0].text, "gRPC");

        let clear = parse(json!({
            "revision":"test","positions":{},
            "edge_label_layouts":{"e":{
                "label":"Back",
                "extra_labels":[{"id":"lbl-2","text":" ","t":0.78}]
            }}
        }));
        diagram.apply_layout(clear).unwrap();
        let e = &diagram.state.edges[0];
        assert_eq!(e.label.as_deref(), Some("Back"));
        assert_eq!(e.label_placement, None);
        assert!(e.extra_labels.is_empty());

        let before_nodes = diagram.state.nodes.clone();
        let before_edges = diagram.state.edges.clone();
        let too_many: Vec<Value> = (0..=gpui_flow::MAX_EDGE_EXTRA_LABELS)
            .map(|i| json!({"id":format!("lbl-{i}"),"text":"X","t":0.5}))
            .collect();
        let invalid = [
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"Bad","extra_labels":too_many}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"Bad","extra_labels":[
                    {"id":"lbl-1","text":"A","t":0.22},
                    {"id":"lbl-1","text":"B","t":0.78}
                ]}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"Okay","extra_labels":[
                    {"id":"","text":"No id","t":0.5}
                ]}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"bad\nlabel","extra_labels":[]}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"Okay","extra_labels":[
                    {"id":"lbl-1","text":"bad\nextra","t":0.22}
                ]}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"Okay","placement":{"t":2.0},"extra_labels":[]}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"e":{"label":"Okay","extra_labels":[
                    {"id":"lbl-1","text":"X","t":0.5,"offset_x":500.0}
                ]}}
            }),
            json!({
                "revision":"test","positions":{"a":{"x":50.,"y":10.}},
                "edge_label_layouts":{"unknown":{"label":"Ghost"}}
            }),
        ];
        for invalid in invalid {
            assert!(diagram.apply_layout(parse(invalid)).is_err());
            assert_eq!(diagram.state.nodes, before_nodes);
            assert_eq!(diagram.state.edges, before_edges);
        }
        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder
                .apply_layout(parse(json!({
                    "revision":"test","positions":{},
                    "edge_label_layouts":{"e":{"label":"Nope"}}
                })))
                .unwrap_err(),
            "Connector labels require a Draw document"
        );
    }

    #[test]
    fn label_drag_preview_projects_snaps_and_updates_svg() {
        use gpui_flow::{EdgeLabel, EdgeType, FlowEdge, FlowPoint, MarkerType};
        let mut edge = FlowEdge::new("e", "a", "b")
            .edge_type(EdgeType::Straight)
            .label("Primary")
            .extra_labels(vec![EdgeLabel::new("lbl-1", "1:N", 0.78)]);
        edge.marker_end = MarkerType::None;
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 400., 0.)], vec![edge]);
        let anchor = gpui_flow::edges::edge_label_anchor(
            &diagram.state,
            &diagram.state.edges[0],
            0.5,
            0.,
            0.,
        )
        .unwrap();
        assert!((anchor.y - 44.).abs() < 0.01);
        let before = scene::connections(&diagram);
        let snapped = diagram
            .preview_label_drag(LabelDragProbe {
                edge: "e".into(),
                target: "primary".into(),
                point: FlowPoint::new(anchor.x, anchor.y + 5.),
            })
            .unwrap();
        assert_eq!(snapped["edge"], "e");
        assert_eq!(snapped["target"], "primary");
        assert!(snapped["placement"]["t"].as_f64().is_some());
        assert!(snapped["placement"]["offset_x"].is_null());
        assert!(snapped["placement"]["offset_y"].is_null());
        assert!((snapped["x"].as_f64().unwrap() - f64::from(anchor.x)).abs() < 0.01);
        assert!((snapped["y"].as_f64().unwrap() - f64::from(anchor.y)).abs() < 0.01);

        let moved = diagram
            .preview_label_drag(LabelDragProbe {
                edge: "e".into(),
                target: "lbl-1".into(),
                point: FlowPoint::new(360., 120.),
            })
            .unwrap();
        assert_eq!(moved["target"], "lbl-1");
        let t = moved["placement"]["t"].as_f64().unwrap();
        assert!((0.05..=0.95).contains(&t));
        let after = scene::connections(&diagram);
        assert_ne!(before, after);
        let placed = gpui_flow::edges::layout_edge_labels(&diagram.state);
        let extra = placed
            .iter()
            .find(|label| {
                label.edge_id == "e"
                    && label.target == gpui_flow::EdgeLabelTarget::Extra("lbl-1".into())
            })
            .unwrap();
        assert!((moved["x"].as_f64().unwrap() - f64::from(extra.center.x)).abs() < 0.01);
        assert!((moved["y"].as_f64().unwrap() - f64::from(extra.center.y)).abs() < 0.01);
        assert!((extra.center.x - 360.).abs() < 0.01);
        assert!((extra.center.y - 120.).abs() < 0.01);

        for bad in [
            LabelDragProbe {
                edge: "missing".into(),
                target: "primary".into(),
                point: anchor,
            },
            LabelDragProbe {
                edge: "e".into(),
                target: "unknown".into(),
                point: anchor,
            },
            LabelDragProbe {
                edge: "e".into(),
                target: "primary".into(),
                point: FlowPoint::new(f32::NAN, 0.),
            },
        ] {
            assert!(diagram.preview_label_drag(bad).is_err());
        }
    }

    #[test]
    fn edge_pick_returns_primary_and_extra_label_targets() {
        use gpui_flow::{EdgeLabel, EdgeLabelPlacement, EdgeType, FlowEdge};
        let mut edge = FlowEdge::new("e", "a", "b")
            .edge_type(EdgeType::Straight)
            .label("Primary")
            .label_placement(EdgeLabelPlacement {
                t: 0.25,
                offset_x: 0.,
                offset_y: 0.,
            })
            .extra_labels(vec![EdgeLabel::new("lbl-1", "1:N", 0.78)]);
        edge.marker_end = gpui_flow::MarkerType::None;
        let diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 600., 0.)], vec![edge]);
        let placed = gpui_flow::edges::layout_edge_labels(&diagram.state);
        assert_eq!(placed.len(), 2);
        for (label, expected) in placed.iter().zip(["primary", "lbl-1"]) {
            let hit = diagram
                .pick_edge(EdgePick {
                    point: label.center,
                    zoom: 1.,
                })
                .unwrap();
            assert_eq!(hit["id"], "e");
            assert_eq!(hit["labelTarget"], expected);
            assert_eq!(hit["center"], json!(label.center));
        }
        let route = gpui_flow::edges::edge_label_anchor(
            &diagram.state,
            &diagram.state.edges[0],
            0.5,
            0.,
            0.,
        )
        .unwrap();
        let line = diagram
            .pick_edge(EdgePick {
                point: route,
                zoom: 1.,
            })
            .unwrap();
        assert_eq!(line["id"], "e");
        assert!(line["labelTarget"].is_null());
    }

    #[test]
    fn scene_highlight_exposes_laid_out_labels_and_describe_limits_extra_labels() {
        use gpui_flow::{EdgeLabel, EdgeLabelPlacement, EdgeType, FlowEdge};
        let mut edge = FlowEdge::new("e", "a", "b")
            .edge_type(EdgeType::Straight)
            .label("Primary")
            .label_placement(EdgeLabelPlacement {
                t: 0.25,
                offset_x: 12.0,
                offset_y: -8.0,
            })
            .extra_labels(vec![
                EdgeLabel::new("lbl-1", "1:N", 0.78),
                EdgeLabel::new("lbl-2", "HTTPS", 0.5),
            ]);
        edge.marker_end = gpui_flow::MarkerType::None;
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 700., 0.)], vec![edge]);
        let described = scene::describe(&diagram, "drawing");
        assert_eq!(
            described["maxExtraLabels"],
            json!(gpui_flow::MAX_EDGE_EXTRA_LABELS)
        );
        let placed = gpui_flow::edges::layout_edge_labels(&diagram.state);
        let highlighted = scene::highlight(&mut diagram, "e").unwrap();
        let labels = highlighted["labels"].as_array().unwrap();
        assert_eq!(labels.len(), 3);
        let ids: Vec<&str> = labels
            .iter()
            .map(|label| label["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["primary", "lbl-1", "lbl-2"]);
        let mut boxes = Vec::new();
        for (item, placed) in labels.iter().zip(&placed) {
            assert_eq!(item["text"].as_str(), Some(placed.text.as_ref()));
            let x = item["x"].as_f64().unwrap() as f32;
            let y = item["y"].as_f64().unwrap() as f32;
            assert!((x - placed.center.x).abs() < 0.01);
            assert!((y - placed.center.y).abs() < 0.01);
            assert!((item["t"].as_f64().unwrap() as f32 - placed.t).abs() < 0.001);
            let w = (item["text"].as_str().unwrap().chars().count() as f32 * 7.2 + 18.0).max(28.0);
            let h = 22.0;
            boxes.push((x - w * 0.5, y - h * 0.5, x + w * 0.5, y + h * 0.5));
        }
        assert_eq!(labels[0]["offset_x"].as_f64().unwrap(), 12.0);
        assert_eq!(labels[0]["offset_y"].as_f64().unwrap(), -8.0);
        assert_eq!(labels[1]["offset_x"].as_f64().unwrap(), 0.0);
        assert_eq!(labels[1]["offset_y"].as_f64().unwrap(), 0.0);
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                assert!(
                    !(a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1),
                    "labels {i} and {j} overlap"
                );
            }
        }
    }

    #[test]
    fn expanded_trunks_round_trip_through_layout_save_and_reject_invalid_atomically() {
        let edges = vec![
            gpui_flow::FlowEdge::new("e1", "a", "b").edge_type(gpui_flow::EdgeType::Straight),
            gpui_flow::FlowEdge::new("e2", "a", "b").edge_type(gpui_flow::EdgeType::Straight),
        ];
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 500., 0.)], edges);
        let trunk_id = gpui_flow::edges::detect_trunks(&diagram.state).remove(0).id;
        assert_eq!(trunk_id, "trunk::a::b::right::left");
        let default = diagram.describe("default");
        assert_eq!(default["expanded_trunks"], json!([]));
        assert_eq!(default["trunks"][0]["id"], json!(trunk_id));
        assert_eq!(default["trunks"][0]["edgeIds"], json!(["e1", "e2"]));
        assert_eq!(default["trunks"][0]["expanded"], json!(false));
        assert_eq!(default["trunks"][0]["count"], json!(2));
        assert_eq!(default["trunks"][0]["bidirectional"], json!(false));
        assert!(default["trunks"][0]["badge"]["x"].is_number());
        assert!(default["trunks"][0]["badge"]["y"].is_number());

        let layout = |trunks: Value| -> Layout {
            serde_json::from_value(json!({
                "revision": "test",
                "positions": {},
                "expanded_trunks": trunks
            }))
            .unwrap()
        };
        assert!(
            diagram
                .apply_layout(layout(json!([trunk_id.clone()])))
                .unwrap()
                .is_empty()
        );
        assert!(diagram.state.is_trunk_expanded(&trunk_id));
        let expanded = diagram.describe("expanded");
        assert_eq!(expanded["expanded_trunks"], json!([trunk_id]));
        assert_eq!(expanded["trunks"][0]["expanded"], json!(true));

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trunks.json");
        diagram.save(&path).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("\"expanded_trunks\""));
        let reopened = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reopened.state.expanded_trunks, vec![trunk_id.clone()]);
        assert!(reopened.state.is_trunk_expanded(&trunk_id));

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder
                .apply_layout(layout(json!(["trunk::a::b::right::left"])))
                .unwrap_err(),
            "Expanded trunks require a Draw document"
        );
        assert!(builder.state.expanded_trunks.is_empty());

        let before = diagram.state.expanded_trunks.clone();
        let too_many: Vec<String> = (0..=gpui_flow::MAX_EXPANDED_TRUNKS)
            .map(|i| format!("trunk::{i}"))
            .collect();
        for invalid in [
            json!([""]),
            json!(["trunk\nid"]),
            json!(["x".repeat(gpui_flow::MAX_TRUNK_ID_LEN + 1)]),
            json!([trunk_id.clone(), trunk_id.clone()]),
            json!(too_many),
        ] {
            assert!(diagram.apply_layout(layout(invalid)).is_err());
            assert_eq!(diagram.state.expanded_trunks, before);
        }

        let conflicting: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {"missing": {"x": 12., "y": 24.}},
            "expanded_trunks": [trunk_id.clone()]
        }))
        .unwrap();
        assert!(diagram.apply_layout(conflicting).is_err());
        assert_eq!(diagram.state.expanded_trunks, before);

        let collapse_conflict: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {"missing": {"x": 12., "y": 24.}},
            "expanded_trunks": []
        }))
        .unwrap();
        assert!(diagram.apply_layout(collapse_conflict).is_err());
        assert_eq!(diagram.state.expanded_trunks, before);
        assert!(diagram.state.is_trunk_expanded(&trunk_id));

        assert!(diagram.apply_layout(layout(json!([]))).unwrap().is_empty());
        assert!(diagram.state.expanded_trunks.is_empty());
    }

    #[test]
    fn scene_trunks_and_bridges_follow_expanded_layout_and_highlight_lanes() {
        let straight = |id: &str, source: &str, target: &str| {
            gpui_flow::FlowEdge::new(id, source, target)
                .edge_type(gpui_flow::EdgeType::Straight)
                .floating(true)
        };
        let mut diagram = diagram_with(
            vec![
                shape("a", 0., 0.),
                shape("b", 500., 0.),
                shape("c1", 290., -200.),
                shape("c2", 290., 250.),
            ],
            vec![
                straight("t1", "a", "b"),
                straight("t2", "a", "b"),
                straight("t3", "a", "b"),
                straight("cross", "c1", "c2"),
            ],
        );
        let described = scene::describe(&diagram, "trunks");
        assert_eq!(described["expanded_trunks"], json!([]));
        let payload = scene::trunks(&diagram);
        assert_eq!(payload.len(), 1);
        assert_eq!(payload[0]["id"], json!("trunk::a::b::right::left"));
        assert_eq!(payload[0]["edgeIds"], json!(["t1", "t2", "t3"]));
        assert_eq!(payload[0]["expanded"], json!(false));
        assert_eq!(payload[0]["count"], json!(3));
        assert_eq!(payload[0]["bidirectional"], json!(false));
        assert_eq!(described["trunks"], json!(payload));

        let collapsed = scene::connections(&diagram);
        assert_eq!(collapsed.matches("data-trunk-id=").count(), 1);
        assert_eq!(collapsed.matches(r#"data-bridges="1""#).count(), 1);
        assert!(collapsed.contains(r#"data-trunk-id="trunk::a::b::right::left""#));
        assert!(collapsed.contains(r#"data-trunk-count="3""#));
        assert!(collapsed.contains(r#"data-trunk-expanded="0""#));
        assert!(collapsed.contains("data-trunk-badge"));

        let collapsed_highlight = scene::highlight(&mut diagram, "t2").unwrap();
        assert!(collapsed_highlight["center"]["x"].is_number());
        assert!(collapsed_highlight["endpoints"]["source"]["x"].is_number());
        assert!(collapsed_highlight["svg"].as_str().is_some());

        let layout: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": {},
            "expanded_trunks": ["trunk::a::b::right::left"]
        }))
        .unwrap();
        diagram.apply_layout(layout).unwrap();
        assert!(diagram.state.is_trunk_expanded("trunk::a::b::right::left"));
        let expanded_payload = scene::trunks(&diagram);
        assert_eq!(expanded_payload[0]["expanded"], json!(true));
        assert_eq!(
            scene::describe(&diagram, "expanded")["expanded_trunks"],
            json!(["trunk::a::b::right::left"])
        );

        let expanded = scene::connections(&diagram);
        assert!(!expanded.contains("data-trunk-id"));
        assert!(!expanded.contains("data-trunk-badge"));
        assert_eq!(expanded.matches(r#"<g data-edge-id=""#).count(), 4);
        assert_eq!(expanded.matches(r#"data-bridges="1""#).count(), 3);
        for id in ["t1", "t2", "t3"] {
            assert!(
                expanded.contains(&format!(r#"<g data-edge-id="{id}" data-bridges="1">"#)),
                "missing bridged lane for {id}: {expanded}"
            );
        }

        let mut lane_ys = Vec::new();
        for index in 0..diagram.state.edges.len() {
            let edge = diagram.state.edges[index].clone();
            if !edge.id.as_ref().starts_with('t') {
                continue;
            }
            let ((sx, sy), _, (tx, ty), _) =
                gpui_flow::edges::resolved_edge_endpoints(&diagram.state, &edge).unwrap();
            let source = diagram.state.viewport.screen_to_flow(sx, sy);
            let target = diagram.state.viewport.screen_to_flow(tx, ty);
            lane_ys.push(source.y);
            let point = gpui_flow::FlowPoint::new((source.x + target.x) * 0.5, source.y);
            let hit = diagram.pick_edge(EdgePick { point, zoom: 1. }).unwrap();
            assert_eq!(hit["id"], json!(edge.id));

            let highlighted = scene::highlight(&mut diagram, edge.id.as_ref()).unwrap();
            let got_source = &highlighted["endpoints"]["source"];
            let got_target = &highlighted["endpoints"]["target"];
            assert!((got_source["x"].as_f64().unwrap() - f64::from(source.x)).abs() < 0.01);
            assert!((got_source["y"].as_f64().unwrap() - f64::from(source.y)).abs() < 0.01);
            assert!((got_target["x"].as_f64().unwrap() - f64::from(target.x)).abs() < 0.01);
            assert!((got_target["y"].as_f64().unwrap() - f64::from(target.y)).abs() < 0.01);
        }
        lane_ys.sort_by(|a, b| a.total_cmp(b));
        assert_eq!(lane_ys.len(), 3);
        for pair in lane_ys.windows(2) {
            assert!((pair[1] - pair[0] - gpui_flow::TRUNK_LANE_GAP).abs() < 0.1);
        }
    }

    #[test]
    fn pinned_and_layout_constraints_apply_atomically_and_refresh_symbols() {
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 320., 120.)], vec![]);
        let before = scene::symbols(&diagram, &[0])["a"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(!before.contains(r#"data-pin="1""#));
        let painted = diagram
            .apply_layout(layout_edit(json!({
                "pinned": {"a": true},
                "layout_constraints": [constraint_value("lc-1", "a", "b", "left_of")]
            })))
            .unwrap();
        assert_eq!(painted, vec![0]);
        assert!(diagram.state.nodes[0].pinned);
        assert!(!diagram.state.nodes[1].pinned);
        assert_eq!(diagram.state.layout_constraints.len(), 1);
        let after = scene::symbols(&diagram, &[0])["a"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(after.contains(r#"data-pin="1""#));

        let described = diagram.describe("draw");
        assert_eq!(described["nodes"][0]["pinned"], json!(true));
        assert_eq!(described["nodes"][1]["pinned"], json!(false));
        assert_eq!(
            described["layout_constraints"],
            json!(diagram.state.layout_constraints)
        );
        let scene_json = scene::describe(&diagram, "draw");
        assert_eq!(
            scene_json["layout_constraints"],
            json!(diagram.state.layout_constraints)
        );
        assert_eq!(scene_json["constraintKinds"].as_array().unwrap().len(), 7);
        assert_eq!(scene_json["nodes"][0]["pinned"], json!(true));

        let saved = Drawing::snapshot(&diagram.state, &diagram.assets)
            .encode()
            .unwrap();
        let mut reloaded = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        assert_eq!(
            reloaded.state.layout_constraints,
            diagram.state.layout_constraints
        );
        assert!(reloaded.state.nodes[0].pinned);
        assert_eq!(scene::visibility(&reloaded)["a"]["pinned"], json!(true));

        let painted = reloaded
            .apply_layout(layout_edit(json!({"pinned": {"a": false}})))
            .unwrap();
        assert_eq!(painted, vec![0]);
        let unpinned = scene::symbols(&reloaded, &[0])["a"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(!unpinned.contains(r#"data-pin="1""#));
        assert!(!reloaded.state.nodes[0].pinned);
    }

    #[test]
    fn locked_nodes_reject_pinning_and_invalid_updates_roll_back_atomically() {
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 300., 80.)], vec![]);
        diagram.state.nodes[1].locked = true;
        diagram.state.rebuild_lookup();
        let err = diagram
            .apply_layout(layout_edit(json!({"pinned": {"b": true}})))
            .unwrap_err();
        assert_eq!(err, "Layer b is locked");
        assert!(!diagram.state.nodes[1].pinned);

        diagram.state.nodes[1].locked = false;
        diagram.state.rebuild_lookup();
        let before_nodes = diagram.state.nodes.clone();
        let err = diagram
            .apply_layout(layout_edit(json!({
                "locked": {"b": true},
                "pinned": {"b": true}
            })))
            .unwrap_err();
        assert_eq!(err, "Layer b is locked");
        assert_eq!(diagram.state.nodes, before_nodes);

        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "positions": {"a": {"x": 500.0, "y": 400.0}},
                    "pinned": {"a": true},
                    "layout_constraints": [constraint_value("lc-bad", "a", "missing", "left_of")]
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before_nodes);
        assert!(diagram.state.layout_constraints.is_empty());

        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "positions": {"a": {"x": 500.0, "y": 400.0}},
                    "pinned": {"a": true},
                    "layout_constraints": [
                        constraint_value("lc-1", "a", "b", "left_of"),
                        constraint_value("lc-1", "b", "a", "above")
                    ]
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before_nodes);
        assert!(diagram.state.layout_constraints.is_empty());

        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "layout_constraints": [constraint_value("lc-self", "a", "a", "left_of")]
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before_nodes);
        assert!(diagram.state.layout_constraints.is_empty());

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![shape("x", 0., 0.)], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder
                .apply_layout(layout_edit(json!({"pinned": {"x": true}})))
                .unwrap_err(),
            "Layout pins require a Draw document"
        );
        assert_eq!(
            builder
                .apply_layout(layout_edit(json!({"layout_constraints": []})))
                .unwrap_err(),
            "Layout constraints require a Draw document"
        );
    }

    #[test]
    fn removing_nodes_prunes_dangling_constraints_unless_constraints_are_explicit() {
        let mut diagram = diagram_with(
            vec![shape("web-a", 0., 0.), shape("web-b", 300., 0.)],
            vec![],
        );
        diagram
            .apply_layout(layout_edit(json!({
                "layout_constraints": [constraint_value("lc-1", "web-a", "web-b", "left_of")]
            })))
            .unwrap();
        assert_eq!(diagram.state.layout_constraints.len(), 1);
        diagram
            .apply_layout(layout_edit(json!({"remove_nodes": ["web-a"]})))
            .unwrap();
        assert!(!diagram.state.nodes.iter().any(|n| n.id == "web-a"));
        assert!(diagram.state.layout_constraints.is_empty());

        let mut explicit = diagram_with(
            vec![shape("web-a", 0., 0.), shape("web-b", 300., 0.)],
            vec![],
        );
        let before = explicit.state.nodes.clone();
        let err = explicit
            .apply_layout(layout_edit(json!({
                "remove_nodes": ["web-a"],
                "layout_constraints": [constraint_value("lc-1", "web-a", "web-b", "left_of")]
            })))
            .unwrap_err();
        assert_eq!(err, "Layout constraint references an unknown node");
        assert_eq!(explicit.state.nodes, before);
        assert!(explicit.state.layout_constraints.is_empty());
    }

    #[test]
    fn presentation_frames_validate_round_trip_rollback_and_prune_dangling_references() {
        let frame = |id: &str| {
            json!({
                "id": id,
                "title": "Request journey",
                "notes": "Follow the request",
                "viewport": {"x": 12.0, "y": -8.0, "zoom": 1.25},
                "target_node": "b",
                "reveal_nodes": ["a", "b"],
                "progressive": true,
                "journey_edges": ["e"]
            })
        };
        let mut diagram = diagram_with(
            vec![shape("a", 0., 0.), shape("b", 320., 0.)],
            vec![gpui_flow::FlowEdge::new("e", "a", "b")],
        );
        let default_saved = Drawing::snapshot(&diagram.state, &diagram.assets)
            .encode()
            .unwrap();
        assert!(!default_saved.contains("presentation_frames"));
        assert_eq!(diagram.describe("draw")["presentation_frames"], json!([]));
        assert_eq!(
            scene::describe(&diagram, "draw")["presentation_frames"],
            json!([])
        );

        diagram
            .apply_layout(layout_edit(json!({
                "presentation_frames": [frame("slide-1")]
            })))
            .unwrap();
        assert_eq!(diagram.state.presentation_frames.len(), 1);
        assert_eq!(
            diagram.describe("draw")["presentation_frames"],
            json!(diagram.state.presentation_frames)
        );
        assert_eq!(
            scene::describe(&diagram, "draw")["presentation_frames"],
            json!(diagram.state.presentation_frames)
        );
        assert_eq!(
            scene::describe(&diagram, "draw")["maxPresentationFrames"],
            json!(32)
        );
        assert_eq!(
            scene::describe(&diagram, "draw")["presentationHopDurationMs"],
            json!(1150)
        );
        assert_eq!(
            scene::describe(&diagram, "draw")["presentationLoopPauseMs"],
            json!(350)
        );

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("presentation.json");
        diagram.save(&path).unwrap();
        let reloaded = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(
            reloaded.state.presentation_frames,
            diagram.state.presentation_frames
        );

        let saved = diagram.state.presentation_frames.clone();
        let nodes_before = diagram.state.nodes.clone();
        let err = diagram
            .apply_layout(layout_edit(json!({
                "positions": {"a": {"x": 420.0, "y": 0.0}},
                "presentation_frames": [{
                    "id": "slide-bad",
                    "title": "Broken",
                    "reveal_nodes": ["missing"]
                }]
            })))
            .unwrap_err();
        assert_eq!(err, "Presentation frame references an unknown node");
        assert_eq!(diagram.state.presentation_frames, saved);
        assert_eq!(diagram.state.nodes, nodes_before);

        let err = diagram
            .apply_layout(layout_edit(json!({
                "positions": {"a": {"x": 420.0, "y": 0.0}},
                "presentation_frames": [{
                    "id": "slide-bad",
                    "title": "Broken",
                    "journey_edges": ["missing"]
                }]
            })))
            .unwrap_err();
        assert_eq!(err, "Presentation frame references an unknown edge");
        assert_eq!(diagram.state.presentation_frames, saved);
        assert_eq!(diagram.state.nodes, nodes_before);

        for bad in [
            json!([frame("slide-1"), frame("slide-1")]),
            json!([{"id": "slide-bad", "title": "", "reveal_nodes": ["a"]}]),
            json!([{"id": "slide-bad", "title": "Broken", "target_node": "missing"}]),
        ] {
            assert!(
                diagram
                    .apply_layout(layout_edit(json!({
                        "positions": {"a": {"x": 420.0, "y": 0.0}},
                        "presentation_frames": bad
                    })))
                    .is_err()
            );
            assert_eq!(diagram.state.presentation_frames, saved);
            assert_eq!(diagram.state.nodes, nodes_before);
        }

        let removable_frame = |id: &str| {
            json!({
                "id": id,
                "title": "Removable journey",
                "target_node": "web-b",
                "reveal_nodes": ["web-a", "web-b"],
                "progressive": true,
                "journey_edges": ["e"]
            })
        };
        let mut pruning = diagram_with(
            vec![shape("web-a", 0., 0.), shape("web-b", 320., 0.)],
            vec![gpui_flow::FlowEdge::new("e", "web-a", "web-b")],
        );
        pruning
            .apply_layout(layout_edit(json!({
                "presentation_frames": [removable_frame("slide-1")]
            })))
            .unwrap();
        pruning
            .apply_layout(layout_edit(json!({"remove_edges": ["e"]})))
            .unwrap();
        assert!(
            pruning.state.presentation_frames[0]
                .journey_edges
                .is_empty()
        );
        assert_eq!(
            pruning.state.presentation_frames[0].reveal_nodes,
            vec![
                gpui_flow::NodeId::from("web-a"),
                gpui_flow::NodeId::from("web-b")
            ]
        );
        pruning
            .apply_layout(layout_edit(json!({"remove_nodes": ["web-a"]})))
            .unwrap();
        assert_eq!(
            pruning.state.presentation_frames[0].reveal_nodes,
            vec![gpui_flow::NodeId::from("web-b")]
        );

        let mut explicit = diagram_with(
            vec![shape("web-a", 0., 0.), shape("web-b", 320., 0.)],
            vec![gpui_flow::FlowEdge::new("e", "web-a", "web-b")],
        );
        let frames = explicit
            .apply_layout(layout_edit(json!({
                "presentation_frames": [removable_frame("slide-1")]
            })))
            .unwrap();
        assert!(frames.is_empty());
        let before_nodes = explicit.state.nodes.clone();
        let before_frames = explicit.state.presentation_frames.clone();
        let err = explicit
            .apply_layout(layout_edit(json!({
                "remove_edges": ["e"],
                "remove_nodes": ["web-a"],
                "presentation_frames": [removable_frame("slide-2")]
            })))
            .unwrap_err();
        assert_eq!(err, "Presentation frame references an unknown node");
        assert_eq!(explicit.state.nodes, before_nodes);
        assert_eq!(explicit.state.presentation_frames, before_frames);

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![shape("x", 0., 0.)], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder
                .apply_layout(layout_edit(json!({"presentation_frames": []})))
                .unwrap_err(),
            "Presentation frames require a Draw document"
        );
        assert_eq!(
            builder
                .apply_layout(layout_edit(json!({"generate_presentation": true})))
                .unwrap_err(),
            "Presentation generation requires a Draw document"
        );
    }

    #[test]
    fn preview_layout_honors_pins_and_constraints_and_reports_constraints_applied() {
        let mut diagram = diagram_with(
            vec![
                shape("a", 0., 0.),
                shape("b", 360., 240.),
                shape("c", 720., 80.),
            ],
            vec![],
        );
        let offset = FlowPoint::new(-320., 180.);
        let constraints = vec![
            gpui_flow::LayoutConstraint::new(
                "lc-left",
                "a",
                "b",
                gpui_flow::ConstraintKind::LeftOf,
            ),
            gpui_flow::LayoutConstraint::new(
                "lc-offset",
                "b",
                "c",
                gpui_flow::ConstraintKind::RelativeOffset,
            )
            .with_offset(offset),
        ];
        diagram
            .apply_layout(layout_edit(json!({
                "pinned": {"c": true},
                "layout_constraints": serde_json::to_value(&constraints).unwrap(),
            })))
            .unwrap();
        let baseline = diagram.state.nodes.clone();
        let pinned_pos = diagram.state.get_node(&"c".into()).unwrap().position;
        for preset in gpui_flow::LayoutPreset::ALL {
            diagram.state.nodes = baseline.clone();
            diagram.state.rebuild_lookup();
            diagram.state.sync_boundary_collapse();
            let (_painted, preview) = diagram
                .preview_layout(LayoutPreviewProbe { preset })
                .unwrap();
            assert_eq!(preview["constraintsApplied"], json!(2));
            assert_eq!(preview["preset"], json!(preset.id()));
            assert!(!preview["positions"].as_object().unwrap().contains_key("c"));
            let c = diagram.state.get_node(&"c".into()).unwrap();
            assert_eq!(c.position, pinned_pos, "{preset:?}: pinned node moved");
            let a = diagram.state.get_node(&"a".into()).unwrap();
            let b = diagram.state.get_node(&"b".into()).unwrap();
            let (aw, _) = a.dimensions();
            assert!(
                a.position.x + aw <= b.position.x + 0.5,
                "{preset:?}: left_of violated"
            );
            let (bx, by) = (b.position.x - c.position.x, b.position.y - c.position.y);
            assert!(
                (bx - offset.x).abs() <= 0.5 && (by - offset.y).abs() <= 0.5,
                "{preset:?}: relative offset {bx},{by} vs {offset:?}"
            );
        }
    }

    #[test]
    fn layout_preview_is_deterministic_for_all_presets_and_keeps_locked_nodes_pinned() {
        let mut group = card("group", "Storefront", "Boundary").size(120., 80.);
        group.position = FlowPoint::new(0., 0.);
        let mut a = card("a", "Web app", "rectangle");
        a.parent_id = Some("group".into());
        a.position = FlowPoint::new(12., 24.);
        let mut b = card("b", "Orders API", "rectangle");
        b.parent_id = Some("group".into());
        b.position = FlowPoint::new(420., 260.);
        let mut locked = card("locked", "Pinned", "rectangle");
        locked.locked = true;
        locked.position = FlowPoint::new(640., 90.);
        let mut diagram = diagram_with(
            vec![group, a, b, locked],
            vec![gpui_flow::FlowEdge::new("link", "a", "b")],
        );
        let baseline = diagram.state.nodes.clone();
        let locked_position = diagram.state.get_node(&"locked".into()).unwrap().position;
        let baseline_symbol = scene::symbols(&diagram, &[0])["group"].clone();
        for preset in gpui_flow::LayoutPreset::ALL {
            diagram.state.nodes = baseline.clone();
            diagram.state.rebuild_lookup();
            diagram.state.sync_boundary_collapse();
            let (painted, first) = diagram
                .preview_layout(LayoutPreviewProbe { preset })
                .unwrap();
            assert_eq!(first["preset"], json!(preset.id()));
            assert!(
                first["movedCount"].as_u64().unwrap() > 0,
                "{preset:?} should move nodes"
            );
            assert!(
                painted.contains(&0),
                "{preset:?} should repaint resized boundary"
            );
            let sizes = first["sizes"].as_object().unwrap();
            assert!(sizes.contains_key("group"), "{preset:?}: {sizes:?}");
            let (width, height) = diagram
                .state
                .get_node(&"group".into())
                .unwrap()
                .dimensions();
            assert!(
                width > 120. || height > 80.,
                "{preset:?} did not resize boundary: {width}x{height}"
            );
            assert_eq!(sizes["group"], json!([width, height]));
            assert!(
                !first["positions"]
                    .as_object()
                    .unwrap()
                    .contains_key("locked")
            );
            assert_eq!(
                diagram.state.get_node(&"locked".into()).unwrap().position,
                locked_position
            );
            let symbol = scene::symbols(&diagram, &painted)["group"].clone();
            assert_ne!(
                symbol, baseline_symbol,
                "{preset:?} symbol should reflect resized boundary"
            );
            assert!(
                symbol
                    .as_str()
                    .unwrap()
                    .contains(&format!("{width} {height}"))
            );

            diagram.state.nodes = baseline.clone();
            diagram.state.rebuild_lookup();
            diagram.state.sync_boundary_collapse();
            let (second_painted, second) = diagram
                .preview_layout(LayoutPreviewProbe { preset })
                .unwrap();
            assert_eq!(second_painted, painted);
            assert_eq!(first, second);
        }
        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![shape("x", 0., 0.)], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert_eq!(
            builder
                .preview_layout(LayoutPreviewProbe {
                    preset: gpui_flow::LayoutPreset::Grid,
                })
                .unwrap_err(),
            "Layouts are only supported in Draw"
        );
    }

    #[test]
    fn layout_apply_batch_resizes_boundaries_round_trips_and_rejects_locked_or_collapsed() {
        let mut group = card("group", "Storefront", "Boundary").size(120., 80.);
        group.position = FlowPoint::new(0., 0.);
        let mut a = card("a", "Web app", "rectangle");
        a.parent_id = Some("group".into());
        a.position = FlowPoint::new(20., 30.);
        let mut b = card("b", "Orders API", "rectangle");
        b.parent_id = Some("group".into());
        b.position = FlowPoint::new(500., 320.);
        let mut diagram = diagram_with(vec![group, a, b], vec![]);
        let baseline = diagram.state.nodes.clone();
        let (_, preview) = diagram
            .preview_layout(LayoutPreviewProbe {
                preset: gpui_flow::LayoutPreset::Horizontal,
            })
            .unwrap();
        let group_size = preview["sizes"]["group"].as_array().unwrap().clone();
        assert!(group_size.len() == 2);

        diagram.state.nodes = baseline;
        diagram.state.rebuild_lookup();
        diagram.state.sync_boundary_collapse();
        let layout: Layout = serde_json::from_value(json!({
            "revision": "test",
            "positions": preview["positions"],
            "sizes": preview["sizes"],
        }))
        .unwrap();
        let changed = diagram.apply_layout(layout).unwrap();
        assert!(changed.contains(&0));
        let group = diagram.state.get_node(&"group".into()).unwrap();
        assert_eq!(
            group.dimensions(),
            (
                group_size[0].as_f64().unwrap() as f32,
                group_size[1].as_f64().unwrap() as f32
            )
        );
        for (id, point) in preview["positions"].as_object().unwrap() {
            let node = diagram.state.get_node(&id.as_str().into()).unwrap();
            assert!((node.position.x - point["x"].as_f64().unwrap() as f32).abs() < 0.01);
            assert!((node.position.y - point["y"].as_f64().unwrap() as f32).abs() < 0.01);
        }

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let revision = diagram.save(&path).unwrap();
        let reopened = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reopened.revision, revision);
        let reopened_group = reopened.state.get_node(&"group".into()).unwrap();
        assert_eq!(reopened_group.dimensions(), group.dimensions());
        let reopened_layout: Layout = serde_json::from_value(json!({
            "revision": reopened.revision,
            "positions": {},
            "sizes": {"group": [40., 10.]},
        }))
        .unwrap();
        let mut clampable = reopened;
        clampable.apply_layout(reopened_layout).unwrap();
        assert_eq!(
            clampable
                .state
                .get_node(&"group".into())
                .unwrap()
                .dimensions(),
            (160., 96.)
        );

        let mut locked = card("locked", "Locked", "Boundary")
            .locked(true)
            .size(320., 180.);
        locked.position = FlowPoint::new(0., 0.);
        let mut locked_diagram = diagram_with(vec![locked], vec![]);
        let error = locked_diagram
            .apply_layout(
                serde_json::from_value(json!({
                    "revision": "test",
                    "positions": {},
                    "sizes": {"locked": [400., 260.]},
                }))
                .unwrap(),
            )
            .unwrap_err();
        assert_eq!(error, "Layer locked is locked");

        let mut collapsed = card("group", "Group", "Boundary").size(320., 180.);
        collapsed.position = FlowPoint::new(0., 0.);
        let mut collapsed_diagram = diagram_with(vec![collapsed], vec![]);
        assert!(
            collapsed_diagram
                .state
                .set_boundary_collapsed("group", true)
        );
        let error = collapsed_diagram
            .apply_layout(
                serde_json::from_value(json!({
                    "revision": "test",
                    "positions": {},
                    "sizes": {"group": [400., 260.]},
                }))
                .unwrap(),
            )
            .unwrap_err();
        assert_eq!(error, "Invalid resize for group");
    }

    #[test]
    fn layout_patch_moves_hidden_descendants_with_collapsed_boundary() {
        let mut group = card("group", "Group", "Boundary").size(480., 320.);
        group.position = FlowPoint::new(0., 0.);
        let mut child = card("child", "Child", "rectangle");
        child.parent_id = Some("group".into());
        child.position = FlowPoint::new(80., 100.);
        let mut diagram = diagram_with(vec![group, child], vec![]);
        assert!(diagram.state.set_boundary_collapsed("group", true));
        assert!(diagram.state.get_node(&"child".into()).unwrap().hidden);
        diagram
            .apply_layout(
                serde_json::from_value(json!({
                    "revision": "test",
                    "positions": {"group": {"x": 50., "y": 30.}},
                }))
                .unwrap(),
            )
            .unwrap();
        assert_eq!(
            diagram.state.get_node(&"child".into()).unwrap().position,
            FlowPoint::new(130., 130.)
        );
    }

    #[test]
    fn frames_patch_applies_style_colours_and_auto_reflows_children() {
        let mut group = card("group", "Group", "Boundary").size(480., 320.);
        group.position = FlowPoint::new(0., 0.);
        let mut a = card("a", "A", "rectangle");
        a.parent_id = Some("group".into());
        a.position = FlowPoint::new(30., 50.);
        let mut b = card("b", "B", "rectangle");
        b.parent_id = Some("group".into());
        b.position = FlowPoint::new(260., 50.);
        let mut diagram = diagram_with(vec![group, a, b], vec![]);
        let (aw, ah) = diagram.state.get_node(&"a".into()).unwrap().dimensions();
        let (bw, bh) = diagram.state.get_node(&"b".into()).unwrap().dimensions();
        let changed = diagram
            .apply_layout(layout_edit(json!({
                "frames": {
                    "group": {
                        "padding": 40,
                        "gap": 12,
                        "title": "banner",
                        "background": "solid",
                        "reflow": "column",
                        "fill": 0x226698,
                        "stroke": 0x147565
                    }
                }
            })))
            .unwrap();
        let group = diagram.state.get_node(&"group".into()).unwrap();
        let expected_style = gpui_flow::FrameStyle {
            padding: 40,
            gap: 12,
            title: gpui_flow::FrameTitleStyle::Banner,
            background: gpui_flow::FrameBackground::Solid,
            reflow: gpui_flow::FrameReflow::Column,
        };
        assert_eq!(group.frame_style, expected_style);
        assert_eq!(group.fill_color, Some(0x226698));
        assert_eq!(group.stroke_color, Some(0x147565));
        let top = 38. + 40.;
        let a_node = diagram.state.get_node(&"a".into()).unwrap();
        let b_node = diagram.state.get_node(&"b".into()).unwrap();
        assert_eq!(a_node.position, FlowPoint::new(40., top));
        assert_eq!(b_node.position, FlowPoint::new(40., top + ah + 12.));
        assert_eq!(
            group.dimensions(),
            (aw.max(bw) + 80., top + ah + 12. + bh + 40.)
        );
        assert!(changed.contains(&0));
        assert!(changed.contains(&1));
        assert!(changed.contains(&2));

        let saved = Drawing::snapshot(&diagram.state, &diagram.assets)
            .encode()
            .unwrap();
        let reopened = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        assert_eq!(
            reopened
                .state
                .get_node(&"group".into())
                .unwrap()
                .frame_style,
            expected_style
        );
        let described = reopened.describe("frames");
        let group_json = described["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "group")
            .unwrap();
        assert_eq!(group_json["frame_style"]["background"], json!("solid"));
        assert_eq!(group_json["frame_style"]["title"], json!("banner"));

        let mut explicit = diagram_with(
            vec![
                {
                    let mut g = card("group", "Group", "Boundary").size(480., 320.);
                    g.position = FlowPoint::new(0., 0.);
                    g
                },
                {
                    let mut a = card("a", "A", "rectangle");
                    a.parent_id = Some("group".into());
                    a.position = FlowPoint::new(30., 50.);
                    a
                },
                {
                    let mut b = card("b", "B", "rectangle");
                    b.parent_id = Some("group".into());
                    b.position = FlowPoint::new(260., 50.);
                    b
                },
            ],
            vec![],
        );
        let before_b = explicit.state.get_node(&"b".into()).unwrap().position;
        explicit
            .apply_layout(layout_edit(json!({
                "positions": {"a": {"x": 300., "y": 120.}},
                "frames": {
                    "group": {
                        "padding": 40,
                        "gap": 12,
                        "title": "banner",
                        "background": "solid",
                        "reflow": "column"
                    }
                }
            })))
            .unwrap();
        assert_eq!(
            explicit.state.get_node(&"a".into()).unwrap().position,
            FlowPoint::new(300., 120.)
        );
        assert_eq!(
            explicit.state.get_node(&"b".into()).unwrap().position,
            before_b
        );
    }

    #[test]
    fn reflow_frames_width_constrained_wraps_and_nests_deepest_first() {
        let mut group = card("group", "Group", "Boundary")
            .size(500., 300.)
            .frame_style(gpui_flow::FrameStyle {
                padding: 24,
                gap: 20,
                title: gpui_flow::FrameTitleStyle::Inline,
                background: gpui_flow::FrameBackground::Tinted,
                reflow: gpui_flow::FrameReflow::Row,
            });
        group.position = FlowPoint::new(0., 0.);
        let mut children = Vec::new();
        for id in ["a", "b", "c"] {
            let mut child = card(id, id, "rectangle").size(160., 88.);
            child.parent_id = Some("group".into());
            child.position = FlowPoint::new(300., 300.);
            children.push(child);
        }
        let mut diagram = diagram_with(std::iter::once(group).chain(children).collect(), vec![]);
        diagram
            .apply_layout(layout_edit(json!({
                "reflow_frames": [{"id": "group", "constrain_width": 420.0}]
            })))
            .unwrap();
        let group = diagram.state.get_node(&"group".into()).unwrap();
        assert_eq!(group.position, FlowPoint::new(0., 0.));
        assert_eq!(group.dimensions(), (420., 276.));
        let a = diagram.state.get_node(&"a".into()).unwrap();
        let b = diagram.state.get_node(&"b".into()).unwrap();
        let c = diagram.state.get_node(&"c".into()).unwrap();
        assert_eq!(a.position, FlowPoint::new(24., 56.));
        assert_eq!(b.position, FlowPoint::new(204., 56.));
        assert_eq!(c.position, FlowPoint::new(24., 164.));

        let mut outer = card("outer", "Outer", "Boundary")
            .size(300., 300.)
            .frame_style(gpui_flow::FrameStyle {
                reflow: gpui_flow::FrameReflow::Column,
                ..Default::default()
            });
        outer.position = FlowPoint::new(0., 0.);
        let mut inner = card("inner", "Inner", "Boundary")
            .size(300., 200.)
            .frame_style(gpui_flow::FrameStyle {
                reflow: gpui_flow::FrameReflow::Column,
                ..Default::default()
            });
        inner.parent_id = Some("outer".into());
        inner.position = FlowPoint::new(0., 0.);
        let mut child = card("child", "Child", "rectangle").size(176., 88.);
        child.parent_id = Some("inner".into());
        child.position = FlowPoint::new(200., 150.);
        let mut nested = diagram_with(vec![outer, inner, child], vec![]);
        nested
            .apply_layout(layout_edit(json!({
                "reflow_frames": [{"id": "outer"}, {"id": "inner"}]
            })))
            .unwrap();
        let outer = nested.state.get_node(&"outer".into()).unwrap();
        let inner = nested.state.get_node(&"inner".into()).unwrap();
        let child = nested.state.get_node(&"child".into()).unwrap();
        assert_eq!(inner.dimensions(), (224., 168.));
        assert_eq!(outer.dimensions(), (272., 248.));
        assert_eq!(
            child.position,
            FlowPoint::new(inner.position.x + 24., inner.position.y + 56.)
        );
    }

    #[test]
    fn frame_patches_roll_back_atomically_on_locked_or_invalid_frames() {
        let mut locked = card("group", "Group", "Boundary").size(300., 200.);
        locked.position = FlowPoint::new(0., 0.);
        locked.locked = true;
        let mut shape_node = shape("a", 50., 50.);
        shape_node.position = FlowPoint::new(50., 50.);
        let mut diagram = diagram_with(vec![locked.clone(), shape_node], vec![]);
        let before = diagram.state.nodes.clone();
        let err = diagram
            .apply_layout(layout_edit(json!({
                "positions": {"a": {"x": 120., "y": 140.}},
                "frames": {
                    "group": {
                        "padding": 40,
                        "gap": 20,
                        "title": "inline",
                        "background": "tinted",
                        "reflow": "none"
                    }
                }
            })))
            .unwrap_err();
        assert_eq!(err, "Boundary group is locked");
        assert_eq!(diagram.state.nodes, before);

        let mut unlocked = locked.clone();
        unlocked.locked = false;
        let mut diagram = diagram_with(vec![unlocked, shape("a", 50., 50.)], vec![]);
        let before = diagram.state.nodes.clone();
        for (patch, needle) in [
            (
                json!({"padding": 200, "gap": 20, "title": "inline", "background": "tinted", "reflow": "none"}),
                "padding",
            ),
            (
                json!({"padding": 24, "gap": 2, "title": "inline", "background": "tinted", "reflow": "none"}),
                "gap",
            ),
            (
                json!({"padding": 24, "gap": 20, "title": "inline", "background": "tinted", "reflow": "none", "fill": 0x1000000}),
                "colour",
            ),
        ] {
            let err = diagram
                .apply_layout(layout_edit(json!({
                    "positions": {"a": {"x": 120., "y": 140.}},
                    "frames": {"group": patch}
                })))
                .unwrap_err();
            assert!(err.contains(needle), "{err}");
            assert_eq!(diagram.state.nodes, before);
        }
        let err = diagram
            .apply_layout(layout_edit(json!({
                "positions": {"a": {"x": 120., "y": 140.}},
                "frames": {"a": {"padding": 24, "gap": 20, "title": "inline", "background": "tinted", "reflow": "none"}}
            })))
            .unwrap_err();
        assert_eq!(err, "Node a is not a boundary");
        assert_eq!(diagram.state.nodes, before);

        let mut collapsed = card("group", "Group", "Boundary").size(320., 180.);
        collapsed.position = FlowPoint::new(0., 0.);
        let mut collapsed_diagram = diagram_with(vec![collapsed], vec![]);
        assert!(
            collapsed_diagram
                .state
                .set_boundary_collapsed("group", true)
        );
        let before = collapsed_diagram.state.nodes.clone();
        let err = collapsed_diagram
            .apply_layout(layout_edit(json!({
                "reflow_frames": [{"id": "group"}]
            })))
            .unwrap_err();
        assert_eq!(err, "Boundary group is collapsed");
        assert_eq!(collapsed_diagram.state.nodes, before);
        let err = collapsed_diagram
            .apply_layout(layout_edit(json!({
                "reflow_frames": [{"id": "group", "constrain_width": 0.0}]
            })))
            .unwrap_err();
        assert_eq!(err, "Boundary group is collapsed");
        assert_eq!(collapsed_diagram.state.nodes, before);

        let mut unlocked_collapsed = diagram_with(
            vec![{
                let mut g = card("group", "Group", "Boundary").size(320., 180.);
                g.position = FlowPoint::new(0., 0.);
                g
            }],
            vec![],
        );
        let err = unlocked_collapsed
            .apply_layout(layout_edit(json!({
                "reflow_frames": [{"id": "group", "constrain_width": -4.0}]
            })))
            .unwrap_err();
        assert_eq!(err, "Invalid frame width");

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        let err = builder
            .apply_layout(layout_edit(json!({
                "frames": {"group": {"padding": 24, "gap": 20, "title": "inline", "background": "tinted", "reflow": "none"}}
            })))
            .unwrap_err();
        assert_eq!(err, "Frame edits require a Draw document");
    }

    #[test]
    fn browser_frames_create_delete_expose_scene_metadata_and_reflow() {
        let mut diagram = diagram_with(vec![], vec![]);
        let changed = diagram
            .apply_layout(layout_edit(json!({
                "add_nodes": [{
                    "id": "frame-1",
                    "kind": "Boundary",
                    "position": {"x": 40., "y": 60.},
                    "text": "",
                    "sketch": false,
                    "frame": {
                        "padding": 40,
                        "gap": 12,
                        "title": "banner",
                        "background": "tinted",
                        "reflow": "none",
                        "fill": 0x226698,
                        "stroke": 0x147565
                    }
                }]
            })))
            .unwrap();
        assert_eq!(changed, vec![0]);
        let frame = diagram.state.get_node(&"frame-1".into()).unwrap();
        assert_eq!(frame.label, "Frame");
        assert_eq!(frame.dimensions(), (360., 240.));
        assert_eq!(frame.fill_color, Some(0x226698));
        assert_eq!(frame.stroke_color, Some(0x147565));
        assert_eq!(frame.frame_style.padding, 40);
        assert_eq!(frame.frame_style.gap, 12);
        assert_eq!(frame.frame_style.title, gpui_flow::FrameTitleStyle::Banner);

        let scene = scene::describe(&diagram, "browser-frame");
        let node = scene["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "frame-1")
            .unwrap();
        assert_eq!(
            node["frame"],
            json!({
                "padding": 40,
                "gap": 12,
                "title": "banner",
                "background": "tinted",
                "reflow": "none",
                "fill": 0x226698,
                "stroke": 0x147565
            })
        );
        assert_eq!(
            node["resize"],
            json!({
                "minWidth": 160.0,
                "minHeight": 96.0,
                "maxWidth": null,
                "maxHeight": null,
                "ratio": false
            })
        );
        let shapes = scene["slash"]["shapes"].as_array().unwrap();
        let frame_entry = shapes.iter().find(|s| s["id"] == "frame").unwrap();
        assert_eq!(frame_entry["title"], json!("Frame"));
        assert_eq!(frame_entry["kind"], json!("Boundary"));
        assert_eq!(frame_entry["width"], json!(360.0));
        assert_eq!(frame_entry["height"], json!(240.0));
        assert!(
            node["symbol"]
                .as_str()
                .unwrap()
                .contains("data-detail=\"system\">Frame</text>")
        );
        let described = diagram.describe("browser-frame");
        assert_eq!(
            described["nodes"][0]["frame_style"]["title"],
            json!("banner")
        );
        let visibility = scene::visibility(&diagram);
        assert_eq!(visibility["frame-1"]["frame"]["padding"], json!(40));
        assert_eq!(visibility["frame-1"]["resize"]["minWidth"], json!(160.0));

        diagram
            .apply_layout(layout_edit(json!({"remove_nodes": ["frame-1"]})))
            .unwrap();
        assert!(diagram.state.nodes.is_empty());

        diagram
            .apply_layout(layout_edit(json!({
                "add_nodes": [
                    {
                        "id": "frame-2",
                        "kind": "Boundary",
                        "position": {"x": 0., "y": 0.},
                        "text": "Container",
                        "sketch": false,
                        "frame": {
                            "padding": 40,
                            "gap": 12,
                            "title": "banner",
                            "background": "none",
                            "reflow": "none"
                        }
                    },
                    {
                        "id": "web-a",
                        "kind": "rectangle",
                        "position": {"x": 200., "y": 200.},
                        "size": [176., 88.],
                        "text": "A",
                        "sketch": false
                    }
                ]
            })))
            .unwrap();
        diagram
            .apply_layout(layout_edit(json!({"parents": {"web-a": "frame-2"}})))
            .unwrap();
        let frame = diagram.state.get_node(&"frame-2".into()).unwrap();
        assert_eq!(frame.dimensions(), (416., 328.));
        assert_eq!(
            diagram
                .state
                .get_node(&"web-a".into())
                .unwrap()
                .parent_id
                .as_deref(),
            Some("frame-2")
        );

        let before = diagram.state.nodes.clone();
        for (add, needle) in [
            (
                json!([{"id": "group-1", "kind": "Boundary", "position": {"x": 0., "y": 0.}, "size": [360., 240.], "text": "Frame", "sketch": false}]),
                "Invalid or duplicate node",
            ),
            (
                json!([{"id": "frame-bad", "kind": "Boundary", "position": {"x": 0., "y": 0.}, "text": "Frame", "sketch": false, "frame": {"padding": 200, "gap": 20, "title": "inline", "background": "tinted", "reflow": "none"}}]),
                "padding",
            ),
            (
                json!([{"id": "web-bad", "kind": "rectangle", "position": {"x": 0., "y": 0.}, "size": [176., 88.], "text": "Bad", "sketch": false, "frame": {"padding": 24, "gap": 20, "title": "inline", "background": "tinted", "reflow": "none"}}]),
                "Invalid frame style",
            ),
        ] {
            let err = diagram
                .apply_layout(layout_edit(json!({"add_nodes": add})))
                .unwrap_err();
            assert!(err.contains(needle), "{err}");
            assert_eq!(diagram.state.nodes, before);
        }
    }
    #[test]
    fn layout_cardinalities_validate_apply_and_roll_back_atomically() {
        use gpui_flow::{HandleDef, HandlePosition};

        let nodes = vec![
            shape("a", 0., 0.),
            shape("b", 300., 0.),
            shape("c", 600., 0.),
        ];
        let edges = vec![
            gpui_flow::FlowEdge::new("e1", "a", "b"),
            gpui_flow::FlowEdge::new("e2", "b", "c"),
        ];
        let mut diagram = diagram_with(nodes, edges);
        let edit = |source: Value, target: Value| -> Layout {
            layout_edit(json!({
                "positions": {"a": {"x": 42., "y": 50.}},
                "source_cardinalities": source,
                "target_cardinalities": target
            }))
        };
        diagram
            .apply_layout(edit(
                json!({"e1": "1", "e2": "0..*"}),
                json!({"e1": "0..1", "e2": "*"}),
            ))
            .unwrap();
        assert_eq!(
            diagram.state.edges[0].source_cardinality.as_deref(),
            Some("1")
        );
        assert_eq!(
            diagram.state.edges[0].target_cardinality.as_deref(),
            Some("0..1")
        );
        assert_eq!(
            diagram.state.edges[1].source_cardinality.as_deref(),
            Some("0..*")
        );
        assert_eq!(
            diagram.state.edges[1].target_cardinality.as_deref(),
            Some("*")
        );
        assert_eq!(diagram.state.nodes[0].position, FlowPoint::new(42., 50.));

        diagram
            .apply_layout(edit(
                json!({"e1": null, "e2": "   "}),
                json!({"e1": "", "e2": null}),
            ))
            .unwrap();
        assert!(
            diagram
                .state
                .edges
                .iter()
                .all(|edge| edge.source_cardinality.is_none() && edge.target_cardinality.is_none())
        );

        let cleared = diagram.state.edges.clone();
        let position = diagram.state.nodes[0].position;
        let too_long = "x".repeat(gpui_flow::MAX_CARDINALITY_LEN + 1);
        assert!(
            diagram
                .apply_layout(edit(json!({"e1": too_long}), json!({})))
                .is_err()
        );
        assert_eq!(diagram.state.edges, cleared);
        assert_eq!(diagram.state.nodes[0].position, position);

        assert!(
            diagram
                .apply_layout(edit(json!({"missing": "1"}), json!({})))
                .is_err()
        );
        assert_eq!(diagram.state.edges, cleared);
        assert_eq!(diagram.state.nodes[0].position, position);

        let mut invalid = edit(json!({"e1": "1"}), json!({}));
        invalid
            .positions
            .insert("a".into(), FlowPoint::new(99., 99.));
        diagram.state.edges[0].selectable = false;
        assert!(diagram.apply_layout(invalid).is_err());
        diagram.state.edges[0].selectable = true;
        assert_eq!(diagram.state.edges, cleared);
        assert_eq!(diagram.state.nodes[0].position, position);

        let mut add_diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 300., 0.)], vec![]);
        let add = layout_edit(json!({
            "positions": {},
            "ports": {
                "a": [
                    HandleDef::source(HandlePosition::Right).id("sql"),
                    HandleDef::target(HandlePosition::Left).id("in")
                ],
                "b": [
                    HandleDef::target(HandlePosition::Left).id("rows"),
                    HandleDef::source(HandlePosition::Right).id("out")
                ]
            },
            "add_edges": [{
                "id": "arrow-1",
                "source": "a",
                "target": "b",
                "source_handle": "sql",
                "target_handle": "rows",
                "source_cardinality": "1",
                "target_cardinality": "0..*"
            }]
        }));
        add_diagram.apply_layout(add).unwrap();
        let added = &add_diagram.state.edges[0];
        assert_eq!(added.source_handle.as_deref(), Some("sql"));
        assert_eq!(added.target_handle.as_deref(), Some("rows"));
        assert_eq!(added.source_cardinality.as_deref(), Some("1"));
        assert_eq!(added.target_cardinality.as_deref(), Some("0..*"));

        let before_nodes = add_diagram.state.nodes.clone();
        let before_edges = add_diagram.state.edges.clone();
        let bad = layout_edit(json!({
            "positions": {"a": {"x": 80., "y": 80.}},
            "ports": {
                "b": [HandleDef::target(HandlePosition::Left).id("rows")]
            },
            "add_edges": [{
                "id": "arrow-2",
                "source": "a",
                "target": "b",
                "source_handle": "sql",
                "target_handle": "rows",
                "source_cardinality": "line\nbreak"
            }]
        }));
        assert!(add_diagram.apply_layout(bad).is_err());
        assert_eq!(add_diagram.state.nodes, before_nodes);
        assert_eq!(add_diagram.state.edges, before_edges);

        let bad_handle = layout_edit(json!({
            "positions": {},
            "add_edges": [{
                "id": "arrow-2",
                "source": "a",
                "target": "b",
                "source_handle": "missing"
            }]
        }));
        assert!(add_diagram.apply_layout(bad_handle).is_err());
        assert_eq!(add_diagram.state.edges, before_edges);
    }

    #[test]
    fn layout_ports_endpoints_and_dangling_cleanup_are_atomic() {
        use gpui_flow::{HandleDef, HandlePosition};

        let default_handles = shape("template", 0., 0.).handles;
        let node = |id: &str, x: f32| {
            let mut n = shape(id, x, 0.);
            n.handles = default_handles.clone();
            n
        };
        let sql = HandleDef::source(HandlePosition::Right).id("sql");
        let rows = HandleDef::target(HandlePosition::Left).id("rows");
        let api = HandleDef::source(HandlePosition::Right).id("api");
        let nodes = vec![node("a", 0.), node("b", 300.), node("c", 600.)];
        let edges = vec![gpui_flow::FlowEdge::new("e", "a", "b")];
        let mut diagram = diagram_with(nodes, edges);
        let edit = |body: Value| -> Layout { layout_edit(body) };

        let mut first_handles = default_handles.clone();
        first_handles.push(sql.clone());
        let mut target_handles = default_handles.clone();
        target_handles.push(rows.clone());
        let changed = diagram
            .apply_layout(edit(json!({
                "positions": {},
                "ports": {
                    "a": first_handles,
                    "b": target_handles
                },
                "endpoints": {
                    "e": {
                        "source": "a",
                        "target": "b",
                        "source_handle": "sql",
                        "target_handle": "rows"
                    }
                }
            })))
            .unwrap();
        assert_eq!(changed, vec![0, 1]);
        assert_eq!(diagram.state.edges[0].source_handle.as_deref(), Some("sql"));
        assert_eq!(
            diagram.state.edges[0].target_handle.as_deref(),
            Some("rows")
        );
        assert!(
            diagram.state.nodes[0]
                .handles
                .iter()
                .any(|h| h.id.as_deref() == Some("sql"))
        );

        let before_nodes = diagram.state.nodes.clone();
        let before_edges = diagram.state.edges.clone();
        let invalid_handle = edit(json!({
            "positions": {"a": {"x": 12., "y": 34.}},
            "ports": {
                "c": [HandleDef::source(HandlePosition::Right).id("api")]
            },
            "endpoints": {
                "e": {
                    "source": "a",
                    "target": "c",
                    "source_handle": "sql",
                    "target_handle": "missing"
                }
            }
        }));
        assert!(diagram.apply_layout(invalid_handle).is_err());
        assert_eq!(diagram.state.nodes, before_nodes);
        assert_eq!(diagram.state.edges, before_edges);
        assert_eq!(diagram.state.nodes[0].position, FlowPoint::new(0., 0.));

        let bad_id = edit(json!({
            "positions": {"a": {"x": 12., "y": 34.}},
            "ports": {
                "c": [HandleDef::source(HandlePosition::Right).id("bad\nid")]
            }
        }));
        assert!(diagram.apply_layout(bad_id).is_err());
        assert_eq!(diagram.state.nodes, before_nodes);
        assert_eq!(diagram.state.edges, before_edges);

        diagram.state.nodes[2].locked = true;
        let locked = edit(json!({
            "positions": {"a": {"x": 12., "y": 34.}},
            "ports": {
                "c": [HandleDef::source(HandlePosition::Right).id("api")]
            }
        }));
        assert!(diagram.apply_layout(locked).is_err());
        assert_eq!(diagram.state.nodes[2].handles, before_nodes[2].handles);
        assert_eq!(diagram.state.nodes[0].position, FlowPoint::new(0., 0.));
        diagram.state.nodes[2].locked = false;

        // Removing the referenced source port clears the dangling edge handle.
        let without_sql = edit(json!({
            "positions": {},
            "ports": {"a": default_handles.clone()}
        }));
        diagram.apply_layout(without_sql).unwrap();
        assert_eq!(diagram.state.edges[0].source_handle, None);
        assert_eq!(
            diagram.state.edges[0].target_handle.as_deref(),
            Some("rows")
        );

        // Overriding the edge in the same batch avoids the dangling cleanup and
        // can attach it to a newly created port atomically.
        let mut replacement = default_handles.clone();
        replacement.push(api.clone());
        diagram
            .apply_layout(edit(json!({
                "positions": {},
                "ports": {"a": replacement},
                "endpoints": {
                    "e": {
                        "source": "a",
                        "target": "b",
                        "source_handle": "api",
                        "target_handle": "rows"
                    }
                }
            })))
            .unwrap();
        assert_eq!(diagram.state.edges[0].source_handle.as_deref(), Some("api"));
        assert_eq!(
            diagram.state.edges[0].target_handle.as_deref(),
            Some("rows")
        );

        // Duplicate or over-cap ports are rejected atomically.
        let duplicate = edit(json!({
            "positions": {},
            "ports": {
                "a": [
                    HandleDef::source(HandlePosition::Right).id("api"),
                    HandleDef::source(HandlePosition::Left).id("api")
                ]
            }
        }));
        let before = diagram.state.nodes.clone();
        assert!(diagram.apply_layout(duplicate).is_err());
        assert_eq!(diagram.state.nodes, before);

        let too_many: Vec<HandleDef> = (0..=gpui_flow::MAX_NODE_HANDLES)
            .map(|i| HandleDef::source(HandlePosition::Right).id(format!("p{i}")))
            .collect();
        assert!(
            diagram
                .apply_layout(edit(json!({
                    "positions": {},
                    "ports": {"c": too_many}
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before);
    }

    #[test]
    fn connection_preview_snaps_to_named_ports_for_new_connectors_and_reconnections() {
        use gpui_flow::{HandleDef, HandlePosition};

        let default_handles = shape("template", 0., 0.).handles;
        let with_ports = |id: &str, x: f32, extra: Vec<HandleDef>| {
            let mut n = shape(id, x, 0.);
            n.handles = default_handles.clone();
            n.handles.extend(extra);
            n
        };
        let nodes = vec![
            with_ports(
                "a",
                0.,
                vec![HandleDef::source(HandlePosition::Right).id("sql")],
            ),
            with_ports(
                "b",
                300.,
                vec![HandleDef::target(HandlePosition::Left).id("rows")],
            ),
            with_ports(
                "c",
                600.,
                vec![
                    HandleDef::target(HandlePosition::Left).id("api"),
                    HandleDef::source(HandlePosition::Right).id("out"),
                ],
            ),
        ];
        let port_position = |diagram: &Diagram, node_id: &str, port_id: &str| {
            let node = diagram
                .state
                .nodes
                .iter()
                .find(|n| n.id.as_ref() == node_id)
                .unwrap();
            let index = node
                .handles
                .iter()
                .position(|h| h.id.as_deref() == Some(port_id))
                .unwrap();
            gpui_flow::node_handle_world_position(node, index).unwrap()
        };

        // New connector from a named source port snaps to a named target port.
        let mut d = diagram_with(nodes.clone(), vec![]);
        let rows = port_position(&d, "b", "rows");
        let attached = preview(
            &mut d,
            json!({
                "source": "a",
                "source_handle": "sql",
                "point": {"x": rows.x + 4., "y": rows.y - 3.},
                "zoom": 1.
            }),
        )
        .unwrap();
        assert_eq!(
            attached,
            json!({
                "state": "attached",
                "target": "b",
                "handle": "rows",
                "handleType": "Target",
                "point": [rows.x, rows.y]
            })
        );
        assert_eq!(d.state.edges.len(), 1);
        assert_eq!(d.state.edges[0].source_handle.as_deref(), Some("sql"));
        assert_eq!(d.state.edges[0].target_handle.as_deref(), Some("rows"));

        // Invalid source_handle in the probe is rejected.
        let mut d = diagram_with(nodes.clone(), vec![]);
        assert!(
            preview(
                &mut d,
                json!({
                    "source": "a",
                    "source_handle": "missing",
                    "point": {"x": 350., "y": 20.},
                    "zoom": 1.
                }),
            )
            .is_err()
        );

        // Falling back to the node perimeter keeps source_handle and reports handle: null.
        let mut d = diagram_with(nodes.clone(), vec![]);
        let fallback = preview(
            &mut d,
            json!({
                "source": "a",
                "source_handle": "sql",
                "point": {"x": 400., "y": 40.},
                "zoom": 1.
            }),
        )
        .unwrap();
        assert_eq!(
            fallback,
            json!({"state": "attached", "target": "b", "handle": null})
        );
        assert_eq!(d.state.edges.len(), 1);
        assert_eq!(d.state.edges[0].source_handle.as_deref(), Some("sql"));
        assert_eq!(d.state.edges[0].target_handle, None);

        // Duplicate named-port connections are blocked during preview.
        let mut d = diagram_with(
            nodes.clone(),
            vec![
                gpui_flow::FlowEdge::new("existing", "a", "b")
                    .source_handle("sql")
                    .target_handle("rows"),
            ],
        );
        let rows = port_position(&d, "b", "rows");
        assert_eq!(
            preview(
                &mut d,
                json!({
                    "source": "a",
                    "source_handle": "sql",
                    "point": {"x": rows.x, "y": rows.y},
                    "zoom": 1.
                }),
            )
            .unwrap(),
            json!({"state": "blocked"})
        );

        // Reconnecting a named-port edge now works and snaps to target ports.
        let mut d = diagram_with(
            nodes.clone(),
            vec![
                gpui_flow::FlowEdge::new("e", "a", "b")
                    .source_handle("sql")
                    .target_handle("rows"),
            ],
        );
        let api = port_position(&d, "c", "api");
        let reconnected = preview(
            &mut d,
            json!({
                "source": "a",
                "point": {"x": api.x, "y": api.y},
                "zoom": 1.,
                "reconnect": {"id": "e", "end": "target"}
            }),
        )
        .unwrap();
        assert_eq!(
            reconnected,
            json!({
                "state": "attached",
                "target": "c",
                "handle": "api",
                "handleType": "Target",
                "point": [api.x, api.y]
            })
        );
        assert_eq!(d.state.edges[0].target, "c");
        assert_eq!(d.state.edges[0].source_handle.as_deref(), Some("sql"));
        assert_eq!(d.state.edges[0].target_handle.as_deref(), Some("api"));

        // Reconnecting the source end snaps to a named source port, keeping target handle.
        let mut d = diagram_with(
            nodes.clone(),
            vec![
                gpui_flow::FlowEdge::new("e", "a", "b")
                    .source_handle("sql")
                    .target_handle("rows"),
            ],
        );
        let out = port_position(&d, "c", "out");
        let reconnected = preview(
            &mut d,
            json!({
                "source": "c",
                "point": {"x": out.x, "y": out.y},
                "zoom": 1.,
                "reconnect": {"id": "e", "end": "source"}
            }),
        )
        .unwrap();
        assert_eq!(
            reconnected,
            json!({
                "state": "attached",
                "target": "c",
                "handle": "out",
                "handleType": "Source",
                "point": [out.x, out.y]
            })
        );
        assert_eq!(d.state.edges[0].source, "c");
        assert_eq!(d.state.edges[0].source_handle.as_deref(), Some("out"));
        assert_eq!(d.state.edges[0].target_handle.as_deref(), Some("rows"));

        // Reconnect fallback to a node perimeter clears only the dragged handle.
        let mut d = diagram_with(
            nodes.clone(),
            vec![
                gpui_flow::FlowEdge::new("e", "a", "b")
                    .source_handle("sql")
                    .target_handle("rows"),
            ],
        );
        let perimeter = preview(
            &mut d,
            json!({
                "source": "a",
                "point": {"x": 700., "y": 30.},
                "zoom": 1.,
                "reconnect": {"id": "e", "end": "target"}
            }),
        )
        .unwrap();
        assert_eq!(
            perimeter,
            json!({"state": "attached", "target": "c", "handle": null})
        );
        assert_eq!(d.state.edges[0].target, "c");
        assert_eq!(d.state.edges[0].source_handle.as_deref(), Some("sql"));
        assert_eq!(d.state.edges[0].target_handle, None);

        // Duplicate port reconnection is blocked.
        let mut d = diagram_with(
            nodes.clone(),
            vec![
                gpui_flow::FlowEdge::new("e", "a", "b")
                    .source_handle("sql")
                    .target_handle("rows"),
                gpui_flow::FlowEdge::new("other", "a", "c")
                    .source_handle("sql")
                    .target_handle("api"),
            ],
        );
        let api = port_position(&d, "c", "api");
        assert_eq!(
            preview(
                &mut d,
                json!({
                    "source": "a",
                    "point": {"x": api.x, "y": api.y},
                    "zoom": 1.,
                    "reconnect": {"id": "e", "end": "target"}
                }),
            )
            .unwrap(),
            json!({"state": "blocked"})
        );

        // Self-loop reconnection is blocked.
        let mut d = diagram_with(
            nodes.clone(),
            vec![
                gpui_flow::FlowEdge::new("e", "a", "b")
                    .source_handle("sql")
                    .target_handle("rows"),
            ],
        );
        assert_eq!(
            preview(
                &mut d,
                json!({
                    "source": "a",
                    "point": {"x": 20., "y": 20.},
                    "zoom": 1.,
                    "reconnect": {"id": "e", "end": "target"}
                }),
            )
            .unwrap(),
            json!({"state": "blocked"})
        );
    }

    #[test]
    fn scene_exposes_cardinalities_ports_and_named_port_highlight_endpoints() {
        use gpui_flow::{HandleDef, HandlePosition};

        let mut a = shape("a", 0., 0.);
        a.handles
            .push(HandleDef::source(HandlePosition::Right).id("sql"));
        let mut b = shape("b", 300., 0.);
        b.handles
            .push(HandleDef::target(HandlePosition::Left).id("rows"));
        let mut locked = shape("locked", 600., 0.);
        locked.locked = true;
        let boundary = card("frame", "Frame", "Boundary");
        let edge = gpui_flow::FlowEdge::new("e", "a", "b")
            .source_handle("sql")
            .target_handle("rows")
            .source_cardinality("1")
            .target_cardinality("0..*");
        let mut diagram = diagram_with(vec![a, b, locked, boundary], vec![edge]);

        let scene = scene::describe(&diagram, "draw");
        assert_eq!(scene["cardinalities"], json!(gpui_flow::CARDINALITY_CYCLE));
        let nodes = scene["nodes"].as_array().unwrap();
        let scene_node = |id: &str| {
            nodes
                .iter()
                .find(|node| node["id"].as_str() == Some(id))
                .unwrap()
        };
        assert_eq!(scene_node("a")["portsEditable"], json!(true));
        assert_eq!(scene_node("locked")["portsEditable"], json!(false));
        assert_eq!(scene_node("frame")["portsEditable"], json!(false));

        let visibility = scene::visibility(&diagram);
        assert_eq!(visibility["a"]["portsEditable"], json!(true));
        assert_eq!(visibility["locked"]["portsEditable"], json!(false));
        assert_eq!(visibility["b"]["portsEditable"], json!(true));
        assert!(
            visibility["a"]["handles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|handle| handle["id"] == "sql")
        );
        assert!(visibility["frame"].get("handles").is_none());
        assert!(visibility["frame"].get("portsEditable").is_none());

        let highlighted = scene::highlight(&mut diagram, "e").unwrap();
        assert!(highlighted["endpoints"]["source"]["x"].is_number());
        assert!(highlighted["endpoints"]["target"]["x"].is_number());
        assert_eq!(
            scene::describe(&diagram, "draw")["nodes"][0]["handles"][2]["id"],
            json!("sql")
        );
    }

    fn multi_page_diagram() -> (tempfile::TempDir, std::path::PathBuf, Diagram) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pages.json");
        let lib = Library::new();
        let page1_state = FlowState::new(vec![card("a", "Overview", "rectangle")], vec![]);
        let page2_state = FlowState::new(vec![card("b", "Details", "diamond")], vec![]);
        let pages = vec![
            formats::DrawingPage {
                id: formats::DEFAULT_PAGE_ID.to_owned(),
                name: formats::DEFAULT_PAGE_NAME.to_owned(),
                graph: formats::document(&page1_state),
            },
            formats::DrawingPage {
                id: "page-2".to_owned(),
                name: "Details".to_owned(),
                graph: formats::document(&page2_state),
            },
        ];
        let drawing = Drawing::snapshot_pages(&page1_state, &lib, &pages, formats::DEFAULT_PAGE_ID);
        std::fs::write(&path, drawing.encode().unwrap()).unwrap();
        let diagram = Diagram::load(Board::Architecture, &path).unwrap();
        (dir, path, diagram)
    }

    #[test]
    fn link_page_edits_validate_atomically_and_round_trip() {
        let (_dir, path, mut diagram) = multi_page_diagram();
        let layout = |value: Value| -> Layout {
            let mut body = value;
            body["revision"] = json!("test");
            if body.get("positions").is_none() {
                body["positions"] = json!({});
            }
            serde_json::from_value(body).unwrap()
        };
        let changed = diagram
            .apply_layout(layout(json!({"link_pages":{"a":"page-2"}})))
            .unwrap();
        assert_eq!(changed, vec![0]);
        assert_eq!(diagram.state.nodes[0].link_page.as_deref(), Some("page-2"));

        diagram.save(&path).unwrap();
        let mut reloaded = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reloaded.state.nodes[0].link_page.as_deref(), Some("page-2"));
        assert_eq!(
            reloaded.pages[0].graph.nodes[0].link_page.as_deref(),
            Some("page-2")
        );
        assert_eq!(
            reloaded.describe("pages")["nodes"][0]["link_page"],
            json!("page-2")
        );
        assert_eq!(reloaded.describe("pages")["active_page"], json!("page-1"));
        assert_eq!(
            reloaded.describe("pages")["pages"][0]["id"],
            json!("page-1")
        );

        let cleared = reloaded
            .apply_layout(layout(json!({"link_pages":{"a": null}})))
            .unwrap();
        assert_eq!(cleared, vec![0]);
        assert!(reloaded.state.nodes[0].link_page.is_none());

        let before = reloaded.state.nodes[0].clone();
        let error = reloaded
            .apply_layout(layout(json!({
                "positions": {"a": {"x": 400.0, "y": 200.0}},
                "link_pages": {"a": "page-1"}
            })))
            .unwrap_err();
        assert!(error.contains("active page"));
        assert_eq!(reloaded.state.nodes[0].position, before.position);
        assert!(reloaded.state.nodes[0].link_page.is_none());

        assert!(
            reloaded
                .apply_layout(layout(json!({"link_pages":{"a":"missing"}})))
                .is_err()
        );
        let error = reloaded
            .apply_layout(layout(json!({"link_pages":{"a":"page-2","b":"page-2"}})))
            .unwrap_err();
        assert!(error.contains("Unknown node"));
        assert!(reloaded.state.nodes[0].link_page.is_none());

        reloaded.state.nodes[0].locked = true;
        assert!(
            reloaded
                .apply_layout(layout(json!({"link_pages":{"a":"page-2"}})))
                .is_err()
        );
        reloaded.state.nodes[0].locked = false;
        assert_eq!(
            reloaded
                .apply_layout(layout(json!({"link_pages":{"a":"page-2"}})))
                .unwrap(),
            vec![0]
        );
    }

    #[test]
    fn page_actions_add_switch_rename_reorder_delete_and_rollback() {
        let (_dir, path, mut diagram) = multi_page_diagram();
        let (switched, created) = diagram
            .apply_page_action(PageAction::Add {
                name: "Sub page".into(),
                link_node: Some("a".into()),
                switch: true,
            })
            .unwrap();
        assert!(switched);
        let new_id = created.unwrap();
        assert_eq!(new_id, "page-3");
        assert_eq!(diagram.active_page, new_id);
        assert!(diagram.state.nodes.is_empty());
        assert_eq!(diagram.pages.len(), 3);
        let page1 = diagram
            .pages
            .iter()
            .find(|page| page.id == "page-1")
            .unwrap();
        assert_eq!(
            page1.graph.nodes[0].link_page.as_deref(),
            Some(new_id.as_str())
        );

        let (switched, created) = diagram
            .apply_page_action(PageAction::Switch {
                page_id: "page-1".into(),
            })
            .unwrap();
        assert!(switched && created.is_none());
        assert_eq!(diagram.active_page, "page-1");
        assert_eq!(diagram.state.nodes[0].id.as_ref(), "a");
        assert_eq!(
            diagram.state.nodes[0].link_page.as_deref(),
            Some(new_id.as_str())
        );
        let (switched, _) = diagram
            .apply_page_action(PageAction::Switch {
                page_id: "page-1".into(),
            })
            .unwrap();
        assert!(!switched);

        let (switched, created) = diagram
            .apply_page_action(PageAction::Add {
                name: "Loose".into(),
                link_node: None,
                switch: false,
            })
            .unwrap();
        assert!(!switched);
        let loose_id = created.unwrap();
        assert_eq!(diagram.active_page, "page-1");
        assert_eq!(diagram.pages.len(), 4);

        let (switched, created) = diagram
            .apply_page_action(PageAction::Rename {
                page_id: loose_id.clone(),
                name: "Renamed".into(),
            })
            .unwrap();
        assert!(!switched && created.is_none());
        assert!(
            diagram
                .pages
                .iter()
                .any(|page| page.id == loose_id && page.name == "Renamed")
        );
        assert!(
            diagram
                .apply_page_action(PageAction::Rename {
                    page_id: loose_id.clone(),
                    name: " ".into(),
                })
                .is_err()
        );
        assert!(
            diagram
                .pages
                .iter()
                .any(|page| page.id == loose_id && page.name == "Renamed")
        );

        let before: Vec<_> = diagram.pages.iter().map(|page| page.id.clone()).collect();
        let from = before.iter().position(|id| id == &loose_id).unwrap();
        let mut order = before.clone();
        order.swap(from, from - 1);
        diagram
            .apply_page_action(PageAction::Reorder { order })
            .unwrap();
        let after: Vec<_> = diagram.pages.iter().map(|page| page.id.clone()).collect();
        assert_eq!(after[from - 1], loose_id);
        assert_eq!(after.len(), before.len());
        assert!(
            diagram
                .apply_page_action(PageAction::Reorder {
                    order: vec![before[0].clone()],
                })
                .is_err()
        );
        assert!(
            diagram
                .apply_page_action(PageAction::Reorder {
                    order: vec![before[0].clone(), before[0].clone()],
                })
                .is_err()
        );

        diagram
            .apply_page_action(PageAction::Switch {
                page_id: "page-2".into(),
            })
            .unwrap();
        let (switched, _) = diagram
            .apply_page_action(PageAction::Delete {
                page_id: "page-2".into(),
            })
            .unwrap();
        assert!(switched);
        assert_eq!(diagram.active_page, "page-1");
        assert_eq!(diagram.state.nodes[0].id.as_ref(), "a");
        assert!(!diagram.pages.iter().any(|page| page.id == "page-2"));

        let (switched, _) = diagram
            .apply_page_action(PageAction::Delete {
                page_id: new_id.clone(),
            })
            .unwrap();
        assert!(!switched);
        assert!(diagram.pages.iter().all(|page| page.id != new_id));
        assert!(diagram.state.nodes[0].link_page.is_none());
        let page1 = diagram
            .pages
            .iter()
            .find(|page| page.id == "page-1")
            .unwrap();
        assert!(page1.graph.nodes[0].link_page.is_none());

        diagram.save(&path).unwrap();
        let reloaded = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reloaded.active_page, "page-1");
        assert_eq!(reloaded.pages.len(), diagram.pages.len());
        assert!(reloaded.state.nodes[0].link_page.is_none());

        let pages_before = diagram.pages.clone();
        let active_before = diagram.active_page.clone();
        let nodes_before = diagram.state.nodes.clone();
        let error = diagram
            .apply_page_action(PageAction::Add {
                name: "Bad".into(),
                link_node: Some("missing".into()),
                switch: true,
            })
            .unwrap_err();
        assert!(error.contains("Unknown linked node"));
        assert_eq!(diagram.pages, pages_before);
        assert_eq!(diagram.active_page, active_before);
        assert_eq!(diagram.state.nodes, nodes_before);

        while diagram.pages.len() > 1 {
            let id = diagram.pages.last().unwrap().id.clone();
            diagram
                .apply_page_action(PageAction::Delete { page_id: id })
                .unwrap();
        }
        let only = diagram.pages[0].id.clone();
        assert!(
            diagram
                .apply_page_action(PageAction::Delete { page_id: only })
                .is_err()
        );
        assert_eq!(diagram.pages.len(), 1);

        let mut builder = Diagram {
            board: Board::Builder,
            state: FlowState::new(vec![], vec![]),
            assets: Library::new(),
            pages: Vec::new(),
            active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            revision: String::new(),
        };
        assert!(
            builder
                .apply_page_action(PageAction::Switch {
                    page_id: "page-1".into()
                })
                .unwrap_err()
                .contains("Draw document")
        );
    }

    #[test]
    fn text_styles_apply_atomically_grow_notes_refresh_symbols_and_round_trip() {
        use gpui_flow::{TextAlign, TextFont, TextSize, TextStyle};

        let note = card("note", "**Payments**\n`POST /orders`", "text").size(180., 44.);
        let mut locked = card("locked", "Locked", "rectangle");
        locked.position = FlowPoint::new(320., 0.);
        locked.locked = true;
        let mut diagram = diagram_with(vec![note, locked], vec![]);
        let before_height = diagram.state.nodes[0].dimensions().1;
        assert_eq!(before_height, 44.);

        let style = TextStyle {
            font: TextFont::Mono,
            size: TextSize::Large,
            align: TextAlign::Left,
            bold: true,
            italic: false,
        };
        let painted = diagram
            .apply_layout(layout_edit(json!({
                "text_styles": {"note": style}
            })))
            .unwrap();
        assert_eq!(painted, vec![0]);
        assert_eq!(diagram.state.nodes[0].text_style, style);
        let after_height = diagram.state.nodes[0].dimensions().1;
        assert!(
            after_height > before_height,
            "expected note to grow: {after_height}"
        );

        let symbol = scene::symbols(&diagram, &[0])["note"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(symbol.contains(r#"font-family="JetBrains Mono, ui-monospace, monospace""#));
        assert!(symbol.contains(r#"text-anchor="start""#));
        assert!(symbol.contains(r#"font-weight="700""#));
        assert!(symbol.contains("<tspan"));
        assert!(symbol.contains("POST /orders</tspan>"));

        let described = scene::describe(&diagram, "draw");
        let described_note = described["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "note")
            .unwrap();
        assert_eq!(described_note["textEditable"], json!(true));
        assert_eq!(
            described_note["textStyle"],
            json!({"font":"mono","size":"large","align":"left","bold":true})
        );
        assert_eq!(
            scene::visibility(&diagram)["note"]["textStyle"],
            json!({"font":"mono","size":"large","align":"left","bold":true})
        );
        let described_locked = described["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "locked")
            .unwrap();
        assert_eq!(described_locked["textEditable"], json!(false));

        let before = diagram.state.nodes.clone();
        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "text_styles": {"missing": {"bold": true}}
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before);
        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "positions": {"note": {"x": 80.0, "y": 0.0}},
                    "text_styles": {
                        "note": {"font": "hand"},
                        "locked": {"bold": true}
                    }
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Draw.json");
        diagram.save(&path).unwrap();
        let reopened = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reopened.state.nodes[0].text_style, style);
        assert_eq!(
            reopened.state.nodes[0].dimensions(),
            diagram.state.nodes[0].dimensions()
        );
        assert_eq!(
            scene::describe(&reopened, "draw")["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|node| node["id"] == "note")
                .unwrap()["textStyle"],
            json!({"font":"mono","size":"large","align":"left","bold":true})
        );
    }

    #[test]
    fn browser_duplicate_batch_adds_c4_cards_styled_nodes_roles_parents_and_internal_edges() {
        use gpui_flow::{SemanticRole, TextStyle};
        let mut diagram = diagram_with(vec![card("ledger", "Ledger Core", "Container")], vec![]);
        let source = card("styled", "Styled", "rectangle");
        let style = Appearance::read(&source).unwrap();
        let text_style = TextStyle {
            bold: true,
            ..Default::default()
        };
        let batch = layout_edit(json!({
            "add_nodes": [
                {
                    "id": "frame-dup",
                    "kind": "Boundary",
                    "position": {"x": 0.0, "y": 0.0},
                    "size": [360.0, 240.0],
                    "text": "Group",
                    "sketch": false
                },
                {
                    "id": "web-dup-1",
                    "kind": "Container",
                    "position": {"x": 240.0, "y": 0.0},
                    "size": [176.0, 88.0],
                    "text": "Ledger Core",
                    "sketch": false
                },
                {
                    "id": "web-dup-2",
                    "kind": "rectangle",
                    "position": {"x": 480.0, "y": 0.0},
                    "size": [176.0, 88.0],
                    "text": "Styled",
                    "sketch": false
                },
                {
                    "id": "note-dup",
                    "kind": "text",
                    "position": {"x": 480.0, "y": 140.0},
                    "size": [176.0, 44.0],
                    "text": "Note",
                    "sketch": false
                }
            ],
            "styles": {"web-dup-2": style},
            "text_styles": {"note-dup": text_style},
            "semantic_roles": {"web-dup-1": "risk", "web-dup-2": "store"},
            "parents": {"web-dup-2": "frame-dup"},
            "pinned": {"web-dup-2": true},
            "add_edges": [
                {"id": "arrow-dup", "source": "web-dup-1", "target": "web-dup-2"}
            ]
        }));
        diagram.apply_layout(batch).unwrap();
        let container = diagram.state.get_node(&"web-dup-1".into()).unwrap();
        assert_eq!(kind(container), "Container");
        assert_eq!(container.semantic_role, Some(SemanticRole::Risk));
        let styled = diagram.state.get_node(&"web-dup-2".into()).unwrap();
        assert_eq!(Appearance::read(styled), Some(style));
        assert_eq!(styled.semantic_role, Some(SemanticRole::Store));
        assert_eq!(styled.parent_id.as_deref(), Some("frame-dup"));
        assert!(styled.pinned);
        let note = diagram.state.get_node(&"note-dup".into()).unwrap();
        assert_eq!(note.text_style, text_style);
        assert!(diagram.state.edges.iter().any(|edge| {
            edge.id == "arrow-dup" && edge.source == "web-dup-1" && edge.target == "web-dup-2"
        }));

        let before = diagram.state.nodes.clone();
        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "add_nodes": [{
                        "id": "note-dup-4",
                        "kind": "text",
                        "position": {"x": 0.0, "y": 200.0},
                        "size": [160.0, 44.0],
                        "text": "Bad",
                        "sketch": false
                    }],
                    "styles": {"note-dup-4": style}
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before);
    }

    #[test]
    fn arrange_preview_matches_engine_alignments() {
        use gpui_flow::AlignAction;
        let node_ids = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        for action in [
            AlignAction::CenterX,
            AlignAction::MiddleY,
            AlignAction::Row,
            AlignAction::DistributeH,
            AlignAction::DistributeV,
        ] {
            let nodes = vec![
                shape("a", 40., 80.),
                shape("b", 300., 30.),
                shape("c", 520., 180.),
            ];
            let mut engine = FlowState::new(nodes.clone(), vec![]);
            for node in &mut engine.nodes {
                node.selected = true;
            }
            let before: Vec<_> = engine.nodes.iter().map(|node| node.position).collect();
            let moved = engine.apply_alignment(action);
            let expected: BTreeMap<String, FlowPoint> = engine
                .nodes
                .iter()
                .zip(before)
                .filter(|&(node, old)| {
                    (node.position.x - old.x).abs() > 1e-4 || (node.position.y - old.y).abs() > 1e-4
                })
                .map(|(node, _)| (node.id.to_string(), node.position))
                .collect();
            let mut diagram = diagram_with(nodes, vec![]);
            let out = diagram
                .preview_arrange(&ArrangePreview {
                    node_ids: node_ids.clone(),
                    action,
                })
                .unwrap();
            assert_eq!(out["moved"], json!(moved));
            let positions: BTreeMap<String, FlowPoint> =
                serde_json::from_value(out["positions"].clone()).unwrap();
            assert_eq!(positions, expected);
            assert!(!positions.is_empty());
        }
    }

    #[test]
    fn arrange_preview_reports_collapsed_children_and_respects_layout_positions() {
        use gpui_flow::AlignAction;
        let mut frame = card("frame", "Frame", "Boundary").size(400., 300.);
        frame.position = FlowPoint::new(100., 60.);
        frame.z_index = 0;
        let mut child = card("child", "Child", "rectangle").size(100., 50.);
        child.position = FlowPoint::new(140., 120.);
        child.parent_id = Some("frame".into());
        let mut state = FlowState::new(
            vec![frame, child, shape("a", 40., 80.), shape("b", 400., 220.)],
            vec![],
        );
        assert!(state.set_boundary_collapsed("frame", true));
        assert!(state.get_node(&"child".into()).unwrap().hidden);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        assert!(diagram.state.get_node(&"child".into()).unwrap().hidden);
        let out = diagram
            .preview_arrange(&ArrangePreview {
                node_ids: vec!["frame".into(), "a".into(), "b".into()],
                action: AlignAction::Left,
            })
            .unwrap();
        assert_eq!(out["moved"], json!(3));
        assert_eq!(out["positions"]["frame"], json!({"x": 40.0, "y": 60.0}));
        assert_eq!(out["positions"]["child"], json!({"x": 80.0, "y": 120.0}));
        assert_eq!(out["positions"]["b"], json!({"x": 40.0, "y": 220.0}));
        assert!(out["positions"].get("a").is_none());

        let nodes = vec![
            shape("a", 40., 80.),
            shape("b", 400., 30.),
            shape("c", 520., 180.),
        ];
        let mut diagram = diagram_with(nodes, vec![]);
        diagram
            .apply_layout(layout_edit(json!({
                "positions": {"b": {"x": 640.0, "y": 240.0}}
            })))
            .unwrap();
        let out = diagram
            .preview_arrange(&ArrangePreview {
                node_ids: vec!["a".into(), "b".into(), "c".into()],
                action: AlignAction::Row,
            })
            .unwrap();
        assert_eq!(out["moved"], json!(2));
        assert!(out["positions"].get("a").is_none());
        assert_eq!(out["positions"]["c"], json!({"x": 340.0, "y": 80.0}));
        assert_eq!(out["positions"]["b"], json!({"x": 640.0, "y": 80.0}));
    }

    #[test]
    fn arrange_preview_rejects_unknown_nodes_empty_and_non_draw_boards() {
        use gpui_flow::AlignAction;
        let mut diagram = diagram_with(vec![shape("a", 0., 0.), shape("b", 200., 0.)], vec![]);
        assert!(
            diagram
                .preview_arrange(&ArrangePreview {
                    node_ids: vec![],
                    action: AlignAction::Left,
                })
                .is_err()
        );
        assert!(
            diagram
                .preview_arrange(&ArrangePreview {
                    node_ids: vec!["missing".into()],
                    action: AlignAction::Left,
                })
                .is_err()
        );
        let too_many: Vec<String> = (0..2049).map(|i| format!("n{i}")).collect();
        assert!(
            diagram
                .preview_arrange(&ArrangePreview {
                    node_ids: too_many,
                    action: AlignAction::Left,
                })
                .is_err()
        );
        diagram.board = Board::Builder;
        let error = diagram
            .preview_arrange(&ArrangePreview {
                node_ids: vec!["a".into()],
                action: AlignAction::Left,
            })
            .unwrap_err();
        assert!(error.contains("Draw"));
    }

    fn gesture_zigzag(min_x: f32, max_x: f32, ys: &[f32]) -> Vec<FlowPoint> {
        let mut points = Vec::new();
        let steps = 24;
        for (index, &y) in ys.iter().enumerate() {
            let (from, to) = if index % 2 == 0 {
                (min_x, max_x)
            } else {
                (max_x, min_x)
            };
            for step in 0..=steps {
                if index > 0 && step == 0 {
                    continue;
                }
                let t = step as f32 / steps as f32;
                points.push(FlowPoint::new(from + (to - from) * t, y));
            }
        }
        points
    }

    fn gesture_line_samples(start: FlowPoint, end: FlowPoint, count: usize) -> Vec<FlowPoint> {
        (0..=count)
            .map(|index| {
                let t = index as f32 / count as f32;
                FlowPoint::new(
                    start.x + (end.x - start.x) * t,
                    start.y + (end.y - start.y) * t,
                )
            })
            .collect()
    }

    fn gesture_loop_samples(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Vec<FlowPoint> {
        let corners = [
            FlowPoint::new(min_x, min_y),
            FlowPoint::new(max_x, min_y),
            FlowPoint::new(max_x, max_y),
            FlowPoint::new(min_x, max_y),
            FlowPoint::new(min_x, min_y),
        ];
        let steps = 20;
        let mut points = Vec::new();
        for index in 0..4 {
            let a = corners[index];
            let b = corners[index + 1];
            for step in 0..steps {
                let t = step as f32 / steps as f32;
                points.push(FlowPoint::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
            }
        }
        points
    }

    #[test]
    fn gesture_preview_recognizes_scratch_delete_lasso_and_plain_curves() {
        use gpui_flow::gestures::GestureMatch;
        let mut target = card("target", "Target", "rectangle").size(100., 50.);
        target.position = FlowPoint::new(0., 0.);
        let mut locked = card("locked", "Locked", "rectangle")
            .size(100., 50.)
            .locked(true);
        locked.position = FlowPoint::new(150., 0.);
        let mut backdrop = card("backdrop", "Backdrop", "Boundary")
            .size(400., 200.)
            .z_index(-1);
        backdrop.position = FlowPoint::new(-50., -50.);
        let diagram = diagram_with(vec![target, locked, backdrop], vec![]);
        let scratch = GestureProbe {
            samples: gesture_zigzag(
                -10.,
                270.,
                &[10., 14., 18., 22., 26., 30., 34., 38., 42., 46.],
            ),
            zoom: 1.0,
        };
        let matched = GestureMatch::ScratchDelete {
            node_ids: vec!["target".into()],
            edge_ids: vec![],
        };
        assert_eq!(
            diagram.preview_gesture(&scratch).unwrap(),
            json!({"gesture": serde_json::to_value(&matched).unwrap()})
        );

        let mut a = card("a", "A", "rectangle").size(60., 40.);
        a.position = FlowPoint::new(20., 20.);
        let mut b = card("b", "B", "rectangle").size(60., 40.);
        b.position = FlowPoint::new(120., 30.);
        let mut outside = card("outside", "Outside", "rectangle").size(60., 40.);
        outside.position = FlowPoint::new(250., 20.);
        let mut backdrop = card("backdrop", "Backdrop", "Boundary")
            .size(400., 200.)
            .z_index(-1);
        backdrop.position = FlowPoint::new(-20., -20.);
        let diagram = diagram_with(vec![a, b, outside, backdrop], vec![]);
        let lasso = GestureProbe {
            samples: gesture_loop_samples(0., 0., 200., 140.),
            zoom: 1.0,
        };
        let matched = GestureMatch::LassoSelect {
            node_ids: vec!["a".into(), "b".into()],
        };
        assert_eq!(
            diagram.preview_gesture(&lasso).unwrap(),
            json!({"gesture": serde_json::to_value(&matched).unwrap()})
        );

        let plain = GestureProbe {
            samples: gesture_line_samples(FlowPoint::new(0., 500.), FlowPoint::new(120., 520.), 12),
            zoom: 1.0,
        };
        assert_eq!(
            diagram.preview_gesture(&plain).unwrap(),
            json!({"gesture": null})
        );
    }

    #[test]
    fn gesture_preview_align_line_reports_collapsed_descendants_and_validates() {
        use gpui_flow::gestures::GestureMatch;
        let mut frame = card("frame", "Frame", "Boundary").size(120., 80.);
        frame.position = FlowPoint::new(80., 40.);
        frame.z_index = 0;
        let mut child = card("child", "Child", "rectangle").size(40., 20.);
        child.position = FlowPoint::new(100., 60.);
        child.parent_id = Some("frame".into());
        let mut a = card("a", "A", "rectangle").size(80., 50.);
        a.position = FlowPoint::new(0., 0.);
        let mut b = card("b", "B", "rectangle").size(80., 50.);
        b.position = FlowPoint::new(300., 60.);
        let mut state = FlowState::new(vec![frame, child, a, b], vec![]);
        assert!(state.set_boundary_collapsed("frame", true));
        assert!(state.get_node(&"child".into()).unwrap().hidden);
        let saved = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, saved.as_bytes()).unwrap();
        assert!(diagram.state.get_node(&"child".into()).unwrap().hidden);
        let before: Vec<FlowPoint> = diagram
            .state
            .nodes
            .iter()
            .map(|node| node.position)
            .collect();
        let probe = GestureProbe {
            samples: gesture_line_samples(FlowPoint::new(-20., 55.), FlowPoint::new(400., 55.), 16),
            zoom: 1.0,
        };
        let out = diagram.preview_gesture(&probe).unwrap();
        match serde_json::from_value::<GestureMatch>(out["gesture"].clone()).unwrap() {
            GestureMatch::AlignLine {
                target_coord,
                guide_start,
                guide_end,
                ..
            } => {
                assert_eq!(target_coord, 62.);
                assert_eq!(guide_start, FlowPoint::new(-20., 62.));
                assert_eq!(guide_end, FlowPoint::new(400., 62.));
            }
            other => panic!("expected align line gesture, got {other:?}"),
        }
        assert_eq!(out["applied"], json!(true));
        assert_eq!(
            out["positions"],
            json!({
                "a": {"x": 0.0, "y": 37.0},
                "b": {"x": 300.0, "y": 37.0},
                "frame": {"x": 80.0, "y": 20.0},
                "child": {"x": 100.0, "y": 40.0}
            })
        );
        let after: Vec<FlowPoint> = diagram
            .state
            .nodes
            .iter()
            .map(|node| node.position)
            .collect();
        assert_eq!(after, before);

        for zoom in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let invalid = GestureProbe {
                samples: probe.samples.clone(),
                zoom,
            };
            assert!(diagram.preview_gesture(&invalid).is_err());
        }
        let too_many = GestureProbe {
            samples: vec![FlowPoint::default(); ink::MAX_POINTS + 1],
            zoom: 1.0,
        };
        assert!(diagram.preview_gesture(&too_many).is_err());
        let mut non_finite = probe.clone();
        non_finite.samples[3].x = f32::NAN;
        assert!(diagram.preview_gesture(&non_finite).is_err());
        let mut non_finite = probe.clone();
        non_finite.samples[3].y = f32::INFINITY;
        assert!(diagram.preview_gesture(&non_finite).is_err());

        diagram.board = Board::Builder;
        let error = diagram.preview_gesture(&probe).unwrap_err();
        assert!(error.contains("Draw"));
    }

    #[test]
    fn new_pencil_stroke_applies_color_and_width_and_rejects_invalid_width() {
        let batch = |stroke_width: Option<u8>| -> Layout {
            let mut node = json!({
                "id": "ink-weighted",
                "kind": "pencil",
                "position": {"x": 20.0, "y": 30.0},
                "size": [108.0, 58.0],
                "text": "",
                "sketch": false,
                "samples": [
                    {"x": 20.0, "y": 30.0},
                    {"x": 60.0, "y": 44.0},
                    {"x": 100.0, "y": 30.0}
                ],
                "stroke_color": 0x147565
            });
            if let Some(width) = stroke_width {
                node["stroke_width"] = json!(width);
            }
            layout_edit(json!({"add_nodes": [node]}))
        };
        let mut diagram = diagram_with(vec![], vec![]);
        diagram.apply_layout(batch(Some(3))).unwrap();
        let node = &diagram.state.nodes[0];
        assert_eq!(node.stroke_color, Some(0x147565));
        assert_eq!(node.shape_style.stroke_width, Some(3));
        let svg = paint::svg(&diagram.state, &Library::new()).unwrap();
        assert!(svg.contains("stroke=\"#147565\""));
        assert!(svg.contains("stroke-width=\"3\""));
        let before = diagram.state.nodes.clone();
        for width in [0, 13, 99] {
            assert!(diagram.apply_layout(batch(Some(width))).is_err());
            assert_eq!(diagram.state.nodes, before);
        }

        let restore = layout_edit(json!({
            "add_nodes": [{
                "id": "ink-restored",
                "kind": "line",
                "position": {"x": 0.0, "y": 0.0},
                "size": [108.0, 20.0],
                "text": "",
                "sketch": false,
                "ink": {
                    "points": [{"x": 0.25, "y": 0.5}, {"x": 0.75, "y": 0.5}],
                    "stroke": 0x902152,
                    "z": 2,
                    "index": 1,
                    "selected": false
                },
                "stroke_color": 0x1290ab,
                "stroke_width": 5
            }]
        }));
        diagram.apply_layout(restore).unwrap();
        let restored = diagram
            .state
            .nodes
            .iter()
            .find(|node| node.id == "ink-restored")
            .unwrap();
        assert_eq!(restored.stroke_color, Some(0x1290ab));
        assert_eq!(restored.shape_style.stroke_width, Some(5));

        let shape_with_stroke = layout_edit(json!({
            "add_nodes": [{
                "id": "web-bad",
                "kind": "rectangle",
                "position": {"x": 0.0, "y": 0.0},
                "size": [176.0, 88.0],
                "text": "Bad",
                "sketch": false,
                "stroke_width": 3
            }]
        }));
        assert!(diagram.apply_layout(shape_with_stroke).is_err());
    }

    #[test]
    fn variable_width_ink_new_node_pressures_split_and_restore() {
        let point = FlowPoint::new;
        let mut diagram = diagram_with(vec![], vec![]);
        let samples = [point(20., 40.), point(60., 50.), point(100., 40.)];
        let pressures = vec![0.2_f32, 0.8, 0.35];
        let pencil_batch = |id: &str, samples: Value, pressures: Value| {
            layout_edit(json!({
                "add_nodes": [{
                    "id": id,
                    "kind": "pencil",
                    "position": {"x": 12.0, "y": 32.0},
                    "size": [96.0, 26.0],
                    "text": "",
                    "sketch": false,
                    "samples": samples,
                    "pressures": pressures,
                    "stroke_color": 0x147565,
                    "stroke_width": 5
                }]
            }))
        };
        diagram
            .apply_layout(pencil_batch("ink-var", json!(samples), json!(pressures)))
            .unwrap();
        let original = diagram.state.nodes[0].clone();
        assert_eq!(original.stroke_pressures, pressures);
        assert_eq!(original.shape_style.stroke_width, Some(5));
        let svg = paint::svg(&diagram.state, &Library::new()).unwrap();
        assert!(svg.contains("data-variable-ink=\"1\""), "{svg}");
        assert!(svg.contains("fill=\"#147565\""), "{svg}");

        let baseline = diagram.state.nodes.clone();
        for bad in [
            json!([0.2, 0.8]),
            json!([0.2, 1.5, 0.3]),
            json!([-0.1, 0.5, 0.3]),
        ] {
            assert!(
                diagram
                    .apply_layout(pencil_batch("ink-bad", json!(samples), bad))
                    .is_err()
            );
            assert_eq!(diagram.state.nodes, baseline);
        }
        let mut nan = pencil_batch("ink-bad", json!(samples), json!([0.2, 0.5, 0.5]));
        nan.add_nodes[0].pressures = Some(vec![0.2, f32::NAN, 0.5]);
        assert!(diagram.apply_layout(nan).is_err());
        assert_eq!(diagram.state.nodes, baseline);
        assert!(
            diagram
                .apply_layout(layout_edit(json!({
                    "add_nodes": [{
                        "id": "web-bad",
                        "kind": "rectangle",
                        "position": {"x": 0.0, "y": 0.0},
                        "size": [176.0, 88.0],
                        "text": "Bad",
                        "sketch": false,
                        "pressures": [0.5]
                    }]
                })))
                .is_err()
        );
        assert_eq!(diagram.state.nodes, baseline);

        let parts = EraseProbe {
            samples: vec![point(60., 0.), point(60., 100.)],
            zoom: 1.,
            whole: false,
        }
        .preview(&diagram.state)
        .unwrap()
        .cuts
        .remove(0)
        .1;
        assert_eq!(parts.len(), 2);
        for part in &parts {
            assert!(!part.stroke_pressures.is_empty());
            assert_eq!(part.stroke_pressures.len(), part.stroke_points.len());
            assert_eq!(part.shape_style.stroke_width, Some(5));
            assert_eq!(part.stroke_color, Some(0x147565));
        }
        let draft = |n: &gpui_flow::FlowNode, index: usize| {
            json!({
                "id": n.id,
                "kind": "pencil",
                "position": n.position,
                "size": n.dimensions(),
                "text": "",
                "sketch": n.sketch,
                "stroke_color": n.stroke_color,
                "stroke_width": n.shape_style.stroke_width,
                "ink": {
                    "points": n.stroke_points,
                    "pressures": n.stroke_pressures,
                    "stroke": n.stroke_color,
                    "z": n.z_index,
                    "index": index,
                    "selected": false
                }
            })
        };
        diagram
            .apply_layout(layout_edit(json!({
                "remove_nodes": ["ink-var"],
                "add_nodes": [draft(&parts[0], 0), draft(&parts[1], 1)]
            })))
            .unwrap();
        assert_eq!(diagram.state.nodes.len(), 2);
        for part in &diagram.state.nodes {
            assert_eq!(part.stroke_pressures.len(), part.stroke_points.len());
            assert!(!part.stroke_pressures.is_empty());
            assert_eq!(part.shape_style.stroke_width, Some(5));
        }

        diagram
            .apply_layout(layout_edit(json!({
                "remove_nodes": [parts[0].id, parts[1].id],
                "add_nodes": [draft(&original, 0)]
            })))
            .unwrap();
        assert_eq!(diagram.state.nodes.len(), 1);
        assert_eq!(diagram.state.nodes[0].stroke_pressures, pressures);
        assert_eq!(diagram.state.nodes[0].shape_style.stroke_width, Some(5));

        let before_invalid_restore = diagram.state.nodes.clone();
        let mut invalid_restore = layout_edit(json!({
            "remove_nodes": ["ink-var"],
            "add_nodes": [{
                "id": "ink-var",
                "kind": "pencil",
                "position": {"x": 12.0, "y": 32.0},
                "size": [96.0, 26.0],
                "text": "",
                "sketch": false,
                "ink": {
                    "points": original.stroke_points,
                    "pressures": [0.5, 1.5],
                    "stroke": 0x147565,
                    "z": 0,
                    "index": 0,
                    "selected": false
                }
            }]
        }));
        invalid_restore.add_nodes[0].ink.as_mut().unwrap().pressures = vec![f32::NAN, 0.5, 0.5];
        assert!(diagram.apply_layout(invalid_restore).is_err());
        assert_eq!(diagram.state.nodes, before_invalid_restore);
    }
}
