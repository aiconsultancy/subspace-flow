use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::io::Write as _;
use std::path::Path;

use gpui_flow::{EdgeType, FlowEdge, FlowNode, Viewport};
use serde::{Deserialize, Serialize};

const MAX_DOCUMENT_BYTES: u64 = 16 * 1024 * 1024;

pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let directory = path.parent().unwrap_or(Path::new("."));
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let temporary = directory.join(format!(".flow-save-{}-{nonce}", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| error.to_string())?;
    let result = (|| {
        file.write_all(bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        std::fs::rename(&temporary, path).map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

fn is_clean_style(style: &gpui_flow::VisualStyle) -> bool {
    style.is_default()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
    version: u32,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub viewport: Viewport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<gpui_flow::Paper>,
    #[serde(default, skip_serializing_if = "is_clean_style")]
    pub style: gpui_flow::VisualStyle,
    #[serde(default, skip_serializing_if = "gpui_flow::DesignSystem::is_default")]
    pub design_system: gpui_flow::DesignSystem,
    #[serde(default, skip_serializing_if = "gpui_flow::ToolDefaults::is_empty")]
    pub tool_defaults: gpui_flow::ToolDefaults,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bookmarks: Vec<gpui_flow::ViewportBookmark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expanded_trunks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout_constraints: Vec<gpui_flow::LayoutConstraint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presentation_frames: Vec<gpui_flow::PresentationFrame>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<gpui_flow::ComponentDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<gpui_flow::VersionSnapshot>,
}

impl Document {
    pub fn new(mut nodes: Vec<FlowNode>, edges: Vec<FlowEdge>, viewport: Viewport) -> Self {
        // FlowNode::size sets transient measurements, which serde skips.
        for node in &mut nodes {
            node.width = node.width.or_else(|| node.measured_width.map(f32::from));
            node.height = node.height.or_else(|| node.measured_height.map(f32::from));
        }
        Self {
            version: 1,
            nodes,
            edges,
            viewport,
            paper: None,
            style: gpui_flow::VisualStyle::Clean,
            design_system: gpui_flow::DesignSystem::default(),
            tool_defaults: gpui_flow::ToolDefaults::default(),
            bookmarks: Vec::new(),
            expanded_trunks: Vec::new(),
            layout_constraints: Vec::new(),
            presentation_frames: Vec::new(),
            components: Vec::new(),
            versions: Vec::new(),
        }
    }

    pub fn with_paper(mut self, paper: gpui_flow::Paper) -> Self {
        self.paper = (!paper.is_default()).then_some(paper);
        self
    }

    pub fn with_style(mut self, style: gpui_flow::VisualStyle) -> Self {
        self.style = style;
        self
    }

    pub fn with_design_system(mut self, design_system: gpui_flow::DesignSystem) -> Self {
        self.design_system = design_system;
        self
    }

    pub fn with_tool_defaults(mut self, tool_defaults: gpui_flow::ToolDefaults) -> Self {
        self.tool_defaults = tool_defaults;
        self
    }

    pub fn with_bookmarks(mut self, bookmarks: Vec<gpui_flow::ViewportBookmark>) -> Self {
        self.bookmarks = bookmarks;
        self
    }

    pub fn with_expanded_trunks(mut self, mut trunks: Vec<String>) -> Self {
        trunks.retain(|id| gpui_flow::is_valid_trunk_id(id));
        trunks.sort();
        trunks.dedup();
        trunks.truncate(gpui_flow::MAX_EXPANDED_TRUNKS);
        self.expanded_trunks = trunks;
        self
    }

    pub fn with_layout_constraints(
        mut self,
        constraints: Vec<gpui_flow::LayoutConstraint>,
    ) -> Self {
        self.layout_constraints = constraints;
        self
    }

    pub fn with_presentation_frames(mut self, frames: Vec<gpui_flow::PresentationFrame>) -> Self {
        self.presentation_frames = frames;
        self
    }

    pub fn with_components(mut self, components: Vec<gpui_flow::ComponentDef>) -> Self {
        self.components = components;
        self
    }

    pub fn with_versions(mut self, versions: Vec<gpui_flow::VersionSnapshot>) -> Self {
        self.versions = versions;
        self
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err("Document exceeds the 16 MiB limit".into());
        }
        Ok(bytes)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        file.take(MAX_DOCUMENT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        Self::decode(&bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err("Document exceeds the 16 MiB limit".into());
        }
        let document: Self = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        document.validate()?;
        Ok(document)
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("Unsupported document version {}", self.version));
        }
        if !self.design_system.is_valid() {
            return Err("Invalid design system".into());
        }
        if !self.tool_defaults.is_valid() {
            return Err("Invalid tool defaults".into());
        }
        if !self.viewport.x.is_finite()
            || !self.viewport.y.is_finite()
            || !self.viewport.zoom.is_finite()
            || self.viewport.zoom <= 0.0
        {
            return Err("Viewport must have finite coordinates and positive zoom".into());
        }
        let mut nodes = HashMap::new();
        for node in &self.nodes {
            if node.id.is_empty() || nodes.insert(&node.id, node).is_some() {
                return Err("Node IDs must be non-empty and unique".into());
            }
            validate_node(node)?;
        }
        if self.components.len() > gpui_flow::MAX_COMPONENTS {
            return Err(format!(
                "At most {} components are allowed",
                gpui_flow::MAX_COMPONENTS
            ));
        }
        let mut component_ids = HashSet::new();
        for component in &self.components {
            if !component.is_valid() {
                return Err("Component definition is invalid".into());
            }
            if !component_ids.insert(component.id.as_str()) {
                return Err("Component IDs must be unique".into());
            }
        }
        for node in &self.nodes {
            if let Some(component_id) = node.component_id.as_deref() {
                if !gpui_flow::is_valid_component_id(component_id) {
                    return Err("Component ID is invalid".into());
                }
                if !component_ids.contains(component_id) {
                    return Err("Component reference does not exist".into());
                }
            } else if !node.component_overrides.is_empty() {
                return Err("Component overrides require a component instance".into());
            }
        }
        for node in &self.nodes {
            let mut ancestors = HashSet::new();
            let mut parent = node.parent_id.as_ref();
            while let Some(id) = parent {
                if id == &node.id || !ancestors.insert(id.clone()) {
                    return Err("Node parent hierarchy contains a cycle".into());
                }
                let Some(node) = nodes.get(id) else {
                    return Err("Node parent does not exist".into());
                };
                parent = node.parent_id.as_ref();
            }
        }
        let mut edge_ids = HashSet::new();
        for edge in &self.edges {
            if edge.id.is_empty() || !edge_ids.insert(edge.id.clone()) {
                return Err("Edge IDs must be non-empty and unique".into());
            }
            for (id, handle) in [
                (&edge.source, &edge.source_handle),
                (&edge.target, &edge.target_handle),
            ] {
                let Some(node) = nodes.get(id) else {
                    return Err("Edge endpoint does not exist".into());
                };
                if let Some(handle) = handle
                    && !node
                        .handles
                        .iter()
                        .any(|item| item.id.as_ref() == Some(handle))
                {
                    return Err("Edge handle does not exist".into());
                }
            }
            for cardinality in [&edge.source_cardinality, &edge.target_cardinality]
                .into_iter()
                .flatten()
            {
                if !gpui_flow::is_valid_cardinality(cardinality) {
                    return Err("Edge cardinality is invalid".into());
                }
            }
            if edge
                .stroke_width
                .is_some_and(|value| !value.is_finite() || value <= 0.0)
                || edge
                    .waypoints
                    .iter()
                    .any(|point| !point.x.is_finite() || !point.y.is_finite())
            {
                return Err("Edge geometry is invalid".into());
            }
            let valid = match edge.edge_type {
                EdgeType::Bezier { curvature } => curvature.is_finite() && curvature >= 0.0,
                EdgeType::SmoothStep {
                    border_radius,
                    offset,
                } => border_radius.is_finite() && border_radius >= 0.0 && offset.is_finite(),
                EdgeType::Step { offset } => offset.is_finite(),
                EdgeType::SimpleBezier | EdgeType::Straight => true,
            };
            if !valid {
                return Err("Edge routing geometry is invalid".into());
            }
            if let Some(placement) = &edge.label_placement
                && !placement.is_valid()
            {
                return Err("Edge label placement is invalid".into());
            }
            if edge.extra_labels.len() > gpui_flow::MAX_EDGE_EXTRA_LABELS {
                return Err(format!(
                    "At most {} additional connector labels are allowed",
                    gpui_flow::MAX_EDGE_EXTRA_LABELS
                ));
            }
            let mut extra_ids = HashSet::new();
            for extra in &edge.extra_labels {
                if !extra.is_valid() || !extra_ids.insert(extra.id.clone()) {
                    return Err("Edge labels must be valid with unique IDs".into());
                }
            }
        }
        if self.bookmarks.len() > gpui_flow::MAX_BOOKMARKS {
            return Err(format!(
                "At most {} viewport bookmarks are allowed",
                gpui_flow::MAX_BOOKMARKS
            ));
        }
        let mut bookmark_ids = HashSet::new();
        for bookmark in &self.bookmarks {
            if !bookmark.is_valid() {
                return Err("Viewport bookmark has an invalid name, ID or viewport".into());
            }
            if !bookmark_ids.insert(bookmark.id.as_str()) {
                return Err("Viewport bookmark IDs must be unique".into());
            }
        }
        if self.expanded_trunks.len() > gpui_flow::MAX_EXPANDED_TRUNKS {
            return Err(format!(
                "At most {} expanded trunks are allowed",
                gpui_flow::MAX_EXPANDED_TRUNKS
            ));
        }
        let mut trunk_ids = HashSet::new();
        for id in &self.expanded_trunks {
            if !gpui_flow::is_valid_trunk_id(id) {
                return Err("Shared trunk ID is invalid".into());
            }
            if !trunk_ids.insert(id.as_str()) {
                return Err("Shared trunk IDs must be unique".into());
            }
        }
        if self.layout_constraints.len() > gpui_flow::MAX_LAYOUT_CONSTRAINTS {
            return Err(format!(
                "At most {} layout constraints are allowed",
                gpui_flow::MAX_LAYOUT_CONSTRAINTS
            ));
        }
        let mut constraint_ids = HashSet::new();
        let mut constraint_relations = HashSet::new();
        for constraint in &self.layout_constraints {
            if !constraint.is_valid() {
                return Err("Layout constraint is invalid".into());
            }
            if !constraint_ids.insert(constraint.id.as_str()) {
                return Err("Layout constraint IDs must be unique".into());
            }
            if !nodes.contains_key(&constraint.subject) || !nodes.contains_key(&constraint.anchor) {
                return Err("Layout constraint references an unknown node".into());
            }
            if !constraint_relations.insert((
                constraint.subject.as_str(),
                constraint.anchor.as_str(),
                constraint.kind,
            )) {
                return Err("Layout constraints must be unique".into());
            }
        }
        if self.versions.len() > gpui_flow::MAX_VERSION_SNAPSHOTS {
            return Err(format!(
                "At most {} version snapshots are allowed",
                gpui_flow::MAX_VERSION_SNAPSHOTS
            ));
        }
        let mut version_ids = HashSet::new();
        for snapshot in &self.versions {
            if !snapshot.is_valid() {
                return Err("Version snapshot is invalid".into());
            }
            if !version_ids.insert(snapshot.id.as_str()) {
                return Err("Version snapshot IDs must be unique".into());
            }
        }
        if self.presentation_frames.len() > gpui_flow::MAX_PRESENTATION_FRAMES {
            return Err(format!(
                "At most {} presentation frames are allowed",
                gpui_flow::MAX_PRESENTATION_FRAMES
            ));
        }
        let mut frame_ids = HashSet::new();
        for frame in &self.presentation_frames {
            if !frame.is_valid() {
                return Err("Presentation frame is invalid".into());
            }
            if !frame_ids.insert(frame.id.as_str()) {
                return Err("Presentation frame IDs must be unique".into());
            }
            if frame
                .target_node
                .as_ref()
                .is_some_and(|id| !nodes.contains_key(id))
            {
                return Err("Presentation frame references an unknown node".into());
            }
            if frame.reveal_nodes.iter().any(|id| !nodes.contains_key(id)) {
                return Err("Presentation frame references an unknown node".into());
            }
            if frame.journey_edges.iter().any(|id| !edge_ids.contains(id)) {
                return Err("Presentation frame references an unknown edge".into());
            }
        }
        Ok(())
    }
}

fn validate_node(node: &FlowNode) -> Result<(), String> {
    let dimensions = [
        node.width,
        node.height,
        node.min_width,
        node.min_height,
        node.max_width,
        node.max_height,
        node.drag_handle_height,
        node.measured_width.map(f32::from),
        node.measured_height.map(f32::from),
    ];
    if !node.position.x.is_finite()
        || !node.position.y.is_finite()
        || dimensions
            .into_iter()
            .flatten()
            .any(|value| !value.is_finite() || value <= 0.0)
        || node
            .min_width
            .zip(node.max_width)
            .is_some_and(|(min, max)| min > max)
        || node
            .min_height
            .zip(node.max_height)
            .is_some_and(|(min, max)| min > max)
    {
        return Err("Node geometry is invalid".into());
    }
    if let Some((expanded_width, expanded_height)) = node.expanded_size
        && (!expanded_width.is_finite()
            || expanded_width <= 0.0
            || !expanded_height.is_finite()
            || expanded_height <= 0.0)
    {
        return Err("Node expanded size must be finite and positive".into());
    }
    if node.frame_style.padding > gpui_flow::MAX_FRAME_PADDING {
        return Err(format!(
            "Frame padding must be at most {}",
            gpui_flow::MAX_FRAME_PADDING
        ));
    }
    if !(gpui_flow::MIN_FRAME_GAP..=gpui_flow::MAX_FRAME_GAP).contains(&node.frame_style.gap) {
        return Err(format!(
            "Frame gap must be between {} and {}",
            gpui_flow::MIN_FRAME_GAP,
            gpui_flow::MAX_FRAME_GAP
        ));
    }
    if let Some(page_id) = &node.link_page
        && !gpui_flow::is_valid_page_id(page_id)
    {
        return Err("Invalid linked page ID".into());
    }
    if node.handles.len() > gpui_flow::MAX_NODE_HANDLES {
        return Err(format!(
            "Node may have at most {} handles",
            gpui_flow::MAX_NODE_HANDLES
        ));
    }
    let mut handles = HashSet::new();
    for handle in &node.handles {
        if let Some(id) = &handle.id {
            if !gpui_flow::is_valid_handle_id(id) {
                return Err("Node handle ID is invalid".into());
            }
            if !handles.insert((handle.handle_type, id.clone())) {
                return Err("Node has duplicate handle IDs of the same type".into());
            }
        }
    }
    if !gpui_flow::is_valid_stroke_pressures(&node.stroke_points, &node.stroke_pressures) {
        return Err(format!("Node {} has invalid stroke pressures", node.id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Document;
    use gpui_flow::{
        EdgeType, FlowEdge, FlowNode, FlowPoint, HandleDef, HandlePosition, MarkerType, NodeShape,
        Viewport,
    };

    #[test]
    fn native_document_round_trip_preserves_editable_semantics() {
        let mut node = FlowNode::new("source", 31.0, -42.0)
            .label("Custom node")
            .card_style(gpui_flow::CardStyle {
                accent: gpui_flow::Accent::Outline,
                gap: 0,
                curve: gpui_flow::CornerCurve::Continuous,
                ..Default::default()
            })
            .node_type("condition")
            .size(210.0, 79.0)
            .shape(NodeShape::Diamond)
            .fill_color(0x123456)
            .stroke_color(0xabcdef)
            .resizable(true)
            .min_size(20.0, 30.0)
            .max_size(400.0, 300.0)
            .handles(vec![
                HandleDef::source(HandlePosition::Bottom)
                    .id("branch")
                    .max_connections(3)
                    .color(0x112233),
            ]);
        node.width = Some(220.0);
        node.height = Some(80.0);
        node.selected = true;
        node.draggable = false;
        let target = FlowNode::new("target", 400.0, 100.0)
            .size(144., 96.)
            .parent("source")
            .handles(vec![HandleDef::target(HandlePosition::Top).id("input")]);
        let edge = FlowEdge::new("edge", "source", "target")
            .source_handle("branch")
            .target_handle("input")
            .edge_type(EdgeType::SmoothStep {
                border_radius: 12.0,
                offset: 32.0,
            })
            .color(0xaabbcc)
            .stroke_width(3.5)
            .label("yes")
            .animated(true)
            .particle(true)
            .dashed(true)
            .marker_start(MarkerType::Diamond)
            .marker_end(MarkerType::ArrowOpen)
            .waypoints(vec![FlowPoint::new(50.0, 200.0)]);
        let document = Document::new(
            vec![node, target],
            vec![edge],
            Viewport {
                x: -65.0,
                y: 92.0,
                zoom: 1.75,
            },
        );
        let bytes = document.encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(
            serde_json::to_value(&document).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
        assert_eq!(restored.nodes[0].width, Some(220.0));
        assert_eq!(restored.nodes[1].dimensions(), (144., 96.));
        assert_eq!(restored.edges[0].source_handle.as_deref(), Some("branch"));
        assert_eq!(restored.viewport.zoom, 1.75);
    }

    #[test]
    fn invalid_documents_are_rejected_before_replacement() {
        let node = FlowNode::new("a", 0.0, 0.0);
        let document = Document::new(vec![node.clone(), node], vec![], Viewport::default());
        assert!(document.encode().is_err());
        let document = Document::new(
            vec![],
            vec![FlowEdge::new("edge", "missing", "missing")],
            Viewport::default(),
        );
        assert!(document.encode().is_err());
        assert!(
            Document::decode(
                br#"{"version":999,"nodes":[],"edges":[],"viewport":{"x":0,"y":0,"zoom":1}}"#
            )
            .is_err()
        );
        let document = Document::new(
            vec![],
            vec![],
            Viewport {
                zoom: 0.0,
                ..Viewport::default()
            },
        );
        assert!(document.encode().is_err());
    }

    #[test]
    fn allocation_survives_delete_restore_and_sparse_ids() {
        let mut state = gpui_flow::FlowState::new(
            vec![
                FlowNode::new("drop-1", 0.0, 0.0),
                FlowNode::new("drop-3", 0.0, 0.0),
            ],
            vec![],
        );
        let first = state.unique_id("drop");
        assert!(state.get_node(&first).is_none());
        assert!(state.delete_node(&"drop-1".into()));
        let second = state.unique_id("drop");
        assert_ne!(second, first);
        assert!(state.get_node(&second).is_none());
        assert!(state.undo());
        let third = state.unique_id("drop");
        assert_ne!(third, first);
        assert_ne!(third, second);
        assert!(state.get_node(&third).is_none());
    }

    #[test]
    fn connector_label_metadata_is_validated_and_round_trips() {
        let nodes = vec![FlowNode::new("a", 0., 0.), FlowNode::new("b", 200., 0.)];
        let document =
            |edge: FlowEdge| Document::new(nodes.clone(), vec![edge], Viewport::default());
        let mut edge = FlowEdge::new("e", "a", "b")
            .label("Primary")
            .label_placement(gpui_flow::EdgeLabelPlacement {
                t: 0.4,
                offset_x: 1.0,
                offset_y: 2.0,
            })
            .extra_labels(vec![gpui_flow::EdgeLabel::new("lbl-1", "1:N", 0.7)]);
        let bytes = document(edge.clone()).encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.edges[0], edge);
        edge.label_placement = Some(gpui_flow::EdgeLabelPlacement {
            t: 1.5,
            offset_x: 0.0,
            offset_y: 0.0,
        });
        assert!(document(edge.clone()).encode().is_err());
        edge.label_placement = Some(gpui_flow::EdgeLabelPlacement {
            t: 0.5,
            offset_x: 500.0,
            offset_y: 0.0,
        });
        assert!(document(edge.clone()).encode().is_err());
        edge.label_placement = None;
        edge.extra_labels = vec![
            gpui_flow::EdgeLabel::new("lbl-1", "A", 0.5);
            gpui_flow::MAX_EDGE_EXTRA_LABELS + 1
        ];
        assert!(document(edge.clone()).encode().is_err());
        edge.extra_labels = vec![
            gpui_flow::EdgeLabel::new("lbl-1", "A", 0.5),
            gpui_flow::EdgeLabel::new("lbl-1", "B", 0.8),
        ];
        assert!(document(edge.clone()).encode().is_err());
        edge.extra_labels = vec![gpui_flow::EdgeLabel::new("", "A", 0.5)];
        assert!(document(edge.clone()).encode().is_err());
        edge.extra_labels = vec![gpui_flow::EdgeLabel::new("lbl-1", "A", 2.0)];
        assert!(document(edge.clone()).encode().is_err());
    }

    #[test]
    fn expanded_trunks_round_trip_omit_when_empty_and_validate_entries() {
        let nodes = vec![FlowNode::new("a", 0., 0.), FlowNode::new("b", 200., 0.)];
        let default = Document::new(nodes.clone(), vec![], Viewport::default());
        let default_json = default.encode().unwrap();
        assert!(
            !String::from_utf8(default_json)
                .unwrap()
                .contains("expanded_trunks")
        );

        let document = Document::new(nodes.clone(), vec![], Viewport::default())
            .with_expanded_trunks(vec![
                "trunk::b".into(),
                "trunk::a".into(),
                "trunk::a".into(),
                "".into(),
                "bad\nid".into(),
            ]);
        assert_eq!(document.expanded_trunks, vec!["trunk::a", "trunk::b"]);
        let bytes = document.encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.expanded_trunks, vec!["trunk::a", "trunk::b"]);

        let invalid = |trunks: Vec<String>| {
            let mut document = Document::new(nodes.clone(), vec![], Viewport::default());
            document.expanded_trunks = trunks;
            document.encode()
        };
        assert!(invalid(vec!["".into()]).is_err());
        assert!(invalid(vec!["trunk\tid".into()]).is_err());
        assert!(invalid(vec!["x".repeat(gpui_flow::MAX_TRUNK_ID_LEN + 1)]).is_err());
        assert!(invalid(vec!["trunk::a".into(), "trunk::a".into()]).is_err());
        let too_many: Vec<String> = (0..=gpui_flow::MAX_EXPANDED_TRUNKS)
            .map(|i| format!("trunk::{i}"))
            .collect();
        assert!(invalid(too_many).is_err());
    }

    #[test]
    fn pins_and_layout_constraints_round_trip_omit_when_default_and_validate() {
        let nodes = vec![
            FlowNode::new("a", 0., 0.).pinned(true),
            FlowNode::new("b", 200., 0.),
        ];
        let default = Document::new(nodes.clone(), vec![], Viewport::default());
        let default_json = String::from_utf8(default.encode().unwrap()).unwrap();
        assert!(!default_json.contains("layout_constraints"));
        let default_node: serde_json::Value = serde_json::from_str(&default_json).unwrap();
        assert!(default_node["nodes"][0].get("pinned").is_some());
        assert!(default_node["nodes"][1].get("pinned").is_none());

        let constraint =
            gpui_flow::LayoutConstraint::new("lc-1", "a", "b", gpui_flow::ConstraintKind::LeftOf);
        let offset = gpui_flow::LayoutConstraint::new(
            "lc-2",
            "b",
            "a",
            gpui_flow::ConstraintKind::RelativeOffset,
        )
        .with_offset(FlowPoint::new(120., 40.));
        let document = Document::new(nodes.clone(), vec![], Viewport::default())
            .with_layout_constraints(vec![constraint.clone(), offset.clone()]);
        let bytes = document.encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(
            serde_json::to_value(&document).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
        assert!(restored.nodes[0].pinned);
        assert!(!restored.nodes[1].pinned);
        assert_eq!(restored.layout_constraints, vec![constraint, offset]);

        let with = |constraints: Vec<gpui_flow::LayoutConstraint>| {
            let mut document = Document::new(nodes.clone(), vec![], Viewport::default());
            document.layout_constraints = constraints;
            document.encode()
        };
        assert!(
            with(vec![gpui_flow::LayoutConstraint::new(
                "",
                "a",
                "b",
                gpui_flow::ConstraintKind::LeftOf
            )])
            .is_err()
        );
        assert!(
            with(vec![gpui_flow::LayoutConstraint::new(
                "lc",
                "a",
                "a",
                gpui_flow::ConstraintKind::LeftOf
            )])
            .is_err()
        );
        assert!(
            with(vec![gpui_flow::LayoutConstraint::new(
                "lc",
                "a",
                "missing",
                gpui_flow::ConstraintKind::LeftOf
            )])
            .is_err()
        );
        assert!(
            with(vec![gpui_flow::LayoutConstraint::new(
                "lc",
                "a",
                "b",
                gpui_flow::ConstraintKind::RelativeOffset
            )])
            .is_err()
        );
        assert!(
            with(vec![
                gpui_flow::LayoutConstraint::new("lc", "a", "b", gpui_flow::ConstraintKind::LeftOf),
                gpui_flow::LayoutConstraint::new(
                    "lc",
                    "b",
                    "a",
                    gpui_flow::ConstraintKind::RightOf
                ),
            ])
            .is_err()
        );
        assert!(
            with(vec![
                gpui_flow::LayoutConstraint::new(
                    "lc-1",
                    "a",
                    "b",
                    gpui_flow::ConstraintKind::LeftOf
                ),
                gpui_flow::LayoutConstraint::new(
                    "lc-2",
                    "a",
                    "b",
                    gpui_flow::ConstraintKind::LeftOf
                ),
            ])
            .is_err()
        );
        let too_many: Vec<gpui_flow::LayoutConstraint> = (0..=gpui_flow::MAX_LAYOUT_CONSTRAINTS)
            .map(|i| {
                gpui_flow::LayoutConstraint::new(
                    format!("lc-{i}"),
                    "a",
                    "b",
                    gpui_flow::ConstraintKind::LeftOf,
                )
            })
            .collect();
        assert!(with(too_many).is_err());
    }

    #[test]
    fn frame_style_round_trips_omits_default_and_rejects_invalid_padding_or_gap() {
        let style = gpui_flow::FrameStyle {
            padding: 40,
            gap: 32,
            title: gpui_flow::FrameTitleStyle::Banner,
            background: gpui_flow::FrameBackground::Solid,
            reflow: gpui_flow::FrameReflow::Grid,
        };
        let frame = FlowNode::new("frame", 0., 0.)
            .node_type("Boundary")
            .size(360., 240.)
            .frame_style(style);
        let plain = FlowNode::new("plain", 400., 0.);
        let document = Document::new(vec![frame, plain], vec![], Viewport::default());
        let bytes = document.encode().unwrap();
        let json = String::from_utf8(bytes.clone()).unwrap();
        assert!(json.contains("\"frame_style\""));
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(parsed["nodes"][0].get("frame_style").is_some());
        assert!(parsed["nodes"][1].get("frame_style").is_none());
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.nodes[0].frame_style, style);
        assert_eq!(
            restored.nodes[1].frame_style,
            gpui_flow::FrameStyle::default()
        );

        let invalid_padding = |padding, gap| {
            let node = FlowNode::new("frame", 0., 0.)
                .node_type("Boundary")
                .frame_style(gpui_flow::FrameStyle {
                    padding,
                    gap,
                    ..Default::default()
                });
            Document::new(vec![node], vec![], Viewport::default()).encode()
        };
        let padding_error = invalid_padding(gpui_flow::MAX_FRAME_PADDING + 1, 20).unwrap_err();
        assert!(padding_error.contains("padding"));
        let gap_error = invalid_padding(24, gpui_flow::MIN_FRAME_GAP - 1).unwrap_err();
        assert!(gap_error.contains("gap"));
        assert!(invalid_padding(24, gpui_flow::MAX_FRAME_GAP + 1).is_err());
        assert!(invalid_padding(gpui_flow::MAX_FRAME_PADDING, gpui_flow::MIN_FRAME_GAP).is_ok());
    }

    #[test]
    fn cardinality_round_trips_omits_when_unset_and_rejects_invalid_values() {
        use gpui_flow::{HandleDef, HandlePosition};

        let nodes = vec![
            FlowNode::new("a", 0., 0.)
                .handles(vec![HandleDef::source(HandlePosition::Right).id("sql")]),
            FlowNode::new("b", 200., 0.)
                .handles(vec![HandleDef::target(HandlePosition::Left).id("rows")]),
        ];
        let plain = Document::new(
            nodes.clone(),
            vec![FlowEdge::new("e", "a", "b")],
            Viewport::default(),
        );
        let plain_json = String::from_utf8(plain.encode().unwrap()).unwrap();
        assert!(!plain_json.contains("source_cardinality"));
        assert!(!plain_json.contains("target_cardinality"));

        let edge = FlowEdge::new("e", "a", "b")
            .source_handle("sql")
            .target_handle("rows")
            .source_cardinality("1")
            .target_cardinality("0..*");
        let document = Document::new(nodes.clone(), vec![edge.clone()], Viewport::default());
        let bytes = document.encode().unwrap();
        let json = String::from_utf8(bytes.clone()).unwrap();
        assert!(json.contains(r#""source_cardinality": "1""#));
        assert!(json.contains(r#""target_cardinality": "0..*""#));
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.edges[0], edge);

        let invalid = |source: Option<&str>, target: Option<&str>| {
            let mut bad = FlowEdge::new("e", "a", "b");
            bad.source_cardinality = source.map(Into::into);
            bad.target_cardinality = target.map(Into::into);
            Document::new(nodes.clone(), vec![bad], Viewport::default()).encode()
        };
        assert!(invalid(Some(""), None).is_err());
        assert!(invalid(Some(" 1"), None).is_err());
        assert!(invalid(None, Some("0..* ")).is_err());
        assert!(
            invalid(
                None,
                Some(
                    "line
break"
                )
            )
            .is_err()
        );
        assert!(invalid(Some(&"x".repeat(gpui_flow::MAX_CARDINALITY_LEN + 1)), None).is_err());
        assert!(invalid(Some(&"x".repeat(gpui_flow::MAX_CARDINALITY_LEN)), Some("*")).is_ok());
    }

    #[test]
    fn named_handles_enforce_cap_identifier_and_duplicate_rules() {
        use gpui_flow::{HandleDef, HandlePosition, HandleType};

        let node_with = |handles: Vec<HandleDef>| {
            Document::new(
                vec![FlowNode::new("a", 0., 0.).handles(handles)],
                vec![],
                Viewport::default(),
            )
            .encode()
        };
        let source = |id: &str| HandleDef {
            id: Some(id.to_owned().into()),
            handle_type: HandleType::Source,
            position: HandlePosition::Right,
            is_connectable: true,
            max_connections: None,
            color: None,
        };
        assert!(node_with(vec![source("sql")]).is_ok());
        assert!(node_with(vec![source(" sql")]).is_err());
        assert!(node_with(vec![source("")]).is_err());
        assert!(
            node_with(vec![source(
                "bad
id"
            )])
            .is_err()
        );
        assert!(node_with(vec![source(&"x".repeat(gpui_flow::MAX_HANDLE_ID_LEN + 1))]).is_err());
        assert!(
            node_with(vec![
                source(&"x".repeat(gpui_flow::MAX_HANDLE_ID_LEN)),
                HandleDef::target(HandlePosition::Left).id("rows"),
            ])
            .is_ok()
        );
        assert!(node_with(vec![source("sql"), source("sql")]).is_err());
        assert!(
            node_with(vec![
                source("shared"),
                HandleDef {
                    handle_type: HandleType::Target,
                    ..source("shared")
                },
            ])
            .is_ok()
        );
        let too_many: Vec<HandleDef> = (0..=gpui_flow::MAX_NODE_HANDLES)
            .map(|i| source(&format!("p{i}")))
            .collect();
        assert!(node_with(too_many).is_err());
        let at_cap: Vec<HandleDef> = (0..gpui_flow::MAX_NODE_HANDLES)
            .map(|i| source(&format!("p{i}")))
            .collect();
        assert!(node_with(at_cap).is_ok());
    }

    #[test]
    fn linked_page_references_are_optional_round_trip_and_validated() {
        let plain = FlowNode::new("plain", 0., 0.);
        let bytes = Document::new(vec![plain], vec![], Viewport::default())
            .encode()
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(json["nodes"][0].get("link_page").is_none());

        let linked = FlowNode::new("linked", 0., 0.).link_page("page-2");
        let bytes = Document::new(vec![linked], vec![], Viewport::default())
            .encode()
            .unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.nodes[0].link_page.as_deref(), Some("page-2"));

        let invalid = FlowNode::new("bad", 0., 0.).link_page("bad page!");
        assert!(
            Document::new(vec![invalid], vec![], Viewport::default())
                .encode()
                .is_err()
        );
        let too_long =
            FlowNode::new("long", 0., 0.).link_page("p".repeat(gpui_flow::MAX_PAGE_ID_LEN + 1));
        assert!(
            Document::new(vec![too_long], vec![], Viewport::default())
                .encode()
                .is_err()
        );
    }

    #[test]
    fn presentation_frames_round_trip_omit_when_empty_and_reject_invalid_references() {
        let nodes = vec![FlowNode::new("a", 0., 0.), FlowNode::new("b", 200., 0.)];
        let edges = vec![FlowEdge::new("e", "a", "b")];
        let default = Document::new(nodes.clone(), edges.clone(), Viewport::default());
        let default_json = String::from_utf8(default.encode().unwrap()).unwrap();
        assert!(!default_json.contains("presentation_frames"));

        let frame = gpui_flow::PresentationFrame {
            id: "slide-1".into(),
            title: "Request journey".into(),
            notes: "Watch the hop".into(),
            viewport: Some(Viewport {
                x: 12.,
                y: -8.,
                zoom: 1.25,
            }),
            target_node: Some("b".into()),
            reveal_nodes: vec!["a".into(), "b".into()],
            progressive: true,
            journey_edges: vec!["e".into()],
        };
        let document = Document::new(nodes.clone(), edges.clone(), Viewport::default())
            .with_presentation_frames(vec![frame.clone()]);
        let bytes = document.encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.presentation_frames, vec![frame.clone()]);

        let encode = |frames: Vec<gpui_flow::PresentationFrame>| {
            Document::new(nodes.clone(), edges.clone(), Viewport::default())
                .with_presentation_frames(frames)
                .encode()
        };
        let mut invalid = frame.clone();
        invalid.title.clear();
        assert!(encode(vec![invalid]).is_err());
        assert!(encode(vec![frame.clone(), frame.clone()]).is_err());

        let mut dangling_node = frame.clone();
        dangling_node.id = "slide-2".into();
        dangling_node.target_node = Some("missing".into());
        assert!(encode(vec![dangling_node]).is_err());

        let mut dangling_reveal = frame.clone();
        dangling_reveal.id = "slide-2".into();
        dangling_reveal.reveal_nodes = vec!["missing".into()];
        assert!(encode(vec![dangling_reveal]).is_err());

        let mut dangling_edge = frame.clone();
        dangling_edge.id = "slide-2".into();
        dangling_edge.journey_edges = vec!["missing".into()];
        assert!(encode(vec![dangling_edge]).is_err());

        let too_many: Vec<gpui_flow::PresentationFrame> = (0..=gpui_flow::MAX_PRESENTATION_FRAMES)
            .map(|i| {
                let mut item = frame.clone();
                item.id = format!("slide-{i}");
                item
            })
            .collect();
        assert!(encode(too_many).is_err());
    }

    #[test]
    fn visual_style_round_trips_omits_clean_and_reads_legacy_documents() {
        let nodes = vec![FlowNode::new("a", 0., 0.)];
        let clean = Document::new(nodes.clone(), vec![], Viewport::default());
        let clean_json = String::from_utf8(clean.encode().unwrap()).unwrap();
        assert!(!clean_json.contains("\"style\""));
        assert_eq!(
            Document::decode(clean_json.as_bytes()).unwrap().style,
            gpui_flow::VisualStyle::Clean
        );

        for style in [
            gpui_flow::VisualStyle::Pencil,
            gpui_flow::VisualStyle::Marker,
            gpui_flow::VisualStyle::Notebook,
            gpui_flow::VisualStyle::Blueprint,
            gpui_flow::VisualStyle::Architectural,
            gpui_flow::VisualStyle::Comic,
        ] {
            let document =
                Document::new(nodes.clone(), vec![], Viewport::default()).with_style(style);
            let bytes = document.encode().unwrap();
            let json = String::from_utf8(bytes.clone()).unwrap();
            assert!(json.contains(&format!("\"style\": \"{}\"", style.id())));
            let restored = Document::decode(&bytes).unwrap();
            assert_eq!(restored.style, style);
            assert_eq!(restored, document);
        }

        let legacy =
            br#"{"version":1,"nodes":[],"edges":[],"viewport":{"x":0.0,"y":0.0,"zoom":1.0}}"#;
        let decoded = Document::decode(legacy).unwrap();
        assert_eq!(decoded.style, gpui_flow::VisualStyle::Clean);
    }

    #[test]
    fn components_round_trip_omit_when_empty_and_validate_references() {
        let master = FlowNode::new("master", 0.0, 0.0)
            .label("Orders card")
            .size(176.0, 88.0);
        let def = gpui_flow::ComponentDef::from_node("comp-1".into(), "Orders".into(), &master);
        let overrides = gpui_flow::ComponentOverrides {
            label: true,
            fill: true,
            ..Default::default()
        };
        let instance = FlowNode::new("instance", 220.0, 0.0)
            .label("Custom orders")
            .component_id("comp-1")
            .component_overrides(overrides);
        let document = Document::new(vec![instance.clone()], vec![], Viewport::default())
            .with_components(vec![def.clone()]);
        let bytes = document.encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.components, vec![def.clone()]);
        assert_eq!(restored.nodes[0].component_id.as_deref(), Some("comp-1"));
        assert_eq!(restored.nodes[0].component_overrides, overrides);

        let plain = Document::new(
            vec![FlowNode::new("plain", 0.0, 0.0)],
            vec![],
            Viewport::default(),
        );
        let plain_json = String::from_utf8(plain.encode().unwrap()).unwrap();
        assert!(!plain_json.contains(r#""components""#));

        let unknown = Document::new(
            vec![FlowNode::new("orphan", 0.0, 0.0).component_id("comp-missing")],
            vec![],
            Viewport::default(),
        );
        assert!(unknown.encode().is_err());

        let invalid_id = Document::new(
            vec![FlowNode::new("bad", 0.0, 0.0).component_id("bad id")],
            vec![],
            Viewport::default(),
        )
        .with_components(vec![def.clone()]);
        assert!(invalid_id.encode().is_err());

        let orphan_overrides = Document::new(
            vec![FlowNode::new("orphan", 0.0, 0.0).component_overrides(overrides)],
            vec![],
            Viewport::default(),
        );
        assert!(orphan_overrides.encode().is_err());

        let invalid_def = gpui_flow::ComponentDef {
            name: " ".into(),
            ..def.clone()
        };
        assert!(
            Document::new(
                vec![FlowNode::new("plain", 0.0, 0.0)],
                vec![],
                Viewport::default()
            )
            .with_components(vec![invalid_def])
            .encode()
            .is_err()
        );
        assert!(
            Document::new(
                vec![FlowNode::new("plain", 0.0, 0.0)],
                vec![],
                Viewport::default()
            )
            .with_components(vec![def.clone(), def.clone()])
            .encode()
            .is_err()
        );
        let too_many: Vec<gpui_flow::ComponentDef> = (0..=gpui_flow::MAX_COMPONENTS)
            .map(|i| gpui_flow::ComponentDef {
                id: format!("comp-{i}"),
                ..def.clone()
            })
            .collect();
        assert!(
            Document::new(
                vec![FlowNode::new("plain", 0.0, 0.0)],
                vec![],
                Viewport::default()
            )
            .with_components(too_many)
            .encode()
            .is_err()
        );
    }

    #[test]
    fn version_snapshots_round_trip_omit_when_empty_and_reject_invalid_entries() {
        let nodes = vec![FlowNode::new("a", 0., 0.), FlowNode::new("b", 200., 0.)];
        let edges = vec![FlowEdge::new("e", "a", "b")];
        let default = Document::new(nodes.clone(), edges.clone(), Viewport::default());
        let default_json = String::from_utf8(default.encode().unwrap()).unwrap();
        assert!(!default_json.contains("versions"));
        let mut state = gpui_flow::FlowState::new(nodes.clone(), edges.clone());
        let snapshot = state.capture_version_snapshot(
            "Checkpoint",
            gpui_flow::SnapshotTrigger::Checkpoint,
            12,
        );
        let document = Document::new(nodes.clone(), edges.clone(), Viewport::default())
            .with_versions(vec![snapshot.clone()]);
        let bytes = document.encode().unwrap();
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.versions, vec![snapshot.clone()]);
        assert_eq!(restored.versions[0].label, "Checkpoint");

        let duplicate = Document::new(nodes.clone(), edges.clone(), Viewport::default())
            .with_versions(vec![snapshot.clone(), snapshot.clone()]);
        assert!(duplicate.encode().is_err());

        let mut invalid = snapshot.clone();
        invalid.label = "Bad	label".into();
        let invalid = Document::new(nodes.clone(), edges.clone(), Viewport::default())
            .with_versions(vec![invalid]);
        assert!(invalid.encode().is_err());

        let mut too_many = Vec::new();
        for index in 0..=gpui_flow::MAX_VERSION_SNAPSHOTS {
            let mut item = snapshot.clone();
            item.id = format!("snap-{index}");
            too_many.push(item);
        }
        let too_many = Document::new(nodes, edges, Viewport::default()).with_versions(too_many);
        assert!(too_many.encode().is_err());
    }

    #[test]
    fn design_system_round_trips_omits_default_and_rejects_invalid_tokens() {
        let nodes = vec![
            FlowNode::new("default", 0.0, 0.0),
            FlowNode::new("risk", 20.0, 0.0).semantic_role(gpui_flow::SemanticRole::Risk),
        ];
        let default_doc = Document::new(nodes, vec![], Viewport::default());
        let default_json = String::from_utf8(default_doc.encode().unwrap()).unwrap();
        assert!(!default_json.contains("design_system"));
        let from_default = Document::decode(default_json.as_bytes()).unwrap();
        assert!(from_default.design_system.is_default());
        assert_eq!(from_default, default_doc);

        let token = gpui_flow::RoleToken {
            fill: 0x123456,
            stroke: 0xabcdef,
            font: gpui_flow::TextFont::Mono,
            radius: Some(12),
            stroke_width: Some(3),
        };
        let mut design_system =
            gpui_flow::DesignSystem::from_preset(gpui_flow::DesignSystemPreset::ExecutiveSlate);
        design_system.set_role_token(gpui_flow::SemanticRole::Risk, token);
        let document = Document::new(default_doc.nodes.clone(), vec![], Viewport::default())
            .with_design_system(design_system.clone());
        let bytes = document.encode().unwrap();
        let json = String::from_utf8(bytes.clone()).unwrap();
        assert!(json.contains(r#""design_system""#));
        assert!(json.contains(r#""preset": "executive-slate""#));
        assert!(json.contains(r#""semantic_role": "risk""#));
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.design_system, design_system);
        assert_eq!(
            restored.design_system.token(gpui_flow::SemanticRole::Risk),
            token
        );
        assert_eq!(
            restored.nodes[1].semantic_role,
            Some(gpui_flow::SemanticRole::Risk)
        );
        assert_eq!(restored, document);

        let mut invalid =
            gpui_flow::DesignSystem::from_preset(gpui_flow::DesignSystemPreset::Default);
        invalid.set_role_token(
            gpui_flow::SemanticRole::Service,
            gpui_flow::RoleToken {
                fill: 0xffffff,
                stroke: 0x000000,
                font: gpui_flow::TextFont::Auto,
                radius: Some(33),
                stroke_width: None,
            },
        );
        let invalid_doc = Document::new(default_doc.nodes.clone(), vec![], Viewport::default())
            .with_design_system(invalid);
        assert!(invalid_doc.encode().is_err());
    }

    #[test]
    fn tool_defaults_round_trip_omit_when_empty_and_reject_invalid_values() {
        let nodes = vec![FlowNode::new("a", 0.0, 0.0)];
        let empty = Document::new(nodes.clone(), vec![], Viewport::default());
        let empty_json = String::from_utf8(empty.encode().unwrap()).unwrap();
        assert!(!empty_json.contains("tool_defaults"));
        let legacy = Document::decode(empty_json.as_bytes()).unwrap();
        assert_eq!(legacy.tool_defaults, gpui_flow::ToolDefaults::default());
        assert_eq!(legacy, empty);

        let defaults = gpui_flow::ToolDefaults {
            rectangle: gpui_flow::ShapeToolDefaults {
                fill: Some(0xdceaff),
                stroke: Some(0x147565),
                stroke_width: Some(3),
            },
            diamond: gpui_flow::ShapeToolDefaults {
                fill: Some(0xffefbb),
                stroke: None,
                stroke_width: None,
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
                taper: Some(true),
                smoothing: Some(false),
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
        let document = Document::new(nodes.clone(), vec![], Viewport::default())
            .with_tool_defaults(defaults.clone());
        let bytes = document.encode().unwrap();
        let json = String::from_utf8(bytes.clone()).unwrap();
        assert!(json.contains(r#""tool_defaults""#));
        assert!(json.contains(r#""diamond""#));
        assert!(!json.contains(r#""ellipse""#));
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.tool_defaults, defaults);
        assert_eq!(restored, document);

        for invalid in [
            gpui_flow::ToolDefaults {
                rectangle: gpui_flow::ShapeToolDefaults {
                    fill: Some(0x0100_0000),
                    ..Default::default()
                },
                ..Default::default()
            },
            gpui_flow::ToolDefaults {
                ellipse: gpui_flow::ShapeToolDefaults {
                    stroke: Some(0x0100_0000),
                    ..Default::default()
                },
                ..Default::default()
            },
            gpui_flow::ToolDefaults {
                rectangle: gpui_flow::ShapeToolDefaults {
                    stroke_width: Some(0),
                    ..Default::default()
                },
                ..Default::default()
            },
            gpui_flow::ToolDefaults {
                pencil: gpui_flow::PencilToolDefaults {
                    color: Some(0x0100_0000),
                    ..Default::default()
                },
                ..Default::default()
            },
            gpui_flow::ToolDefaults {
                pencil: gpui_flow::PencilToolDefaults {
                    width: Some(gpui_flow::MAX_TOOL_STROKE_WIDTH + 1),
                    ..Default::default()
                },
                ..Default::default()
            },
        ] {
            let invalid = Document::new(nodes.clone(), vec![], Viewport::default())
                .with_tool_defaults(invalid);
            assert_eq!(invalid.encode().unwrap_err(), "Invalid tool defaults");
        }

        let legacy_json =
            br#"{"version":1,"nodes":[],"edges":[],"viewport":{"x":0.0,"y":0.0,"zoom":1.0}}"#;
        let legacy = Document::decode(legacy_json).unwrap();
        assert_eq!(legacy.tool_defaults, gpui_flow::ToolDefaults::default());
    }

    #[test]
    fn stroke_pressures_round_trip_omit_when_empty_and_validate() {
        let mut node = FlowNode::new("ink", 0.0, 0.0).node_type("pencil");
        node.width = Some(40.0);
        node.height = Some(20.0);
        node.stroke_points = vec![FlowPoint::new(0.1, 0.2), FlowPoint::new(0.4, 0.5)];

        let empty_json = String::from_utf8(
            Document::new(vec![node.clone()], vec![], Viewport::default())
                .encode()
                .unwrap(),
        )
        .unwrap();
        assert!(!empty_json.contains("stroke_pressures"));

        node.stroke_pressures = vec![0.25, 0.8];
        let document = Document::new(vec![node.clone()], vec![], Viewport::default());
        let bytes = document.encode().unwrap();
        let json = String::from_utf8(bytes.clone()).unwrap();
        assert!(json.contains("\"stroke_pressures\""));
        let restored = Document::decode(&bytes).unwrap();
        assert_eq!(restored.nodes[0].stroke_pressures, vec![0.25, 0.8]);
        assert_eq!(restored, document);

        for pressures in [
            vec![0.5],
            vec![0.5, 0.5, 0.5],
            vec![f32::NAN, 0.5],
            vec![f32::INFINITY, 0.5],
            vec![1.1, 0.5],
            vec![-0.1, 0.5],
        ] {
            let mut invalid = node.clone();
            invalid.stroke_pressures = pressures;
            let error = Document::new(vec![invalid], vec![], Viewport::default())
                .encode()
                .unwrap_err();
            assert_eq!(error, "Node ink has invalid stroke pressures");
        }
    }
}
