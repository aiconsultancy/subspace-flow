use std::collections::HashSet;

use gpui_flow::{FlowEdge, FlowNode, FlowPoint, FlowState, HandleDef, HandlePosition, Viewport};

use crate::flow_space::{ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE};
use crate::sketch;

#[test]
fn draw_copy_can_disconnect_topics_without_deleting_them() {
    let (nodes, edges) = super::model::initial_graph();
    let map = gpui_flow::FlowState::new(nodes, edges);
    let json = super::files::freeform(&map).encode().unwrap();
    let (doc, _) = crate::spaces::architecture::formats::Drawing::decode(json.as_bytes()).unwrap();
    let mut draw = gpui_flow::FlowState::new(doc.nodes, doc.edges);
    draw.edges[0].selected = true;
    assert!(draw.delete_selected());
    assert_eq!(draw.nodes.len(), map.nodes.len());
    assert_eq!(draw.edges.len() + 1, map.edges.len());
    assert!(draw.undo());
    assert_eq!(draw.edges.len(), map.edges.len());
}
use crate::spaces::builder::document::Document;

use super::model::{
    Side, add_child_branch, add_sibling_branch, apply_opened_document, blank_document, branch_side,
    children_of, delete_branch, flip_branch_side, initial_graph, parent_id, recolor_branch,
    rename_topic, root_id, subtree_ids, tidy_layout, topic_accent,
};
use super::render::export_svg;

fn sample_state() -> FlowState {
    let (nodes, edges) = initial_graph();
    FlowState::new(nodes, edges)
}

#[test]
fn invalid_imports_leave_the_map_and_history_intact() {
    let mut state = sample_state();
    let original = state.nodes.len();
    let (mut nodes, edges) = blank_document();
    nodes[0].node_type = None;
    let unrelated = Document::new(nodes, edges, Viewport::default());
    assert!(!apply_opened_document(&mut state, unrelated));

    let (nodes, mut edges) = initial_graph();
    edges[0] = FlowEdge::new("cycle", "r1-a", "r1");
    let cycle = Document::new(nodes, edges, Viewport::default());
    assert!(!apply_opened_document(&mut state, cycle));
    assert_eq!(state.nodes.len(), original);
    assert!(!state.can_undo());
}

#[test]
fn tidy_handles_a_deep_chain_without_recursion_or_extra_undo() {
    let (mut nodes, mut edges) = blank_document();
    for i in 0..10_000 {
        let id = format!("topic-{i}");
        let edge = FlowEdge::new(format!("edge-{i}"), nodes[i].id.clone(), id.clone());
        edges.push(if i == 0 {
            edge.source_handle("left")
        } else {
            edge
        });
        nodes.push(FlowNode::new(id, 0.0, 0.0).node_type("branch_blue"));
    }
    let mut state = FlowState::new(nodes, edges);
    assert!(tidy_layout(&mut state));
    assert!(
        state
            .nodes
            .windows(2)
            .all(|pair| pair[1].position.x < pair[0].position.x)
    );
    assert!(!tidy_layout(&mut state));
    assert!(state.undo());
    assert!(!state.can_undo());
}

#[test]
fn document_json_round_trip_preserves_mindmap_and_sketch() {
    let mut state = sample_state();
    sketch::toggle(&mut state);
    assert!(sketch::active(&state));

    let added = add_child_branch(&mut state, Some(Side::Left)).expect("child added");
    assert!(rename_topic(&mut state, &added, "Quarterly Roadmap", true));

    let viewport = Viewport {
        x: -120.0,
        y: 45.0,
        zoom: 1.25,
    };
    state.set_viewport(viewport);

    let encoded = Document::new(state.nodes.clone(), state.edges.clone(), state.viewport)
        .encode()
        .expect("document encodes cleanly");
    let decoded = Document::decode(&encoded).expect("document decodes cleanly");

    let (blank_nodes, blank_edges) = blank_document();
    let mut restored = FlowState::new(blank_nodes, blank_edges);
    assert!(apply_opened_document(&mut restored, decoded));

    assert_eq!(restored.nodes.len(), state.nodes.len());
    assert_eq!(restored.edges.len(), state.edges.len());
    assert_eq!(restored.viewport.zoom, 1.25);
    assert!(sketch::active(&restored));
    assert!(restored.nodes.iter().all(|node| node.sketch));
    assert!(restored.edges.iter().all(|edge| edge.sketch));
    assert_eq!(
        restored.get_node(&added).map(|node| node.label.as_ref()),
        Some("Quarterly Roadmap")
    );

    assert!(restored.undo());
    assert_eq!(restored.nodes.len(), 1);
}

#[test]
fn unique_ids_never_collide_after_opening_document() {
    let mut root = FlowNode::new("topic-1", 400.0, 200.0)
        .label("Opened Root")
        .node_type("root")
        .size(180.0, 56.0)
        .handles(vec![
            HandleDef::source(HandlePosition::Right).id("right"),
            HandleDef::source(HandlePosition::Left).id("left"),
        ]);
    root.selected = true;
    let existing = FlowNode::new("topic-2", 660.0, 200.0)
        .label("Existing Branch")
        .node_type("branch_blue")
        .size(150.0, 44.0)
        .handles(vec![
            HandleDef::target(HandlePosition::Left),
            HandleDef::source(HandlePosition::Right),
        ]);
    let edge = FlowEdge::new("edge-1", "topic-1", "topic-2")
        .source_handle("right")
        .color(ACCENT_BLUE);

    let doc = Document::new(vec![root, existing], vec![edge], Viewport::default());
    let bytes = doc.encode().expect("valid opened document");
    let opened = Document::decode(&bytes).expect("decoded");

    let mut state = sample_state();
    assert!(apply_opened_document(&mut state, opened));

    let first = add_child_branch(&mut state, Some(Side::Right)).expect("first child");
    let second = add_sibling_branch(&mut state).expect("sibling");
    assert_ne!(first, second);
    assert_ne!(first.as_ref(), "topic-1");
    assert_ne!(first.as_ref(), "topic-2");
    assert_ne!(second.as_ref(), "topic-1");
    assert_ne!(second.as_ref(), "topic-2");

    assert!(delete_branch(&mut state, &first, true));
    assert!(state.undo());
    let third = add_child_branch(&mut state, None).expect("third child after undo");
    assert_ne!(third, first);
    assert_ne!(third, second);

    let node_ids: HashSet<_> = state.nodes.iter().map(|node| node.id.clone()).collect();
    let edge_ids: HashSet<_> = state.edges.iter().map(|edge| edge.id.clone()).collect();
    assert_eq!(node_ids.len(), state.nodes.len());
    assert_eq!(edge_ids.len(), state.edges.len());

    Document::new(state.nodes.clone(), state.edges.clone(), state.viewport)
        .encode()
        .expect("resulting document remains valid after additions");
}

#[test]
fn add_child_and_sibling_inherit_sketch_and_color_and_undo() {
    let mut state = sample_state();
    sketch::toggle(&mut state);
    assert!(sketch::active(&state));

    for node in &mut state.nodes {
        node.selected = node.id.as_ref() == "r1-a";
    }
    let child_id = add_child_branch(&mut state, None).expect("child of leaf");
    let child = state.get_node(&child_id).expect("child exists");
    assert!(child.sketch);
    assert_eq!(topic_accent(child), ACCENT_BLUE);
    assert_eq!(branch_side(&state, &child_id), Side::Right);
    assert_eq!(parent_id(&state, &child_id).as_deref(), Some("r1-a"));

    let child_edge = state
        .edges
        .iter()
        .find(|edge| edge.target == child_id)
        .expect("edge to child");
    assert!(child_edge.sketch);

    let sibling_id = add_sibling_branch(&mut state).expect("sibling of child");
    let sibling = state.get_node(&sibling_id).expect("sibling exists");
    assert!(sibling.sketch);
    assert_eq!(parent_id(&state, &sibling_id).as_deref(), Some("r1-a"));
    assert_eq!(branch_side(&state, &sibling_id), Side::Right);

    let count_with_both = state.nodes.len();
    assert!(state.undo());
    assert_eq!(state.nodes.len(), count_with_both - 1);
    assert!(state.get_node(&sibling_id).is_none());

    assert!(state.undo());
    assert_eq!(state.nodes.len(), count_with_both - 2);
    assert!(state.get_node(&child_id).is_none());
}

#[test]
fn recolor_flip_side_delete_subtree_and_tidy_layout() {
    let mut state = sample_state();
    let r1 = "r1".into();
    let r1_a = "r1-a".into();

    assert!(recolor_branch(&mut state, &r1, "branch_rose", true));
    assert_eq!(topic_accent(state.get_node(&r1).expect("r1")), ACCENT_ROSE);
    assert_eq!(
        topic_accent(state.get_node(&r1_a).expect("r1-a")),
        ACCENT_ROSE
    );
    assert!(state.undo());
    assert_eq!(
        topic_accent(state.get_node(&r1_a).expect("r1-a")),
        ACCENT_BLUE
    );

    assert_eq!(branch_side(&state, &r1), Side::Right);
    assert!(flip_branch_side(&mut state, &r1));
    assert_eq!(branch_side(&state, &r1), Side::Left);
    assert_eq!(branch_side(&state, &r1_a), Side::Left);
    assert!(state.undo());
    assert_eq!(branch_side(&state, &r1), Side::Right);

    let root = root_id(&state).expect("root");
    assert!(!delete_branch(&mut state, &root, true));

    let subtree_len = subtree_ids(&state, &r1).len();
    assert_eq!(subtree_len, 3);
    let total_before = state.nodes.len();
    assert!(delete_branch(&mut state, &r1, true));
    assert_eq!(state.nodes.len(), total_before - subtree_len);
    assert!(state.undo());
    assert_eq!(state.nodes.len(), total_before);

    for node in &mut state.nodes {
        if node.id != root {
            node.position = FlowPoint::new(420.0, 230.0);
        }
    }
    assert!(tidy_layout(&mut state));
    for (i, a) in state.nodes.iter().enumerate() {
        let (aw, ah) = a.dimensions();
        for b in &state.nodes[i + 1..] {
            let (bw, bh) = b.dimensions();
            let overlaps = a.position.x < b.position.x + bw
                && a.position.x + aw > b.position.x
                && a.position.y < b.position.y + bh
                && a.position.y + ah > b.position.y;
            assert!(
                !overlaps,
                "nodes {} and {} overlap after tidy_layout",
                a.id, b.id
            );
        }
    }
    assert!(children_of(&state, &root).len() >= 5);
}

#[test]
fn svg_export_renders_clean_and_sketch_panels_and_escapes_labels() {
    let mut state = sample_state();
    let r2 = "r2".into();
    assert!(rename_topic(&mut state, &r2, "R&D <Alpha> \"v1\"", true));
    assert_eq!(
        topic_accent(state.get_node(&r2).expect("r2")),
        ACCENT_EMERALD
    );

    let clean_svg = export_svg(&state, true);
    assert!(clean_svg.contains("<svg "));
    assert!(clean_svg.contains("R&amp;D &lt;Alpha&gt; &quot;v1&quot;"));
    assert!(!clean_svg.contains("R&D <Alpha>"));
    assert!(clean_svg.contains("<rect "));

    sketch::toggle(&mut state);
    let sketch_svg = export_svg(&state, false);
    assert!(sketch_svg.contains("<svg "));
    assert!(sketch_svg.contains(r#"stroke-linejoin="round""#));
    assert!(sketch_svg.contains("R&amp;D &lt;Alpha&gt; &quot;v1&quot;"));
}
