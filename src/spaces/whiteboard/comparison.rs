use std::collections::HashSet;

use gpui_flow::{EdgeType, FlowEdge, FlowNode, FlowState, NodeShape};
use gpui_kit::SharedString;

use super::{ExportFormat, LossItem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Object {
    Node(SharedString),
    Edge(SharedString),
}

#[derive(Clone)]
pub(super) struct Comparison {
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    counterparts: Vec<(Object, Object)>,
}

impl Comparison {
    pub fn show(
        &self,
        state: &mut FlowState,
        converted_nodes: &[FlowNode],
        converted_edges: &[FlowEdge],
        objects: &[Object],
        original: bool,
    ) {
        let (mut nodes, mut edges) = if original {
            (self.nodes.clone(), self.edges.clone())
        } else {
            (converted_nodes.to_vec(), converted_edges.to_vec())
        };
        let objects = if original {
            objects.to_vec()
        } else {
            objects
                .iter()
                .filter_map(|object| self.counterpart(object).cloned())
                .collect()
        };
        highlight(&mut nodes, &mut edges, &objects);
        state.viewport_transition = None;
        state.set_nodes(nodes);
        state.set_edges(edges);
    }

    pub fn new(format: ExportFormat, nodes: &[FlowNode], edges: &[FlowEdge]) -> Self {
        let mut counterparts = Vec::new();
        let mut ids = HashSet::new();
        for node in nodes.iter().filter(|node| !node.hidden) {
            let id = match format {
                ExportFormat::Excalidraw => node.id.clone(),
                ExportFormat::Mermaid => {
                    if node.shape == Some(NodeShape::Text) {
                        continue;
                    }
                    let base = super::super::whiteboard_mermaid::sanitize_id(&node.id);
                    let mut id = base.clone();
                    let mut suffix = 2;
                    while ids.contains(&id) {
                        id = format!("{base}_{suffix}");
                        suffix += 1;
                    }
                    ids.insert(id.clone());
                    id.into()
                }
            };
            counterparts.push((Object::Node(node.id.clone()), Object::Node(id)));
        }
        let mut index = 0;
        for edge in edges.iter().filter(|edge| !edge.hidden) {
            let source = Object::Node(edge.source.clone());
            let target = Object::Node(edge.target.clone());
            if !counterparts.iter().any(|(original, _)| original == &source)
                || !counterparts.iter().any(|(original, _)| original == &target)
            {
                continue;
            }
            let id = match format {
                ExportFormat::Excalidraw => edge.id.clone(),
                ExportFormat::Mermaid => format!("mmd-e-{index}").into(),
            };
            index += 1;
            counterparts.push((Object::Edge(edge.id.clone()), Object::Edge(id)));
        }
        Self {
            nodes: nodes.to_vec(),
            edges: edges.to_vec(),
            counterparts,
        }
    }

    pub fn counterpart(&self, object: &Object) -> Option<&Object> {
        self.counterparts
            .iter()
            .find(|(original, _)| original == object)
            .map(|(_, converted)| converted)
    }

    pub fn affected(&self, loss: &LossItem) -> Vec<Object> {
        let mut objects = Vec::new();
        for node in &self.nodes {
            let affected = match loss.category {
                "Text" => node.shape == Some(NodeShape::Text),
                "Visibility" => {
                    node.hidden
                        && loss
                            .message
                            .starts_with(&format!("Hidden node \"{}\" omitted", node.label))
                }
                "Size" => node.width.is_some() || node.height.is_some(),
                "Color" => node.fill_color.is_some() || node.stroke_color.is_some(),
                "Constraints" => node.keep_aspect_ratio,
                "Layout" | "Appearance" => !node.hidden,
                // Import-only categories cannot be traced to a native source object.
                _ => false,
            };
            if affected {
                objects.push(Object::Node(node.id.clone()));
            }
        }
        for edge in &self.edges {
            let affected = match loss.category {
                "Animation" => edge.animated || edge.particle,
                "Handles" => !edge.hidden,
                "Routing" => edge.edge_type != EdgeType::Straight,
                "Visibility" => {
                    edge.hidden
                        && loss
                            .message
                            .starts_with(&format!("Hidden edge {} omitted", edge.id))
                }
                "Edge" => {
                    loss.message
                        .starts_with(&format!("Edge {} omitted:", edge.id))
                        || loss.message.starts_with(&format!(
                            "Edge {} -> {} dropped",
                            edge.source, edge.target
                        ))
                }
                "Edge Style" | "Appearance" => !edge.hidden,
                _ => false,
            };
            if affected {
                objects.push(Object::Edge(edge.id.clone()));
            }
        }
        objects
    }

    pub fn label(&self, object: &Object) -> SharedString {
        match object {
            Object::Node(id) => self
                .nodes
                .iter()
                .find(|node| &node.id == id)
                .map(|node| {
                    if node.label.is_empty() {
                        id.clone()
                    } else {
                        node.label.clone()
                    }
                })
                .unwrap_or_else(|| id.clone()),
            Object::Edge(id) => self
                .edges
                .iter()
                .find(|edge| &edge.id == id)
                .map(|edge| format!("{} → {}", edge.source, edge.target).into())
                .unwrap_or_else(|| id.clone()),
        }
    }
}

pub(super) fn highlight(nodes: &mut [FlowNode], edges: &mut [FlowEdge], objects: &[Object]) {
    for node in nodes {
        node.selected = objects.contains(&Object::Node(node.id.clone()));
        node.resizable = false;
    }
    for edge in edges {
        edge.selected = objects.contains(&Object::Edge(edge.id.clone()));
    }
}
