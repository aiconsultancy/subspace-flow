//! Lossy Excalidraw (`.excalidraw` v2 JSON) exporter and importer for the
//! Whiteboard Space, with explicit reporting of every dropped or approximated
//! property or element.

use std::collections::{HashMap, HashSet};

use gpui_flow::{EdgeType, FlowEdge, FlowNode, MarkerType, NodeShape};
use serde::{Deserialize, Serialize};

use crate::flow_space::ACCENT_BLUE;
use crate::spaces::whiteboard::WhiteboardSpace;
use crate::spaces::whiteboard_mermaid::LossItem;

#[derive(Clone, Debug)]
pub struct ExcalidrawExport {
    pub json: String,
    pub losses: Vec<LossItem>,
}

#[derive(Clone, Debug)]
pub struct ExcalidrawImport {
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub losses: Vec<LossItem>,
}

impl ExcalidrawImport {
    fn parse_error(message: impl Into<String>) -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            losses: vec![LossItem::new("Parse", message)],
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExcalidrawFile {
    #[serde(rename = "type")]
    file_type: String,
    version: u32,
    #[serde(default)]
    source: String,
    elements: Vec<ExcalidrawElement>,
    #[serde(default)]
    app_state: ExcalidrawAppState,
    #[serde(default)]
    files: HashMap<String, serde_json::Value>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ExcalidrawAppState {
    view_background_color: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
struct ExcalidrawRoundness {
    #[serde(rename = "type")]
    kind: u32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct ExcalidrawBinding {
    element_id: String,
    focus: f32,
    gap: f32,
}

#[derive(Serialize, Deserialize, Clone)]
struct ExcalidrawBoundRef {
    id: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct ExcalidrawElement {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    angle: f32,
    stroke_color: Option<String>,
    background_color: Option<String>,
    fill_style: Option<String>,
    stroke_width: Option<u32>,
    stroke_style: Option<String>,
    roughness: Option<u32>,
    opacity: Option<u32>,
    group_ids: Vec<String>,
    roundness: Option<ExcalidrawRoundness>,
    seed: Option<u32>,
    version: Option<u32>,
    version_nonce: Option<u32>,
    is_deleted: bool,
    #[serde(deserialize_with = "null_default")]
    bound_elements: Vec<ExcalidrawBoundRef>,
    text: Option<String>,
    original_text: Option<String>,
    font_size: Option<u32>,
    font_family: Option<u32>,
    text_align: Option<String>,
    vertical_align: Option<String>,
    line_height: Option<f32>,
    auto_resize: Option<bool>,
    container_id: Option<String>,
    start_binding: Option<ExcalidrawBinding>,
    end_binding: Option<ExcalidrawBinding>,
    start_arrowhead: Option<String>,
    end_arrowhead: Option<String>,
    points: Option<Vec<[f32; 2]>>,
}

fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

impl ExcalidrawElement {
    fn base(id: String, kind: &str, x: f32, y: f32, width: f32, height: f32, seed: u32) -> Self {
        Self {
            id,
            kind: kind.to_string(),
            x,
            y,
            width,
            height,
            fill_style: Some("hachure".to_string()),
            stroke_width: Some(2),
            stroke_style: Some("solid".to_string()),
            roughness: Some(1),
            opacity: Some(100),
            seed: Some(seed),
            version: Some(1),
            version_nonce: Some(seed.wrapping_mul(31).wrapping_add(7)),
            ..Default::default()
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text_el(
        id: String,
        rect: (f32, f32, f32, f32),
        seed: u32,
        color_hex: String,
        text: &str,
        font_size: u32,
        centered: bool,
        container_id: Option<String>,
    ) -> Self {
        let mut el = Self::base(id, "text", rect.0, rect.1, rect.2, rect.3, seed);
        el.stroke_color = Some(color_hex);
        el.background_color = Some("transparent".to_string());
        el.text = Some(text.to_string());
        el.original_text = Some(text.to_string());
        el.font_size = Some(font_size);
        el.font_family = Some(1);
        el.text_align = Some(if centered { "center" } else { "left" }.to_string());
        el.vertical_align = Some(if centered { "middle" } else { "top" }.to_string());
        el.line_height = Some(1.25);
        el.auto_resize = container_id.is_none().then_some(true).or(Some(true));
        el.container_id = container_id;
        el
    }
}

fn format_hex(color: u32) -> String {
    format!("#{color:06x}")
}

fn label_id(id: &str, used: &mut HashSet<String>) -> String {
    let base = format!("{id}-label");
    let mut candidate = base.clone();
    let mut suffix = 2;
    while !used.insert(candidate.clone()) {
        candidate = format!("{base}-{suffix}");
        suffix += 1;
    }
    candidate
}

fn parse_hex(raw: Option<&str>) -> Option<u32> {
    let s = raw?.trim().strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

fn node_dims(node: &FlowNode) -> (f32, f32) {
    let w = node
        .width
        .or_else(|| node.measured_width.map(|p| p.as_f32()))
        .unwrap_or(160.0);
    let h = node
        .height
        .or_else(|| node.measured_height.map(|p| p.as_f32()))
        .unwrap_or(68.0);
    (w, h)
}

/// Compute perimeter exit/entry points between two axis-aligned rects with a gap.
fn rect_perimeter_points(
    src: (f32, f32, f32, f32),
    dst: (f32, f32, f32, f32),
    gap: f32,
) -> ((f32, f32), (f32, f32)) {
    let scx = src.0 + src.2 * 0.5;
    let scy = src.1 + src.3 * 0.5;
    let dcx = dst.0 + dst.2 * 0.5;
    let dcy = dst.1 + dst.3 * 0.5;
    let dx = dcx - scx;
    let dy = dcy - scy;

    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            ((src.0 + src.2 + gap, scy), (dst.0 - gap, dcy))
        } else {
            ((src.0 - gap, scy), (dst.0 + dst.2 + gap, dcy))
        }
    } else if dy >= 0.0 {
        ((scx, src.1 + src.3 + gap), (dcx, dst.1 - gap))
    } else {
        ((scx, src.1 - gap), (dcx, dst.1 + dst.3 + gap))
    }
}

/// Export Whiteboard nodes and edges to `.excalidraw` v2 JSON, collecting an
/// explicit list of every property lost or approximated.
pub fn export_to_excalidraw(nodes: &[FlowNode], edges: &[FlowEdge]) -> ExcalidrawExport {
    let mut elements = Vec::new();
    let mut losses = Vec::new();
    let mut node_rects: HashMap<&str, (f32, f32, f32, f32)> = HashMap::new();
    let mut shape_elem_indices: HashMap<&str, usize> = HashMap::new();
    let mut aspect_locked_count = 0usize;
    let mut used_ids: HashSet<String> = nodes
        .iter()
        .map(|node| node.id.to_string())
        .chain(edges.iter().map(|edge| edge.id.to_string()))
        .collect();

    for node in nodes {
        if node.hidden {
            losses.push(LossItem {
                category: "Visibility",
                message: format!("Hidden node \"{}\" omitted from Excalidraw", node.label),
            });
            continue;
        }
        let shape = node.shape.unwrap_or(NodeShape::RoundedRect);
        let (w, h) = node_dims(node);
        let color_hex = format_hex(node.stroke_color.unwrap_or(ACCENT_BLUE));
        node_rects.insert(node.id.as_ref(), (node.position.x, node.position.y, w, h));

        if node.keep_aspect_ratio {
            aspect_locked_count += 1;
        }

        let seed = (elements.len() as u32 + 1).wrapping_mul(104729);
        if shape == NodeShape::Text {
            let est_w = (node.label.chars().count() as f32 * 10.5).max(w);
            elements.push(ExcalidrawElement::text_el(
                node.id.to_string(),
                (node.position.x, node.position.y, est_w, h.max(24.0)),
                seed,
                color_hex,
                &node.label,
                16,
                false,
                None,
            ));
            continue;
        }

        let (kind, roundness) = match shape {
            NodeShape::Rectangle => ("rectangle", None),
            NodeShape::RoundedRect => ("rectangle", Some(ExcalidrawRoundness { kind: 3 })),
            NodeShape::Ellipse => ("ellipse", Some(ExcalidrawRoundness { kind: 2 })),
            NodeShape::Diamond => ("diamond", Some(ExcalidrawRoundness { kind: 2 })),
            NodeShape::Text => unreachable!(),
        };

        let label_id = label_id(&node.id, &mut used_ids);
        let mut shape_el = ExcalidrawElement::base(
            node.id.to_string(),
            kind,
            node.position.x,
            node.position.y,
            w,
            h,
            seed,
        );
        shape_el.stroke_color = Some(color_hex.clone());
        shape_el.background_color = Some(
            node.fill_color
                .map(format_hex)
                .unwrap_or_else(|| "transparent".to_string()),
        );
        shape_el.fill_style = Some("solid".to_string());
        shape_el.roundness = roundness;
        if !node.label.is_empty() {
            shape_el.bound_elements.push(ExcalidrawBoundRef {
                id: label_id.clone(),
                kind: "text".to_string(),
            });
        }
        let shape_idx = elements.len();
        shape_elem_indices.insert(node.id.as_ref(), shape_idx);
        elements.push(shape_el);

        if !node.label.is_empty() {
            elements.push(ExcalidrawElement::text_el(
                label_id,
                (
                    node.position.x + 8.0,
                    node.position.y + (h - 20.0) * 0.5,
                    (w - 16.0).max(20.0),
                    20.0,
                ),
                seed.wrapping_add(17),
                color_hex,
                &node.label,
                16,
                true,
                Some(node.id.to_string()),
            ));
        }
    }

    let mut animated_edges = 0usize;
    let mut routed_edges = 0usize;

    for edge in edges {
        if edge.hidden {
            losses.push(LossItem {
                category: "Visibility",
                message: format!("Hidden edge {} omitted from Excalidraw", edge.id),
            });
            continue;
        }
        let (Some(&src_rect), Some(&dst_rect)) = (
            node_rects.get(edge.source.as_ref()),
            node_rects.get(edge.target.as_ref()),
        ) else {
            losses.push(LossItem {
                category: "Edge",
                message: format!("Edge {} omitted: endpoint missing or hidden", edge.id),
            });
            continue;
        };
        let ((sx, sy), (tx, ty)) = rect_perimeter_points(src_rect, dst_rect, 6.0);
        let seed = (elements.len() as u32 + 1).wrapping_mul(104729);
        let color_hex = format_hex(edge.color.unwrap_or(ACCENT_BLUE));
        let mut arrow_el = ExcalidrawElement::base(
            edge.id.to_string(),
            "arrow",
            sx,
            sy,
            (tx - sx).abs(),
            (ty - sy).abs(),
            seed,
        );
        arrow_el.stroke_color = Some(color_hex.clone());
        arrow_el.background_color = Some("transparent".to_string());
        arrow_el.stroke_style = Some(if edge.dashed { "dashed" } else { "solid" }.to_string());
        arrow_el.roundness = Some(ExcalidrawRoundness { kind: 2 });
        arrow_el.start_binding = Some(ExcalidrawBinding {
            element_id: edge.source.to_string(),
            focus: 0.0,
            gap: 6.0,
        });
        arrow_el.end_binding = Some(ExcalidrawBinding {
            element_id: edge.target.to_string(),
            focus: 0.0,
            gap: 6.0,
        });
        arrow_el.end_arrowhead = Some("arrow".to_string());
        arrow_el.points = Some(vec![[0.0, 0.0], [tx - sx, ty - sy]]);

        // Register bidirectional arrow binding on source and target shapes
        if let Some(&src_idx) = shape_elem_indices.get(edge.source.as_ref()) {
            elements[src_idx].bound_elements.push(ExcalidrawBoundRef {
                id: edge.id.to_string(),
                kind: "arrow".to_string(),
            });
        }
        if let Some(&dst_idx) = shape_elem_indices.get(edge.target.as_ref()) {
            elements[dst_idx].bound_elements.push(ExcalidrawBoundRef {
                id: edge.id.to_string(),
                kind: "arrow".to_string(),
            });
        }

        if let Some(lbl) = edge.label.as_deref().filter(|l| !l.trim().is_empty()) {
            let lbl_id = label_id(&edge.id, &mut used_ids);
            arrow_el.bound_elements.push(ExcalidrawBoundRef {
                id: lbl_id.clone(),
                kind: "text".to_string(),
            });
            elements.push(arrow_el);

            let mut lbl_el = ExcalidrawElement::text_el(
                lbl_id,
                ((sx + tx) * 0.5, (sy + ty) * 0.5, 80.0, 18.0),
                seed.wrapping_add(19),
                color_hex,
                lbl,
                14,
                true,
                Some(edge.id.to_string()),
            );
            lbl_el.auto_resize = None;
            elements.push(lbl_el);
        } else {
            elements.push(arrow_el);
        }

        if edge.animated || edge.particle {
            animated_edges += 1;
        }
        if !matches!(edge.edge_type, EdgeType::Straight) {
            routed_edges += 1;
        }
    }

    if animated_edges > 0 {
        losses.push(LossItem {
            category: "Animation",
            message: format!(
                "Marching-ant / pulse animation on {animated_edges} edge(s) dropped (Excalidraw is static)"
            ),
        });
    }
    if routed_edges > 0 {
        losses.push(LossItem {
            category: "Routing",
            message: format!(
                "Bezier/SmoothStep curve routing on {routed_edges} edge(s) approximated to bound arrows"
            ),
        });
    }
    if !edges.is_empty() {
        losses.push(LossItem {
            category: "Handles",
            message: "Specific port handle IDs approximated to element-level Excalidraw bindings"
                .to_string(),
        });
    }
    if aspect_locked_count > 0 {
        losses.push(LossItem {
            category: "Constraints",
            message: format!(
                "Aspect-ratio lock on {aspect_locked_count} shape(s) not stored in .excalidraw"
            ),
        });
    }
    losses.push(LossItem {
        category: "Appearance",
        message: "Native translucent fills become solid RGB fills; text uses Virgil 16px and theme-independent stroke colour. Resize limits and editor state are not stored.".to_string(),
    });
    if !edges.is_empty() {
        losses.push(LossItem {
            category: "Edge Style",
            message: "Arrowheads become end arrows, stroke widths become 2px, and label positions and custom routing are recomputed.".to_string(),
        });
    }

    let doc = ExcalidrawFile {
        file_type: "excalidraw".to_string(),
        version: 2,
        source: "subspace-flow".to_string(),
        elements,
        app_state: ExcalidrawAppState {
            view_background_color: Some("#16181d".to_string()),
        },
        files: HashMap::new(),
    };

    let json = serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string());
    ExcalidrawExport { json, losses }
}

/// Import an `.excalidraw` v2 JSON string back into Whiteboard `FlowNode`s and
/// `FlowEdge`s, reporting every unsupported element or dropped property.
pub fn import_from_excalidraw(raw_json: &str) -> ExcalidrawImport {
    let mut losses = Vec::new();
    let parsed: ExcalidrawFile = match serde_json::from_str(raw_json) {
        Ok(file) => file,
        Err(err) => {
            return ExcalidrawImport::parse_error(format!("Invalid .excalidraw JSON: {err}"));
        }
    };
    if parsed.file_type != "excalidraw" || parsed.version != 2 {
        return ExcalidrawImport::parse_error("Expected an Excalidraw v2 document");
    }
    let elements: Vec<_> = parsed.elements.iter().filter(|el| !el.is_deleted).collect();
    let mut ids = HashSet::new();
    if elements.iter().any(|el| !ids.insert(&el.id)) {
        return ExcalidrawImport::parse_error("Duplicate Excalidraw element IDs");
    }
    // Deleted labels must not replace surviving container text.
    let mut container_labels: HashMap<String, String> = HashMap::new();
    for el in &elements {
        if el.kind == "text"
            && let Some(cid) = &el.container_id
            && let Some(text) = &el.text
        {
            container_labels.insert(cid.clone(), text.clone());
        }
    }

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut rotated_count = 0usize;
    let mut skipped_kinds: Vec<String> = Vec::new();
    let mut unbound_arrows = 0usize;

    for el in &elements {
        if !el.x.is_finite() || !el.y.is_finite() || !el.width.is_finite() || !el.height.is_finite()
        {
            losses.push(LossItem {
                category: "Parse",
                message: format!("Invalid geometry for {}", el.id),
            });
            continue;
        }
        if el.angle.abs() > 0.01 {
            rotated_count += 1;
        }
        match el.kind.as_str() {
            "rectangle" | "ellipse" | "diamond" => {
                let shape = match el.kind.as_str() {
                    "ellipse" => NodeShape::Ellipse,
                    "diamond" => NodeShape::Diamond,
                    _ if el.roundness.is_some() => NodeShape::RoundedRect,
                    _ => NodeShape::Rectangle,
                };
                let label = container_labels
                    .get(&el.id)
                    .cloned()
                    .unwrap_or_else(|| el.id.clone());
                let color = parse_hex(el.stroke_color.as_deref()).unwrap_or(ACCENT_BLUE);
                let mut node = FlowNode::new(el.id.clone(), el.x, el.y)
                    .label(label)
                    .node_type("shape")
                    .shape(shape)
                    .stroke_color(color)
                    .size(el.width.max(1.0), el.height.max(1.0))
                    .min_size(84.0, 36.0)
                    .max_size(420.0, 260.0)
                    .resizable(true)
                    .handles(WhiteboardSpace::shape_handles(shape));
                node.fill_color = parse_hex(el.background_color.as_deref());
                nodes.push(node);
            }
            "text" => {
                if el.container_id.is_some() {
                    continue;
                }
                let color = parse_hex(el.stroke_color.as_deref()).unwrap_or(ACCENT_BLUE);
                let text = el.text.clone().unwrap_or_default();
                let node = FlowNode::new(el.id.clone(), el.x, el.y)
                    .label(text)
                    .node_type("shape")
                    .shape(NodeShape::Text)
                    .stroke_color(color)
                    .fill_color(color)
                    .size(el.width.max(120.0), el.height.max(32.0))
                    .resizable(true);
                nodes.push(node);
            }
            "arrow" => {
                let (Some(start), Some(end)) = (&el.start_binding, &el.end_binding) else {
                    unbound_arrows += 1;
                    continue;
                };
                let color = parse_hex(el.stroke_color.as_deref()).unwrap_or(ACCENT_BLUE);
                let dashed = el.stroke_style.as_deref() == Some("dashed");
                let mut edge = FlowEdge::new(
                    el.id.clone(),
                    start.element_id.clone(),
                    end.element_id.clone(),
                )
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .dashed(dashed)
                .color(color)
                .stroke_width(2.2)
                .marker_end(MarkerType::ArrowClosed);
                if let Some(lbl) = container_labels.get(&el.id) {
                    edge = edge.label(lbl.clone());
                }
                edges.push(edge);
            }
            other => {
                skipped_kinds.push(other.to_string());
            }
        }
    }

    let node_ids: std::collections::HashSet<_> = nodes.iter().map(|node| node.id.clone()).collect();
    edges.retain(|edge| {
        let keep = node_ids.contains(&edge.source) && node_ids.contains(&edge.target);
        if !keep {
            losses.push(LossItem {
                category: "Arrows",
                message: format!("Arrow {} dropped: endpoint deleted or unsupported", edge.id),
            });
        }
        keep
    });
    if !elements.is_empty() {
        losses.push(LossItem {
            category: "Appearance",
            message: "RGB fills use native translucent rendering. Fill pattern, opacity, roughness, stroke style/width, font, alignment and text metrics are approximated; grouping, files and app state are not imported. Resize constraints use native defaults and non-positive sizes are clamped. Arrows use native step routing and end arrowheads.".to_string(),
        });
    }
    if rotated_count > 0 {
        losses.push(LossItem {
            category: "Rotation",
            message: format!("Non-zero rotation angle on {rotated_count} element(s) reset to 0°"),
        });
    }
    if unbound_arrows > 0 {
        losses.push(LossItem {
            category: "Arrows",
            message: format!(
                "{unbound_arrows} free-floating arrow(s) without start/end bindings dropped"
            ),
        });
    }
    if !skipped_kinds.is_empty() {
        losses.push(LossItem {
            category: "Elements",
            message: format!(
                "Unsupported Excalidraw element(s) skipped: {}",
                skipped_kinds.join(", ")
            ),
        });
    }

    ExcalidrawImport {
        nodes,
        edges,
        losses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::whiteboard::WhiteboardSpace;

    #[test]
    fn accepts_null_bound_elements_on_shapes_and_text() {
        let source = r#"{
            "type":"excalidraw","version":2,"elements":[
                {"id":"a","type":"rectangle","width":100,"height":60,"boundElements":null},
                {"id":"label","type":"text","text":"Label","containerId":"a","boundElements":null},
                {"id":"note","type":"text","text":"Note","boundElements":null}
            ]
        }"#;
        let imported = import_from_excalidraw(source);
        assert!(!imported.losses.iter().any(|loss| loss.category == "Parse"));
        assert_eq!(imported.nodes.len(), 2);
        assert_eq!(imported.nodes[0].label.as_ref(), "Label");
        assert_eq!(imported.nodes[1].label.as_ref(), "Note");
    }

    #[test]
    fn deleted_shapes_labels_and_arrows_are_not_resurrected() {
        let source = r#"{
            "type":"excalidraw","version":2,"elements":[
                {"id":"a","type":"rectangle","width":100,"height":60},
                {"id":"b","type":"rectangle","isDeleted":true},
                {"id":"label","type":"text","text":"Deleted","containerId":"a","isDeleted":true},
                {"id":"e","type":"arrow","startBinding":{"elementId":"a"},"endBinding":{"elementId":"b"}},
                {"id":"deleted-arrow","type":"arrow","isDeleted":true}
            ]
        }"#;
        let imported = import_from_excalidraw(source);
        assert_eq!(imported.nodes.len(), 1);
        assert_eq!(imported.nodes[0].label.as_ref(), "a");
        assert!(imported.edges.is_empty());
        assert!(imported.losses.iter().any(|loss| loss.category == "Arrows"));
    }

    #[test]
    fn distinct_fill_and_stroke_survive_round_trip() {
        let node = FlowNode::new("a", 0.0, 0.0)
            .shape(NodeShape::Rectangle)
            .stroke_color(0x112233)
            .fill_color(0xaabbcc);
        let exported = export_to_excalidraw(&[node], &[]);
        let imported = import_from_excalidraw(&exported.json);
        assert_eq!(imported.nodes[0].stroke_color, Some(0x112233));
        assert_eq!(imported.nodes[0].fill_color, Some(0xaabbcc));
        assert!(
            exported
                .losses
                .iter()
                .any(|loss| loss.message.contains("fills"))
        );
    }

    #[test]
    fn generated_label_ids_do_not_collide_with_real_elements() {
        let nodes = vec![
            FlowNode::new("a", 0.0, 0.0).label("First"),
            FlowNode::new("a-label", 100.0, 0.0).label("Second"),
        ];
        let exported = export_to_excalidraw(&nodes, &[]);
        let imported = import_from_excalidraw(&exported.json);
        assert_eq!(imported.nodes.len(), 2);
        assert!(!imported.losses.iter().any(|loss| loss.category == "Parse"));
        assert_eq!(imported.nodes[0].label.as_ref(), "First");
        assert_eq!(imported.nodes[1].label.as_ref(), "Second");
    }

    #[test]
    fn rejects_wrong_document_type_version_and_duplicate_ids() {
        for source in [
            r#"{"type":"other","version":2,"elements":[]}"#,
            r#"{"type":"excalidraw","version":3,"elements":[]}"#,
            r#"{"type":"excalidraw","version":2,"elements":[{"id":"a","type":"text"},{"id":"a","type":"text"}]}"#,
            "not json",
        ] {
            assert!(
                import_from_excalidraw(source)
                    .losses
                    .iter()
                    .any(|loss| loss.category == "Parse")
            );
        }
    }

    #[test]
    fn exports_valid_excalidraw_v2_json_and_reports_losses() {
        let (nodes, edges) = WhiteboardSpace::initial_graph();
        let exported = export_to_excalidraw(&nodes, &edges);
        assert!(exported.json.contains("\"type\": \"excalidraw\""));
        assert!(exported.json.contains("\"version\": 2"));
        assert!(exported.json.contains("\"diamond\""));
        assert!(exported.json.contains("\"ellipse\""));
        assert!(exported.losses.iter().any(|l| l.category == "Animation"));
        assert!(exported.losses.iter().any(|l| l.category == "Routing"));
    }

    #[test]
    fn imports_excalidraw_and_reports_unsupported_elements_and_rotation() {
        let json = r##"{
            "type": "excalidraw",
            "version": 2,
            "source": "test",
            "elements": [
                { "id": "r1", "type": "rectangle", "x": 10, "y": 20, "width": 120, "height": 60, "angle": 0.4, "strokeColor": "#3b82f6" },
                { "id": "fd1", "type": "freedraw", "x": 0, "y": 0, "width": 50, "height": 50 },
                { "id": "a1", "type": "arrow", "x": 0, "y": 0, "width": 80, "height": 10 }
            ]
        }"##;
        let imported = import_from_excalidraw(json);
        assert_eq!(imported.nodes.len(), 1);
        assert_eq!(imported.edges.len(), 0);
        assert!(imported.losses.iter().any(|l| l.category == "Rotation"));
        assert!(imported.losses.iter().any(|l| l.category == "Elements"));
        assert!(imported.losses.iter().any(|l| l.category == "Arrows"));
    }

    #[test]
    fn excalidraw_round_trip_preserves_positions_sizes_colors_text_and_edges() {
        let (orig_nodes, orig_edges) = WhiteboardSpace::initial_graph();
        let exported = export_to_excalidraw(&orig_nodes, &orig_edges);
        let imported = import_from_excalidraw(&exported.json);

        // Unlike Mermaid, Excalidraw preserves ALL 8 nodes including free-standing Text!
        assert_eq!(imported.nodes.len(), orig_nodes.len());
        assert_eq!(imported.edges.len(), orig_edges.len());

        let orig_auth = orig_nodes
            .iter()
            .find(|n| n.id.as_ref() == "wb-auth")
            .unwrap();
        let imp_auth = imported
            .nodes
            .iter()
            .find(|n| n.id.as_ref() == "wb-auth")
            .unwrap();
        assert_eq!(imp_auth.shape, Some(NodeShape::Diamond));
        assert_eq!(imp_auth.position.x, orig_auth.position.x);
        assert_eq!(imp_auth.position.y, orig_auth.position.y);
        assert_eq!(imp_auth.width, orig_auth.width);
        assert_eq!(imp_auth.stroke_color, orig_auth.stroke_color);

        // Dashed edge & label preserved
        assert!(
            imported
                .edges
                .iter()
                .any(|e| e.dashed && e.label.as_deref() == Some("no"))
        );
    }

    #[test]
    fn excalidraw_export_meets_v2_destination_schema() {
        let (nodes, edges) = WhiteboardSpace::initial_graph();
        let exported = export_to_excalidraw(&nodes, &edges);
        let v: serde_json::Value = serde_json::from_str(&exported.json).unwrap();
        assert_eq!(v["type"], "excalidraw");
        assert_eq!(v["version"], 2);
        assert!(v["files"].is_object());
        let first = &v["elements"][0];
        assert!(first["seed"].is_number());
        assert!(first["versionNonce"].is_number());
        assert_eq!(first["isDeleted"], false);
        assert_eq!(first["roughness"], 1);
        assert!(
            v["elements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|el| { el["type"] == "arrow" && el["endArrowhead"] == "arrow" })
        );

        // Verify real measured dimensions (not 160x68 fallback) & bidirectional arrow bindings
        let els = v["elements"].as_array().unwrap();
        let title = els.iter().find(|e| e["id"] == "wb-title").unwrap();
        assert!(title["width"].as_f64().unwrap() >= 340.0);
        let auth = els.iter().find(|e| e["id"] == "wb-auth").unwrap();
        assert_eq!(auth["height"].as_f64().unwrap(), 88.0);
        let client = els.iter().find(|e| e["id"] == "wb-client").unwrap();
        assert!(
            client["boundElements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|b| b["id"] == "wb-e1" && b["type"] == "arrow")
        );
        // Arrow wb-e1 starts at right perimeter of wb-client (40 + 140 + 6 = 186), not center (110)
        let e1 = els.iter().find(|e| e["id"] == "wb-e1").unwrap();
        assert!((e1["x"].as_f64().unwrap() - 186.0).abs() < 1.0);
    }
}
