use std::collections::{HashMap, VecDeque};

use gpui_flow::{FlowEdge, FlowNode, FlowState, HandleDef};

use super::model::{self, BRANCH_THEMES, ROOT_KIND, Side};
use crate::mcp::{Edge, Node, color};

pub(crate) fn build(nodes: Vec<Node>, edges: Vec<Edge>) -> Result<FlowState, String> {
    if !edges.is_empty() {
        return Err("Mind maps derive edges from parent; omit explicit edges".into());
    }
    let mut children = HashMap::<String, Vec<Node>>::new();
    let mut root = None;
    for mut node in nodes {
        match node.parent.take() {
            Some(parent) => children.entry(parent).or_default().push(node),
            None => {
                if root.replace(node).is_some() {
                    return Err("Mind maps require exactly one root".into());
                }
            }
        }
    }
    let Some(root) = root else {
        return Err("Mind maps require exactly one root".into());
    };
    if root.kind.as_deref().is_some_and(|kind| kind != ROOT_KIND) {
        return Err("The central topic must have kind root".into());
    }
    let (mut topics, mut edges) = model::blank_document();
    let central = &mut topics[0];
    central.position.x = root.x.unwrap_or(central.position.x);
    central.position.y = root.y.unwrap_or(central.position.y);
    style(central, &root)?;
    let mut queue = VecDeque::from([(root.id, None)]);
    while let Some((parent, inherited)) = queue.pop_front() {
        let Some(branches) = children.remove(&parent) else {
            continue;
        };
        for (index, child) in branches.into_iter().enumerate() {
            let (side, theme) = inherited.unwrap_or_else(|| {
                let side = if index % 2 == 0 {
                    Side::Right
                } else {
                    Side::Left
                };
                (side, &BRANCH_THEMES[index % BRANCH_THEMES.len()])
            });
            let kind = child.kind.as_deref().unwrap_or(theme.kind);
            let Some(theme) = model::theme_by_kind(kind) else {
                return Err(format!("Unknown mind map branch kind: {kind}"));
            };
            let (input, output) = side.handles();
            let mut topic = FlowNode::new(child.id.clone(), 0.0, 0.0)
                .node_type(theme.kind)
                .handles(vec![HandleDef::target(input), HandleDef::source(output)]);
            style(&mut topic, &child)?;
            let mut edge =
                FlowEdge::new(format!("e-{}", child.id), parent.clone(), child.id.clone())
                    .color(model::topic_accent(&topic))
                    .stroke_width(if inherited.is_none() { 2.5 } else { 2.0 });
            if inherited.is_none() {
                edge = edge.source_handle(side.root_handle_id());
            }
            edge.sketch = child.sketch;
            topics.push(topic);
            edges.push(edge);
            queue.push_back((child.id, Some((side, theme))));
        }
    }
    if !children.is_empty() {
        return Err("Mind map contains a missing parent or cycle".into());
    }
    let mut state = FlowState::new(topics, edges);
    model::tidy_layout(&mut state);
    Ok(state)
}

fn style(topic: &mut FlowNode, node: &Node) -> Result<(), String> {
    let root = model::is_root_node(topic);
    topic.id = node.id.clone().into();
    topic.label = node.label.clone().into();
    topic.width = Some(
        node.width
            .unwrap_or_else(|| model::recommended_width(&node.label, root)),
    );
    topic.height = Some(node.height.unwrap_or(if root { 56.0 } else { 44.0 }));
    topic.fill_color = node.fill.as_deref().map(color).transpose()?;
    topic.stroke_color = node.stroke.as_deref().map(color).transpose()?;
    topic.sketch = node.sketch;
    Ok(())
}

pub(crate) fn svg(state: &FlowState) -> String {
    super::render::export_svg(state, true)
}
