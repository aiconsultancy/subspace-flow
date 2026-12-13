//! Lossy Mermaid Flowchart (`flowchart LR` / `TD`) exporter and importer for
//! the Whiteboard Space, with explicit reporting of every dropped or
//! approximated property.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

use gpui_flow::{EdgeType, FlowEdge, FlowNode, HandleDef, HandlePosition, MarkerType, NodeShape};

use crate::flow_space::{ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LossItem {
    pub category: &'static str,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct MermaidExport {
    pub source: String,
    pub losses: Vec<LossItem>,
}

#[derive(Clone, Debug)]
pub struct MermaidImport {
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub losses: Vec<LossItem>,
}

fn sanitize_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("n_{out}")
    } else {
        out
    }
}

fn escape_label(raw: &str) -> String {
    raw.replace('"', "'").replace('\n', " ")
}

/// Export Whiteboard nodes and edges to Mermaid `flowchart LR` syntax,
/// collecting an explicit list of every property lost or approximated.
pub fn export_to_mermaid(nodes: &[FlowNode], edges: &[FlowEdge]) -> MermaidExport {
    let mut out = String::from("flowchart LR\n");
    let mut losses = Vec::new();
    let mut id_map: HashMap<String, String> = HashMap::new();

    let mut dropped_text = Vec::new();
    let mut colored_nodes = 0usize;
    let mut resized_nodes = 0usize;

    for node in nodes {
        if node.hidden {
            losses.push(LossItem {
                category: "Visibility",
                message: format!("Hidden node \"{}\" omitted from Mermaid", node.label),
            });
            continue;
        }
        let shape = node.shape.unwrap_or(NodeShape::RoundedRect);
        if shape == NodeShape::Text {
            dropped_text.push(node.label.to_string());
            let _ = writeln!(out, "  %% dropped free-standing text: {}", node.label);
            continue;
        }

        let mid = sanitize_id(node.id.as_ref());
        id_map.insert(node.id.to_string(), mid.clone());
        let label = escape_label(node.label.as_ref());
        let decl = match shape {
            NodeShape::Rectangle => format!("{mid}[\"{label}\"]"),
            NodeShape::RoundedRect => format!("{mid}(\"{label}\")"),
            NodeShape::Ellipse => format!("{mid}((\"{label}\"))"),
            NodeShape::Diamond => format!("{mid}{{\"{label}\"}}"),
            NodeShape::Text => unreachable!(),
        };
        let _ = writeln!(out, "  {decl}");

        if node.stroke_color.is_some() || node.fill_color.is_some() {
            colored_nodes += 1;
        }
        if node.width.is_some() || node.height.is_some() {
            resized_nodes += 1;
        }
    }

    let mut animated_edges = 0usize;
    let mut styled_edges = 0usize;

    for edge in edges {
        if edge.hidden {
            continue;
        }
        let (Some(src), Some(dst)) = (
            id_map.get(edge.source.as_ref()),
            id_map.get(edge.target.as_ref()),
        ) else {
            losses.push(LossItem {
                category: "Edge",
                message: format!(
                    "Edge {} -> {} dropped (endpoint missing or text-only)",
                    edge.source, edge.target
                ),
            });
            continue;
        };

        let arrow = if edge.dashed { "-.->" } else { "-->" };
        if let Some(lbl) = edge.label.as_deref().filter(|l| !l.trim().is_empty()) {
            let safe_lbl = lbl.replace('|', "/");
            let _ = writeln!(out, "  {src} {arrow}|{safe_lbl}| {dst}");
        } else {
            let _ = writeln!(out, "  {src} {arrow} {dst}");
        }

        if edge.animated || edge.particle {
            animated_edges += 1;
        }
        if edge.color.is_some() || edge.floating {
            styled_edges += 1;
        }
    }

    if !dropped_text.is_empty() {
        losses.push(LossItem {
            category: "Text",
            message: format!(
                "{} free-standing text note(s) dropped (Mermaid has no free canvas text): {}",
                dropped_text.len(),
                dropped_text.join(", ")
            ),
        });
    }
    if !id_map.is_empty() {
        losses.push(LossItem {
            category: "Layout",
            message: format!(
                "Exact canvas (x, y) positions for {} shape(s) replaced by Mermaid auto-layout",
                id_map.len()
            ),
        });
    }
    if resized_nodes > 0 {
        losses.push(LossItem {
            category: "Size",
            message: format!(
                "Custom width/height on {resized_nodes} shape(s) reset to default dimensions"
            ),
        });
    }
    if colored_nodes > 0 {
        losses.push(LossItem {
            category: "Color",
            message: format!(
                "Custom fill/stroke colors on {colored_nodes} shape(s) dropped in plain Mermaid"
            ),
        });
    }
    if animated_edges > 0 {
        losses.push(LossItem {
            category: "Animation",
            message: format!(
                "Marching-ant / pulse animation on {animated_edges} edge(s) not representable in Mermaid"
            ),
        });
    }
    if styled_edges > 0 {
        losses.push(LossItem {
            category: "Edge Style",
            message: format!(
                "Custom edge colors / curve types on {styled_edges} edge(s) approximated to --> / -.->"
            ),
        });
    }

    MermaidExport {
        source: out,
        losses,
    }
}

#[derive(Clone)]
struct ParsedNode {
    id: String,
    label: String,
    shape: NodeShape,
}

#[derive(Clone)]
struct ParsedEdge {
    source: String,
    target: String,
    label: Option<String>,
    dashed: bool,
}

fn parse_node_token(raw: &str) -> Option<ParsedNode> {
    let token = raw.trim().trim_end_matches(';').trim();
    if token.is_empty() {
        return None;
    }

    let (id_part, rest) = match token.find(['[', '(', '{']) {
        Some(idx) => (&token[..idx], &token[idx..]),
        None => {
            let id = token.trim();
            if id.is_empty() {
                return None;
            }
            return Some(ParsedNode {
                id: id.to_string(),
                label: id.to_string(),
                shape: NodeShape::RoundedRect,
            });
        }
    };

    let id = id_part.trim();
    if id.is_empty() {
        return None;
    }

    let (shape, inner) = if let Some(s) = rest.strip_prefix("((").and_then(|r| r.strip_suffix("))"))
    {
        (NodeShape::Ellipse, s)
    } else if let Some(s) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        (NodeShape::Rectangle, s)
    } else if let Some(s) = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        (NodeShape::RoundedRect, s)
    } else if let Some(s) = rest.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
        (NodeShape::Diamond, s)
    } else {
        (NodeShape::RoundedRect, rest)
    };

    let label = inner.trim().trim_matches('"').trim().to_string();
    Some(ParsedNode {
        id: id.to_string(),
        label: if label.is_empty() {
            id.to_string()
        } else {
            label
        },
        shape,
    })
}

fn split_edge_line(line: &str) -> Option<(&str, &str, Option<String>, bool)> {
    for &(op, dashed) in &[("-.->", true), ("-->", false), ("==>", false), ("---", false)] {
        if let Some(pos) = line.find(op) {
            let left = line[..pos].trim();
            let mut right = line[pos + op.len()..].trim();
            let mut label = None;
            if let Some(after_bar) = right.strip_prefix('|')
                && let Some(end_bar) = after_bar.find('|')
            {
                let lbl = after_bar[..end_bar].trim();
                if !lbl.is_empty() {
                    label = Some(lbl.to_string());
                }
                right = after_bar[end_bar + 1..].trim();
            }
            if !left.is_empty() && !right.is_empty() {
                return Some((left, right, label, dashed));
            }
        }
    }
    None
}

fn shape_color(shape: NodeShape) -> u32 {
    match shape {
        NodeShape::Rectangle => ACCENT_EMERALD,
        NodeShape::RoundedRect => ACCENT_VIOLET,
        NodeShape::Ellipse => ACCENT_BLUE,
        NodeShape::Diamond => ACCENT_AMBER,
        NodeShape::Text => ACCENT_CYAN,
    }
}

fn shape_default_size(shape: NodeShape) -> (f32, f32) {
    match shape {
        NodeShape::Rectangle => (150.0, 62.0),
        NodeShape::RoundedRect => (156.0, 62.0),
        NodeShape::Ellipse => (148.0, 66.0),
        NodeShape::Diamond => (146.0, 88.0),
        NodeShape::Text => (200.0, 36.0),
    }
}

/// Import a Mermaid `flowchart` / `graph` string into Whiteboard `FlowNode`s
/// and `FlowEdge`s with topological auto-layout and an explicit loss report.
pub fn import_from_mermaid(source: &str) -> MermaidImport {
    let mut losses = Vec::new();
    let mut horizontal = true;
    let mut order: Vec<String> = Vec::new();
    let mut nodes_map: HashMap<String, ParsedNode> = HashMap::new();
    let mut parsed_edges: Vec<ParsedEdge> = Vec::new();

    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if line.starts_with("flowchart ") || line.starts_with("graph ") {
            let dir = line.split_whitespace().nth(1).unwrap_or("LR");
            horizontal = matches!(dir, "LR" | "RL");
            continue;
        }
        if line.starts_with("subgraph ")
            || line == "end"
            || line.starts_with("classDef ")
            || line.starts_with("class ")
            || line.starts_with("style ")
            || line.starts_with("click ")
        {
            losses.push(LossItem {
                category: "Directive",
                message: format!("Unsupported Mermaid directive skipped: {line}"),
            });
            continue;
        }

        if let Some((left, right, label, dashed)) = split_edge_line(line) {
            if let (Some(src), Some(dst)) = (parse_node_token(left), parse_node_token(right)) {
                let src_id = src.id.clone();
                let dst_id = dst.id.clone();
                for parsed in [src, dst] {
                    if !nodes_map.contains_key(&parsed.id) {
                        order.push(parsed.id.clone());
                        nodes_map.insert(parsed.id.clone(), parsed);
                    }
                }
                parsed_edges.push(ParsedEdge {
                    source: src_id,
                    target: dst_id,
                    label,
                    dashed,
                });
            }
        } else if let Some(parsed) = parse_node_token(line) {
            if !nodes_map.contains_key(&parsed.id) {
                order.push(parsed.id.clone());
            }
            nodes_map.insert(parsed.id.clone(), parsed);
        }
    }

    // Topological layer assignment for clean auto-layout
    let mut indegree: HashMap<String, usize> = order.iter().map(|id| (id.clone(), 0)).collect();
    let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();
    for edge in &parsed_edges {
        if indegree.contains_key(&edge.target) {
            *indegree.entry(edge.target.clone()).or_insert(0) += 1;
        }
        outgoing
            .entry(edge.source.clone())
            .or_default()
            .push(edge.target.clone());
    }

    let mut layer: HashMap<String, usize> = HashMap::new();
    let mut queue: VecDeque<String> = order
        .iter()
        .filter(|id| indegree.get(*id).copied().unwrap_or(0) == 0)
        .cloned()
        .collect();
    for id in &queue {
        layer.insert(id.clone(), 0);
    }

    let mut visited: HashSet<String> = HashSet::new();
    while let Some(curr) = queue.pop_front() {
        if !visited.insert(curr.clone()) {
            continue;
        }
        let curr_layer = layer.get(&curr).copied().unwrap_or(0);
        if let Some(nexts) = outgoing.get(&curr) {
            for next in nexts {
                let entry = layer.entry(next.clone()).or_insert(0);
                if curr_layer + 1 > *entry {
                    *entry = curr_layer + 1;
                }
                if let Some(deg) = indegree.get_mut(next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
    }

    let mut layers: HashMap<usize, Vec<String>> = HashMap::new();
    for id in &order {
        let l = layer.get(id).copied().unwrap_or(0);
        layers.entry(l).or_default().push(id.clone());
    }

    let mut flow_nodes = Vec::with_capacity(order.len());
    for (l_idx, ids) in &layers {
        for (row_idx, id) in ids.iter().enumerate() {
            let Some(parsed) = nodes_map.get(id) else {
                continue;
            };
            let (x, y) = if horizontal {
                (40.0 + (*l_idx as f32) * 310.0, 90.0 + (row_idx as f32) * 145.0)
            } else {
                (90.0 + (row_idx as f32) * 240.0, 70.0 + (*l_idx as f32) * 145.0)
            };
            let (w, h) = shape_default_size(parsed.shape);
            let color = shape_color(parsed.shape);
            let node = FlowNode::new(parsed.id.clone(), x, y)
                .label(parsed.label.clone())
                .node_type("shape")
                .shape(parsed.shape)
                .stroke_color(color)
                .fill_color(color)
                .size(w, h)
                .min_size(84.0, 36.0)
                .max_size(420.0, 260.0)
                .resizable(true)
                .handles(vec![
                    HandleDef::target(HandlePosition::Left).id("in-left"),
                    HandleDef::source(HandlePosition::Right).id("out-right"),
                    HandleDef::target(HandlePosition::Top).id("in-top"),
                    HandleDef::source(HandlePosition::Bottom).id("out-bottom"),
                ]);
            flow_nodes.push(node);
        }
    }

    let flow_edges = parsed_edges
        .into_iter()
        .enumerate()
        .map(|(idx, edge)| {
            let mut fe = FlowEdge::new(format!("mmd-e-{idx}"), edge.source, edge.target)
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 20.0,
                })
                .dashed(edge.dashed)
                .color(if edge.dashed {
                    ACCENT_AMBER
                } else {
                    ACCENT_BLUE
                })
                .stroke_width(2.2)
                .marker_end(MarkerType::ArrowClosed);
            if let Some(lbl) = edge.label {
                fe = fe.label(lbl);
            }
            fe
        })
        .collect();

    MermaidImport {
        nodes: flow_nodes,
        edges: flow_edges,
        losses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::whiteboard::WhiteboardSpace;

    #[test]
    fn exports_shapes_and_reports_losses() {
        let (nodes, edges) = WhiteboardSpace::initial_graph();
        let exported = export_to_mermaid(&nodes, &edges);

        assert!(exported.source.starts_with("flowchart LR\n"));
        assert!(exported.source.contains("wb_client((\"Client App\"))"));
        assert!(exported.source.contains("wb_gateway(\"API Gateway\")"));
        assert!(exported.source.contains("wb_auth{\"Valid JWT?\"}"));
        assert!(exported.source.contains("wb_service[\"Core Service\"]"));
        assert!(exported.source.contains("wb_auth -->|yes| wb_service"));
        assert!(exported.source.contains("wb_auth -.->|no| wb_reject"));

        let categories: HashSet<&str> = exported.losses.iter().map(|l| l.category).collect();
        assert!(categories.contains("Text"));
        assert!(categories.contains("Layout"));
        assert!(categories.contains("Color"));
        assert!(categories.contains("Animation"));
    }

    #[test]
    fn imports_mermaid_and_reports_skipped_directives() {
        let src = r#"
            flowchart TD
            subgraph Auth
            a(("Start")) -->|HTTPS| b{"Valid?"}
            b -.->|no| c["Reject"]
            end
            classDef red fill:#f00
        "#;
        let imported = import_from_mermaid(src);
        assert_eq!(imported.nodes.len(), 3);
        assert_eq!(imported.edges.len(), 2);
        assert!(imported.losses.iter().any(|l| l.category == "Directive"));
        assert!(
            imported
                .nodes
                .iter()
                .any(|n| n.id.as_ref() == "b" && n.shape == Some(NodeShape::Diamond))
        );
        assert!(
            imported
                .edges
                .iter()
                .any(|e| e.dashed && e.label.as_deref() == Some("no"))
        );
    }

    #[test]
    fn mermaid_round_trip_preserves_topology_and_shapes() {
        let (orig_nodes, orig_edges) = WhiteboardSpace::initial_graph();
        let exported = export_to_mermaid(&orig_nodes, &orig_edges);
        let imported = import_from_mermaid(&exported.source);

        // 8 original nodes minus 2 free-standing Text annotations = 6 shape nodes
        assert_eq!(imported.nodes.len(), 6);
        assert_eq!(imported.edges.len(), orig_edges.len());

        let by_label: HashMap<&str, NodeShape> = imported
            .nodes
            .iter()
            .filter_map(|n| n.shape.map(|s| (n.label.as_ref(), s)))
            .collect();
        assert_eq!(by_label.get("Client App"), Some(&NodeShape::Ellipse));
        assert_eq!(by_label.get("API Gateway"), Some(&NodeShape::RoundedRect));
        assert_eq!(by_label.get("Valid JWT?"), Some(&NodeShape::Diamond));
        assert_eq!(by_label.get("Core Service"), Some(&NodeShape::Rectangle));
    }
}
