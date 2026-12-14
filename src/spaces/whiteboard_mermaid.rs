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

pub(super) fn sanitize_id(raw: &str) -> String {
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
            let _ = writeln!(
                out,
                "  %% dropped free-standing text: {}",
                escape_label(&node.label)
            );
            continue;
        }

        let base = sanitize_id(node.id.as_ref());
        let mut mid = base.clone();
        let mut suffix = 2;
        while id_map.values().any(|id| id == &mid) {
            mid = format!("{base}_{suffix}");
            suffix += 1;
        }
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
            losses.push(LossItem {
                category: "Visibility",
                message: format!("Hidden edge {} omitted from Mermaid", edge.id),
            });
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
            let safe_lbl = escape_label(lbl).replace('|', "/");
            let _ = writeln!(out, "  {src} {arrow}|{safe_lbl}| {dst}");
        } else {
            let _ = writeln!(out, "  {src} {arrow} {dst}");
        }

        if edge.animated || edge.particle {
            animated_edges += 1;
        }
        if edge.color.is_some() || edge.floating || edge.edge_type != EdgeType::Straight {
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
    if !id_map.is_empty() {
        losses.push(LossItem {
            category: "Appearance",
            message: "Ellipse becomes a circle. Font, fill opacity, resize/aspect constraints, ports, arrowheads and stroke widths are not stored; node IDs are sanitised. Quotes/newlines in labels are flattened and edge-label pipes become slashes.".to_string(),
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
    declared: bool,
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
            if !valid_id(id) {
                return None;
            }
            return Some(ParsedNode {
                id: id.to_string(),
                label: id.to_string(),
                shape: NodeShape::RoundedRect,
                declared: false,
            });
        }
    };

    let id = id_part.trim();
    if !valid_id(id) {
        return None;
    }
    if top_level_positions(rest)?.len() != 1 {
        return None;
    }

    let (shape, inner) = if let Some(s) = rest.strip_prefix("((").and_then(|r| r.strip_suffix("))"))
    {
        (NodeShape::Ellipse, s)
    } else if let Some(s) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        (NodeShape::Rectangle, s)
    } else if let Some(s) = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        (NodeShape::RoundedRect, s)
    } else {
        let s = rest.strip_prefix('{').and_then(|r| r.strip_suffix('}'))?;
        (NodeShape::Diamond, s)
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
        declared: true,
    })
}

fn record_node(nodes: &mut HashMap<String, ParsedNode>, order: &mut Vec<String>, node: ParsedNode) {
    use std::collections::hash_map::Entry;

    match nodes.entry(node.id.clone()) {
        Entry::Vacant(slot) => {
            order.push(node.id.clone());
            slot.insert(node);
        }
        Entry::Occupied(mut slot) if node.declared => {
            slot.insert(node);
        }
        Entry::Occupied(_) => {}
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Byte offsets outside quoted labels and balanced shape delimiters.
fn top_level_positions(source: &str) -> Option<Vec<usize>> {
    let mut positions = Vec::new();
    let mut delimiters = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in source.char_indices() {
        if quoted {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
            continue;
        }
        if delimiters.is_empty() {
            positions.push(index);
        }
        match ch {
            '"' => quoted = true,
            '[' | '(' | '{' => delimiters.push(ch),
            ']' | ')' | '}' => {
                let expected = match ch {
                    ']' => '[',
                    ')' => '(',
                    '}' => '{',
                    _ => unreachable!(),
                };
                if delimiters.pop() != Some(expected) {
                    return None;
                }
            }
            _ => {}
        }
    }
    if quoted || !delimiters.is_empty() {
        return None;
    }
    Some(positions)
}

fn split_edge_line(line: &str) -> Option<(&str, &str, Option<String>, bool)> {
    let positions = top_level_positions(line)?;
    for pos in positions {
        for &(op, dashed) in &[
            ("-.->", true),
            ("-->", false),
            ("==>", false),
            ("---", false),
        ] {
            if line[pos..].starts_with(op) {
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
    let header = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"));
    let valid_header = header.is_some_and(|header| {
        let words: Vec<_> = header.split_whitespace().collect();
        words.len() == 2
            && (words[0] == "flowchart" || words[0] == "graph")
            && ["LR", "RL", "TD", "TB", "BT"].contains(&words[1])
    });
    if !valid_header {
        return MermaidImport {
            nodes: Vec::new(),
            edges: Vec::new(),
            losses: vec![LossItem {
                category: "Parse",
                message:
                    "Expected flowchart/graph followed by LR, RL, TD, TB or BT on its own line"
                        .to_string(),
            }],
        };
    }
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
        let Some(positions) = top_level_positions(line) else {
            losses.push(LossItem {
                category: "Parse",
                message: format!("Unbalanced Mermaid statement: {line}"),
            });
            continue;
        };
        if positions
            .iter()
            .any(|&index| line[index..].starts_with(';') && index + 1 < line.len())
        {
            losses.push(LossItem {
                category: "Parse",
                message: format!("Multiple Mermaid statements on one line are unsupported; use separate lines: {line}"),
            });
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
                record_node(&mut nodes_map, &mut order, src);
                record_node(&mut nodes_map, &mut order, dst);
                parsed_edges.push(ParsedEdge {
                    source: src_id,
                    target: dst_id,
                    label,
                    dashed,
                });
            } else {
                losses.push(LossItem {
                    category: "Parse",
                    message: format!("Invalid or unsupported Mermaid statement: {line}"),
                });
            }
        } else if let Some(parsed) = parse_node_token(line) {
            record_node(&mut nodes_map, &mut order, parsed);
        } else {
            losses.push(LossItem {
                category: "Parse",
                message: format!("Invalid or unsupported Mermaid statement: {line}"),
            });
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
                (
                    40.0 + (*l_idx as f32) * 310.0,
                    90.0 + (row_idx as f32) * 145.0,
                )
            } else {
                (
                    90.0 + (row_idx as f32) * 240.0,
                    70.0 + (*l_idx as f32) * 145.0,
                )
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

    losses.push(LossItem {
        category: "Rendering",
        message: "Native preview uses default shape sizes, theme colours, fonts and step arrows, not Mermaid.js rendering. RL/BT direction, circle aspect ratio and custom styling are approximated.".to_string(),
    });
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
    fn arrow_operators_inside_shape_labels_are_not_edges() {
        let nodes = vec![
            FlowNode::new("a", 0.0, 0.0).label("A --> B; [nested]"),
            FlowNode::new("b", 100.0, 0.0).label("B -.-> C"),
        ];
        let exported = export_to_mermaid(&nodes, &[FlowEdge::new("e", "a", "b")]);
        let imported = import_from_mermaid(&exported.source);
        assert!(!imported.losses.iter().any(|loss| loss.category == "Parse"));
        assert_eq!(imported.nodes.len(), 2);
        assert_eq!(imported.edges.len(), 1);
        assert!(
            imported
                .nodes
                .iter()
                .any(|node| node.label.as_ref() == "A --> B; [nested]")
        );
        let imported = import_from_mermaid("flowchart LR\nA[One --> Two] --> B[Three]");
        assert_eq!(imported.nodes.len(), 2);
        assert_eq!(imported.edges.len(), 1);
    }

    #[test]
    fn multiple_top_level_statements_are_rejected_not_merged() {
        let imported = import_from_mermaid("flowchart LR\nA[One]; B[Two]");
        assert!(imported.nodes.is_empty());
        assert!(
            imported
                .losses
                .iter()
                .any(|loss| loss.category == "Parse" && loss.message.contains("separate lines"))
        );
        let imported = import_from_mermaid("flowchart LR\nA[\"One; Two\"];");
        assert_eq!(imported.nodes.len(), 1);
        assert!(!imported.losses.iter().any(|loss| loss.category == "Parse"));
    }

    #[test]
    fn rejects_non_mermaid_and_broken_shapes() {
        for source in [
            "hello world",
            "flowchart LR\nx[broken",
            "flowchart LR\nx -->",
        ] {
            let imported = import_from_mermaid(source);
            assert!(
                imported.losses.iter().any(|loss| loss.category == "Parse"),
                "{source}"
            );
        }
    }

    #[test]
    fn sanitised_ids_do_not_merge_distinct_nodes() {
        let nodes = vec![
            FlowNode::new("a-b", 0.0, 0.0).label("First"),
            FlowNode::new("a_b", 100.0, 0.0).label("Second"),
        ];
        let edges = vec![FlowEdge::new("e", "a-b", "a_b")];
        let exported = export_to_mermaid(&nodes, &edges);
        let imported = import_from_mermaid(&exported.source);
        assert_eq!(imported.nodes.len(), 2);
        assert_ne!(imported.edges[0].source, imported.edges[0].target);
    }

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
#[test]
fn explicit_node_declarations_override_bare_references() {
    let imported = import_from_mermaid("flowchart LR\nA --> B\nB --> C{Decision}\nB[Build]\nB\n");
    let find = |id: &str| {
        imported
            .nodes
            .iter()
            .find(|node| node.id.as_ref() == id)
            .unwrap()
    };
    assert_eq!(find("B").label.as_ref(), "Build");
    assert_eq!(find("B").shape, Some(NodeShape::Rectangle));
    assert_eq!(find("C").label.as_ref(), "Decision");
    assert_eq!(find("C").shape, Some(NodeShape::Diamond));
    assert_eq!(imported.edges.len(), 2);
}
