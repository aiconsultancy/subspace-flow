use gpui_flow::{FlowEdge, FlowNode, FlowState};

use super::super::whiteboard_mermaid::LossItem;
use super::comparison::{Comparison, Object, highlight};
use super::{Conversion, ExportFormat, SourceRequest, WhiteboardSpace, palette_position};

#[test]
fn loss_comparison_identifies_dropped_text_and_the_animated_edge_only() {
    let (nodes, edges) = WhiteboardSpace::initial_graph();
    let state = FlowState::new(nodes, edges);
    let conversion = Conversion::export(ExportFormat::Mermaid, &state);
    let comparison = conversion.comparison.as_ref().unwrap();
    let text = comparison.affected(
        conversion
            .losses
            .iter()
            .find(|loss| loss.category == "Text")
            .unwrap(),
    );
    assert_eq!(
        text,
        vec![
            Object::Node("wb-title".into()),
            Object::Node("wb-note".into())
        ]
    );
    assert!(
        text.iter()
            .all(|object| comparison.counterpart(object).is_none())
    );
    let animated = comparison.affected(
        conversion
            .losses
            .iter()
            .find(|loss| loss.category == "Animation")
            .unwrap(),
    );
    assert_eq!(animated, vec![Object::Edge("wb-e3".into())]);
    assert_eq!(
        comparison.counterpart(&animated[0]),
        Some(&Object::Edge("mmd-e-2".into()))
    );
    let mut nodes = conversion.nodes.clone();
    let mut edges = conversion.edges.clone();
    highlight(
        &mut nodes,
        &mut edges,
        &[comparison.counterpart(&animated[0]).unwrap().clone()],
    );
    assert!(nodes.iter().all(|node| !node.selected && !node.resizable));
    assert_eq!(
        edges
            .iter()
            .filter(|edge| edge.selected)
            .map(|edge| edge.id.as_ref())
            .collect::<Vec<_>>(),
        vec!["mmd-e-2"]
    );
    // Comparison selections do not leak into the live graph or converted snapshot.
    assert!(state.get_node(&"wb-auth".into()).unwrap().selected);
    assert!(conversion.edges.iter().all(|edge| !edge.selected));
}

#[test]
fn comparison_tracks_sanitized_id_collisions_and_skips_omitted_edges() {
    let nodes = vec![
        FlowNode::new("a-b", 0.0, 0.0).label("one"),
        FlowNode::new("a_b", 100.0, 0.0).label("two"),
        FlowNode::new("note", 0.0, 80.0).shape(gpui_flow::NodeShape::Text),
    ];
    let edges = vec![
        FlowEdge::new("omitted", "note", "a-b"),
        FlowEdge::new("kept", "a-b", "a_b"),
    ];
    let conversion = Conversion::export(ExportFormat::Mermaid, &FlowState::new(nodes, edges));
    let comparison = conversion.comparison.unwrap();
    assert_eq!(
        comparison.counterpart(&Object::Node("a_b".into())),
        Some(&Object::Node("a_b_2".into()))
    );
    assert!(conversion.nodes.iter().any(|node| node.id == "a_b_2"));
    assert_eq!(
        comparison.counterpart(&Object::Edge("kept".into())),
        Some(&Object::Edge("mmd-e-0".into()))
    );
    assert_eq!(
        comparison.counterpart(&Object::Edge("omitted".into())),
        None
    );
}

#[test]
fn excalidraw_comparison_preserves_object_identity_and_reports_external_source_honestly() {
    let (nodes, edges) = WhiteboardSpace::initial_graph();
    let comparison = Comparison::new(ExportFormat::Excalidraw, &nodes, &edges);
    let object = Object::Node("wb-auth".into());
    assert_eq!(comparison.counterpart(&object), Some(&object));
    let loss = LossItem {
        category: "Animation",
        message: String::new(),
    };
    assert_eq!(
        comparison.affected(&loss),
        vec![Object::Edge("wb-e3".into())]
    );
    let conversion = Conversion::export(ExportFormat::Excalidraw, &FlowState::new(nodes, edges));
    assert!(
        Conversion::import(ExportFormat::Excalidraw, conversion.source)
            .unwrap()
            .comparison
            .is_none()
    );
}

#[test]
fn warning_badges_exceed_small_text_contrast_requirement() {
    fn luminance(color: u32) -> f64 {
        let channel = |shift: u32| {
            let value = ((color >> shift) & 255u32) as f64 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    let contrast = (luminance(super::WARNING_FILL) + 0.05) / (luminance(super::WARNING_INK) + 0.05);
    assert!(contrast >= 4.5, "warning contrast was {contrast}:1");
}

#[test]
fn holding_original_and_releasing_keeps_camera_and_history_unchanged() {
    let (nodes, edges) = WhiteboardSpace::initial_graph();
    let live = FlowState::new(nodes, edges);
    let conversion = Conversion::export(ExportFormat::Mermaid, &live);
    let comparison = conversion.comparison.as_ref().unwrap();
    let mut preview = FlowState::new(conversion.nodes.clone(), conversion.edges.clone());
    preview.viewport = gpui_flow::Viewport {
        x: 123.0,
        y: -87.0,
        zoom: 0.66,
    };
    let viewport = preview.viewport;
    let object = Object::Node("wb-title".into());
    comparison.show(
        &mut preview,
        &conversion.nodes,
        &conversion.edges,
        std::slice::from_ref(&object),
        true,
    );
    assert_eq!(
        preview.nodes.iter().find(|node| node.selected).unwrap().id,
        "wb-title"
    );
    assert_eq!(
        preview
            .nodes
            .iter()
            .find(|node| node.id == "wb-title")
            .unwrap()
            .label,
        "Auth & Request Flow — Freeform Whiteboard"
    );
    comparison.show(
        &mut preview,
        &conversion.nodes,
        &conversion.edges,
        &[object],
        false,
    );
    assert!(
        preview
            .nodes
            .iter()
            .all(|node| node.id != "wb-title" && !node.selected)
    );
    assert_eq!(
        (
            preview.viewport.x,
            preview.viewport.y,
            preview.viewport.zoom
        ),
        (viewport.x, viewport.y, viewport.zoom)
    );
    assert!(!preview.can_undo());
    assert!(!preview.can_redo());
    assert_eq!(live.nodes.len(), 8);
    assert!(
        live.nodes
            .iter()
            .find(|node| node.id == "wb-auth")
            .unwrap()
            .selected
    );
}

#[test]
fn conversion_preview_leaves_live_document_unchanged_and_matches_source() {
    let (nodes, edges) = WhiteboardSpace::initial_graph();
    let state = FlowState::new(nodes, edges);
    let before =
        crate::spaces::whiteboard_excalidraw::export_to_excalidraw(&state.nodes, &state.edges).json;
    for format in [ExportFormat::Mermaid, ExportFormat::Excalidraw] {
        let preview = Conversion::export(format, &state);
        let imported = Conversion::import(format, preview.source.clone()).unwrap();
        assert_eq!(preview.nodes.len(), imported.nodes.len());
        assert_eq!(preview.edges.len(), imported.edges.len());
        for loss in imported.losses {
            assert!(preview.losses.contains(&loss));
        }
    }
    assert_eq!(
        before,
        crate::spaces::whiteboard_excalidraw::export_to_excalidraw(&state.nodes, &state.edges).json
    );
}

#[test]
fn malformed_import_is_an_error_not_an_empty_replacement() {
    assert!(Conversion::import(ExportFormat::Excalidraw, "{broken".to_string()).is_err());
    assert!(Conversion::import(ExportFormat::Mermaid, "not mermaid".to_string()).is_err());
    assert!(
        Conversion::import(
            ExportFormat::Excalidraw,
            r#"{"type":"excalidraw","version":2,"elements":[]}"#.to_string()
        )
        .is_ok()
    );
}

#[test]
fn later_canvas_reset_or_open_invalidates_pending_source_completion() {
    let mut request = SourceRequest::default();
    let pending = request.advance();
    assert!(request.accepts(pending));
    // Canvas, Reset, format switching and Apply each advance this same generation.
    request.advance();
    assert!(!request.accepts(pending));
    let next = request.advance();
    assert!(!request.accepts(pending));
    assert!(request.accepts(next));
    request.advance();
    assert!(!request.accepts(next));
}

#[test]
fn palette_and_connection_drop_id_allocations_skip_existing_ids() {
    let nodes = vec![
        FlowNode::new("wb-drop-1", 0.0, 0.0),
        FlowNode::new("wb-drop-3", 0.0, 0.0),
        FlowNode::new("wb-1", 0.0, 0.0),
    ];
    let edges = vec![FlowEdge::new("wb-e-drop-1", "wb-drop-1", "wb-drop-3")];
    let state = FlowState::new(nodes, edges);
    for prefix in ["wb-drop", "wb-e-drop", "wb"] {
        let id = state.unique_id(prefix);
        assert!(id.starts_with(prefix));
        assert!(state.get_node(&id).is_none());
        assert!(state.edges.iter().all(|edge| edge.id != id));
    }
}

#[test]
fn palette_drop_uses_canvas_origin_pan_zoom_and_grid() {
    let mut state = FlowState::new(Vec::new(), Vec::new());
    state.viewport = gpui_flow::Viewport {
        x: 20.0,
        y: 40.0,
        zoom: 2.0,
    };
    assert_eq!(
        palette_position(&state, (400.0, 300.0), (100.0, 60.0), (160.0, 68.0)),
        (60.0, 66.0),
    );
    state.snap_to_grid = true;
    state.snap_grid = (20.0, 20.0);
    assert_eq!(
        palette_position(&state, (400.0, 300.0), (100.0, 60.0), (160.0, 68.0)),
        (60.0, 60.0),
    );
}
