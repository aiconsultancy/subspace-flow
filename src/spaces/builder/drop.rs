use super::{ACCENT_EMERALD, PaletteTemplate};
use gpui_flow::{ConnectionDrop, FlowEdge, FlowNode, FlowState, HandleType};

pub(super) fn spawn(drop: &ConnectionDrop, state: &mut FlowState) {
    if state.get_node(&drop.from_node).is_none() {
        return;
    }
    state.push_undo();
    let id = state.unique_id("drop");
    for node in &mut state.nodes {
        node.selected = false;
    }
    let mut node = FlowNode::new(
        id.clone(),
        drop.flow_position.x - 82.0,
        drop.flow_position.y - 29.0,
    )
    .label(format!("Drop Node {id}"))
    .node_type("transform")
    .size(165.0, 58.0)
    .handles(PaletteTemplate::Transform.handles());
    node.selected = true;
    state.nodes.push(node);
    state.rebuild_lookup();
    let (source, target) = match drop.from_type {
        HandleType::Source => (drop.from_node.clone(), id.clone()),
        HandleType::Target => (id, drop.from_node.clone()),
    };
    let edge_id = state.unique_id("e-drop");
    let mut edge = FlowEdge::new(edge_id, source, target)
        .color(ACCENT_EMERALD)
        .stroke_width(2.2)
        .animated(true)
        .label("dropped");
    match drop.from_type {
        HandleType::Source => edge.source_handle = drop.from_handle.clone(),
        HandleType::Target => edge.target_handle = drop.from_handle.clone(),
    }
    state.edges.push(edge);
}

#[cfg(test)]
mod tests {
    use gpui_flow::{ConnectionDrop, FlowNode, FlowPoint, FlowState, HandleType};

    #[test]
    fn spawn_preserves_named_handle_in_both_directions_and_avoids_collisions() {
        for direction in [HandleType::Source, HandleType::Target] {
            let mut state = FlowState::new(
                vec![
                    FlowNode::new("original", 0.0, 0.0),
                    FlowNode::new("drop-1", 100.0, 0.0),
                    FlowNode::new("drop-3", 200.0, 0.0),
                ],
                vec![],
            );
            let drop = ConnectionDrop {
                from_node: "original".into(),
                from_handle: Some("branch".into()),
                from_type: direction,
                flow_position: FlowPoint::new(300.0, 400.0),
            };
            super::spawn(&drop, &mut state);
            assert_eq!(state.nodes.len(), 4);
            let added = state.nodes.last().unwrap();
            assert!(added.id.starts_with("drop-"));
            assert!(state.nodes[..3].iter().all(|node| node.id != added.id));
            let edge = &state.edges[0];
            match direction {
                HandleType::Source => {
                    assert_eq!(edge.source.as_ref(), "original");
                    assert_eq!(edge.source_handle.as_deref(), Some("branch"));
                }
                HandleType::Target => {
                    assert_eq!(edge.target.as_ref(), "original");
                    assert_eq!(edge.target_handle.as_deref(), Some("branch"));
                }
            }
            assert_eq!(state.undo_depth(), 1);
            state.undo();
            assert_eq!(state.nodes.len(), 3);
            assert!(state.edges.is_empty());
        }
    }
}
