use gpui_flow::{FlowEdge, FlowNode, FlowState};

use super::{Conversion, ExportFormat, SourceRequest, WhiteboardSpace, palette_position};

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
