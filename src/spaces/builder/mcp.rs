use std::collections::HashMap;

use gpui_flow::{FlowEdge, FlowNode, FlowState};

use super::{PALETTE_NODE_SIZE, PaletteTemplate};
use crate::mcp::{Edge, Node, color};

pub(crate) fn build(nodes: Vec<Node>, edges: Vec<Edge>) -> Result<FlowState, String> {
    let mut templates = HashMap::new();
    let mut shapes = Vec::with_capacity(nodes.len());
    let mut next_x = 60.0;
    for Node {
        id,
        label,
        kind,
        parent,
        x,
        y,
        width,
        height,
        fill,
        stroke,
        sketch,
    } in nodes
    {
        if parent.is_some() {
            return Err("Builder nodes use edges, not parent".into());
        }
        let kind = kind.as_deref().unwrap_or("transform");
        let Some(&template) = PaletteTemplate::ALL.iter().find(|t| t.id_prefix() == kind) else {
            return Err(format!("Unknown builder kind: {kind}"));
        };
        let x = x.unwrap_or(next_x);
        let width = width.unwrap_or(PALETTE_NODE_SIZE.0);
        next_x = x + width + 85.0;
        let mut node = FlowNode::new(id.clone(), x, y.unwrap_or(140.0))
            .label(label)
            .node_type(template.id_prefix())
            .size(width, height.unwrap_or(PALETTE_NODE_SIZE.1))
            .handles(template.handles());
        node.fill_color = fill.as_deref().map(color).transpose()?;
        node.stroke_color = stroke.as_deref().map(color).transpose()?;
        node.sketch = sketch;
        templates.insert(id, template);
        shapes.push(node);
    }
    let mut wires = Vec::with_capacity(edges.len());
    for Edge {
        from,
        to,
        label,
        color: tint,
        sketch,
    } in edges
    {
        let Some(&source) = templates.get(&from) else {
            return Err(format!("Unknown builder source: {from}"));
        };
        if source == PaletteTemplate::Output
            || templates.get(&to) == Some(&PaletteTemplate::Trigger)
        {
            return Err(format!("Invalid builder connection: {from} → {to}"));
        }
        let mut edge = FlowEdge::new(format!("wire-{}", wires.len() + 1), from, to)
            .color(
                tint.as_deref()
                    .map(color)
                    .transpose()?
                    .unwrap_or(source.accent()),
            )
            .stroke_width(2.0);
        if source == PaletteTemplate::Condition {
            let negative = label
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case("false"));
            edge = edge.source_handle(if negative { "false" } else { "true" });
        }
        if let Some(label) = label {
            edge = edge.label(label);
        }
        edge.sketch = sketch;
        wires.push(edge);
    }
    Ok(FlowState::new(shapes, wires))
}

pub(crate) fn svg(state: &FlowState) -> String {
    state.export_svg(true)
}
