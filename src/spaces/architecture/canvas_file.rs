use super::history::unix_now_secs;
use super::*;
use crate::diagram::{digest, lock, read};
use gpui_flow::FlowEdge;
use gpui_kit::component::tooltip::Tooltip;
use std::path::{Path, PathBuf};

mod actions;
pub(super) use actions::FileAction;

#[derive(Clone)]
pub(super) enum Destination {
    New,
    Picker,
    Recent(PathBuf),
}

pub(crate) fn data_directory() -> Option<PathBuf> {
    #[cfg(feature = "capture")]
    if let Some(out) = std::env::var_os("SUBSPACE_CAPTURE_DIR") {
        return Some(PathBuf::from(out));
    }
    dirs::data_local_dir().map(|root| root.join("subspace-diagrams"))
}

#[cfg(test)]
mod tests {
    use super::{File, FlowState, Session, card, formats::Drawing, stencils::Library, write};
    use crate::spaces::architecture::files::{Opened, open_path};

    #[test]
    fn saved_state_tracks_content_across_undo_and_in_flight_edits() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let snapshot = Drawing::snapshot(&state, &Library::new());
        let mut session = Session::default();
        state.push_undo();
        state.nodes[0].label = "Changed while saving".into();
        session.saved(
            File {
                path: "Order review.json".into(),
                revision: "saved".into(),
            },
            snapshot.graph,
        );
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        state.nodes[0].selected = true;
        state.viewport.zoom = 2.;
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.name(), "Order review");
        assert!(state.redo());
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        state.nodes[0].width = Some(232.);
        session.refresh(&state);
        assert!(session.dirty);
    }

    #[test]
    fn layer_edits_mark_dirty_undo_clears_dirty_and_round_trip_through_save() {
        let boundary = card("group", "Group", "Boundary").size(420., 280.);
        let mut a = card("a", "Alpha", "rectangle");
        a.position = gpui_flow::FlowPoint::new(40., 60.);
        let mut b = card("b", "Beta", "diamond");
        b.position = gpui_flow::FlowPoint::new(240., 60.);
        let mut state = FlowState::new(vec![boundary, a, b], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Layers review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.set_node_user_hidden("b", true));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.set_node_locked("a", true));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.reorder_layer("a", gpui_flow::LayerOrder::Front));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.reparent_node("a", Some("group")));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.reorder_layer("a", gpui_flow::LayerOrder::Front));
        assert!(state.reparent_node("a", Some("group")));
        assert!(state.set_node_locked("a", true));
        assert!(state.set_node_user_hidden("b", true));
        session.refresh(&state);
        assert!(session.dirty);
        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);

        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        let mut reopened = FlowState::new(vec![], vec![]);
        reopened.open_document(document.nodes, document.edges, document.viewport);
        reopened.sync_boundary_collapse();
        assert!(reopened.get_node(&"b".into()).unwrap().user_hidden);
        assert!(reopened.get_node(&"b".into()).unwrap().hidden);
        assert!(reopened.get_node(&"a".into()).unwrap().locked);
        assert_eq!(
            reopened.get_node(&"a".into()).unwrap().parent_id.as_deref(),
            Some("group")
        );
        assert!(
            reopened.get_node(&"a".into()).unwrap().z_index
                > reopened.get_node(&"b".into()).unwrap().z_index
        );
    }

    #[test]
    fn save_checks_the_exact_opened_revision_and_can_fork_after_conflict() {
        let dir = std::env::temp_dir().join(format!("draw-save-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("drawing.json");
        let state = FlowState::new(vec![card("a", "Review", "diamond")], vec![]);
        let source = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let original = format!("{source}\n");
        std::fs::write(&path, original).unwrap();
        let Opened::Json(_, opened) = open_path(&path, false).unwrap() else {
            panic!("expected JSON")
        };
        let saved = write(path.clone(), Some(&opened), source.as_bytes()).unwrap();
        assert_ne!(saved.revision, opened.revision);
        std::fs::write(&path, b"external changes").unwrap();
        assert!(
            write(path.clone(), Some(&saved), source.as_bytes())
                .unwrap_err()
                .contains("changed on disk")
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"external changes");
        let copy = write(dir.join("copy.json"), Some(&saved), source.as_bytes()).unwrap();
        assert!(matches!(open_path(&copy.path, false), Ok(Opened::Json(..))));
        std::fs::remove_file(&path).unwrap();
        assert!(write(path.clone(), Some(&saved), source.as_bytes()).is_err());
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn paper_changes_mark_dirty_undo_clears_dirty_and_saving_resets_saved_paper() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Paper review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_paper, gpui_flow::Paper::default());

        let warm_lines = gpui_flow::Paper {
            pattern: gpui_flow::PaperPattern::Lines,
            tone: gpui_flow::PaperTone::Warm,
        };
        state.push_undo();
        state.paper = warm_lines;
        session.refresh(&state);
        assert!(session.dirty);
        assert_eq!(session.saved_paper, gpui_flow::Paper::default());

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(state.paper, gpui_flow::Paper::default());

        state.push_undo();
        state.paper = warm_lines;
        let saved = Drawing::snapshot(&state, &lib);
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_paper, warm_lines);
    }

    #[test]
    fn visual_style_changes_mark_dirty_undo_clears_dirty_and_saving_resets_saved_style() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Style review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_style, gpui_flow::VisualStyle::Clean);

        assert!(state.set_visual_style(gpui_flow::VisualStyle::Blueprint));
        session.refresh(&state);
        assert!(session.dirty);
        assert_eq!(session.saved_style, gpui_flow::VisualStyle::Clean);

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(state.style, gpui_flow::VisualStyle::Clean);

        assert!(state.set_visual_style(gpui_flow::VisualStyle::Comic));
        let saved = Drawing::snapshot(&state, &lib);
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_style, gpui_flow::VisualStyle::Comic);
    }

    #[test]
    fn design_system_changes_mark_dirty_undo_clears_dirty_and_saving_resets_saved_design_system() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Design system review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_design_system.is_default());

        assert!(state.set_design_system_preset(gpui_flow::DesignSystemPreset::CloudNeon));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_design_system.is_default());
        assert_eq!(
            state.design_system.preset,
            gpui_flow::DesignSystemPreset::CloudNeon
        );

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(state.design_system.is_default());

        assert!(state.set_design_system_preset(gpui_flow::DesignSystemPreset::PrintMono));
        assert!(state.set_nodes_semantic_role(&["a".into()], Some(gpui_flow::SemanticRole::Risk)));
        let saved = Drawing::snapshot(&state, &lib);
        assert_eq!(
            saved.graph.design_system.preset,
            gpui_flow::DesignSystemPreset::PrintMono
        );
        assert_eq!(
            saved.graph.nodes[0].semantic_role,
            Some(gpui_flow::SemanticRole::Risk)
        );
        let encoded = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(
            session.saved_design_system.preset,
            gpui_flow::DesignSystemPreset::PrintMono
        );

        let (document, _) = Drawing::decode(encoded.as_bytes()).unwrap();
        assert_eq!(
            document.design_system.preset,
            gpui_flow::DesignSystemPreset::PrintMono
        );
        assert_eq!(
            document.nodes[0].semantic_role,
            Some(gpui_flow::SemanticRole::Risk)
        );
        let mut reopened = FlowState::new(vec![], vec![]);
        reopened.open_document(
            document.nodes.clone(),
            document.edges.clone(),
            document.viewport,
        );
        reopened.design_system = document.design_system;
        assert_eq!(
            reopened.design_system.preset,
            gpui_flow::DesignSystemPreset::PrintMono
        );
        assert_eq!(
            reopened.nodes[0].semantic_role,
            Some(gpui_flow::SemanticRole::Risk)
        );
    }

    #[test]
    fn bookmark_changes_mark_dirty_undo_clears_dirty_and_saving_resets_saved_bookmarks() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Bookmark review.json".into(),
            revision: "saved".into(),
        };
        let bookmark = |id: &str, name: &str| gpui_flow::ViewportBookmark {
            id: id.into(),
            name: name.into(),
            viewport: gpui_flow::Viewport {
                x: 12.,
                y: -8.,
                zoom: 1.5,
            },
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_bookmarks.is_empty());

        state.push_undo();
        state.bookmarks.push(bookmark("view-1", "Overview"));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_bookmarks.is_empty());

        assert!(state.undo());
        session.refresh(&state);
        assert!(state.bookmarks.is_empty());
        assert!(!session.dirty);

        state.push_undo();
        state.bookmarks.push(bookmark("view-1", "Overview"));
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(
            session.saved_bookmarks,
            vec![bookmark("view-1", "Overview")]
        );

        state.push_undo();
        state.bookmarks[0].name = "Detail".into();
        session.refresh(&state);
        assert!(session.dirty);

        state.push_undo();
        state.bookmarks.retain(|b| b.id != "view-1");
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_bookmarks.len() == 1);

        assert!(state.undo());
        session.refresh(&state);
        assert_eq!(state.bookmarks[0].name, "Detail");
        assert!(session.dirty);

        assert!(state.undo());
        session.refresh(&state);
        assert_eq!(state.bookmarks[0].name, "Overview");
        assert!(!session.dirty);

        state.push_undo();
        state.bookmarks[0].name = "Detail".into();
        let saved = Drawing::snapshot(&state, &lib);
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_bookmarks, vec![bookmark("view-1", "Detail")]);
    }

    #[test]
    fn boundary_collapse_marks_dirty_undo_clears_dirty_saving_resets_dirty_and_reopening_restores_it()
     {
        let mut boundary = card("group", "Storefront", "Boundary").size(488., 320.);
        boundary.stroke_color = Some(0x147eba);
        let mut child = card("child", "Web app", "rectangle");
        child.parent_id = Some("group".into());
        let out = card("out", "Payments", "rectangle");
        let mut state = FlowState::new(
            vec![boundary, child, out],
            vec![gpui_flow::FlowEdge::new("external", "child", "out")],
        );
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Boundary review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.toggle_boundary_collapse("group"));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.get_node(&"group".into()).unwrap().collapsed);
        assert!(state.get_node(&"child".into()).unwrap().hidden);

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(!state.get_node(&"group".into()).unwrap().collapsed);
        assert!(!state.get_node(&"child".into()).unwrap().hidden);

        assert!(state.toggle_boundary_collapse("group"));
        session.refresh(&state);
        assert!(session.dirty);
        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(
            session
                .saved_nodes
                .iter()
                .find(|n| n.id == "group")
                .is_some_and(|n| n.collapsed)
        );

        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        let mut reopened = FlowState::new(vec![], vec![]);
        reopened.open_document(document.nodes, document.edges, document.viewport);
        reopened.sync_boundary_collapse();
        let group = reopened.get_node(&"group".into()).unwrap();
        assert!(group.collapsed);
        assert_eq!(
            group.dimensions(),
            (
                gpui_flow::COLLAPSED_BOUNDARY_WIDTH,
                gpui_flow::COLLAPSED_BOUNDARY_HEIGHT
            )
        );
        assert_eq!(group.expanded_size, Some((488., 320.)));
        assert!(reopened.get_node(&"child".into()).unwrap().hidden);
        assert!(reopened.is_edge_proxied(&reopened.edges[0]));
        assert_eq!(Drawing::snapshot(&reopened, &lib).encode().unwrap(), bytes);
    }

    #[test]
    fn trunk_expansion_marks_dirty_undo_clears_dirty_and_saving_resets_saved_trunks() {
        let nodes = vec![
            card("a", "Orders API", "rectangle"),
            card("b", "Payments", "rectangle"),
        ];
        let edges = vec![
            gpui_flow::FlowEdge::new("e1", "a", "b"),
            gpui_flow::FlowEdge::new("e2", "a", "b"),
        ];
        let mut state = FlowState::new(nodes, edges);
        let trunk = gpui_flow::edges::detect_trunks(&state).remove(0);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Trunk review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_expanded_trunks.is_empty());

        assert!(state.toggle_trunk(trunk.id.clone()));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_expanded_trunks.is_empty());

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(state.expanded_trunks.is_empty());

        assert!(state.toggle_trunk(trunk.id.clone()));
        session.refresh(&state);
        assert!(session.dirty);
        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_expanded_trunks, vec![trunk.id.clone()]);

        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(document.expanded_trunks, vec![trunk.id]);
    }

    #[test]
    fn pin_and_constraint_changes_mark_dirty_undo_clears_dirty_and_saving_resets_saved_state() {
        let mut a = card("a", "Orders API", "rectangle");
        a.position = gpui_flow::FlowPoint::new(0., 0.);
        let mut b = card("b", "Payments", "rectangle");
        b.position = gpui_flow::FlowPoint::new(260., 0.);
        let mut state = FlowState::new(vec![a, b], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Constraints review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_layout_constraints.is_empty());

        assert!(state.toggle_node_pinned("a"));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(!session.saved_nodes[0].pinned);

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);

        assert!(state.toggle_node_pinned("a"));
        assert!(
            state
                .add_layout_constraint("a", "b", gpui_flow::ConstraintKind::LeftOf)
                .is_some()
        );
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_layout_constraints.is_empty());

        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_nodes[0].pinned);
        assert_eq!(session.saved_layout_constraints.len(), 1);

        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(
            document.layout_constraints,
            session.saved_layout_constraints
        );
        assert!(document.nodes[0].pinned);

        let id = state.layout_constraints[0].id.to_string();
        assert!(state.remove_layout_constraint(&id));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
    }

    #[test]
    fn presentation_frames_mark_dirty_undo_save_and_reopen() {
        let mut a = card("a", "Orders API", "rectangle");
        a.position = gpui_flow::FlowPoint::new(0., 0.);
        a.selected = true;
        let mut b = card("b", "Payments", "rectangle");
        b.position = gpui_flow::FlowPoint::new(260., 0.);
        b.selected = true;
        let mut edge = gpui_flow::FlowEdge::new("e", "a", "b");
        edge.selected = true;
        let mut state = FlowState::new(vec![a, b], vec![edge]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Presentation review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_presentation_frames.is_empty());

        assert!(
            state
                .capture_presentation_frame("Request journey", "Follow the hops", true)
                .is_some()
        );
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_presentation_frames.is_empty());
        assert_eq!(state.presentation_frames.len(), 1);

        assert!(state.undo());
        session.refresh(&state);
        assert!(state.presentation_frames.is_empty());
        assert!(!session.dirty);

        assert!(
            state
                .capture_presentation_frame("Request journey", "Follow the hops", true)
                .is_some()
        );
        session.refresh(&state);
        assert!(session.dirty);
        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_presentation_frames.len(), 1);
        assert_eq!(
            session.saved_presentation_frames[0].title,
            "Request journey"
        );

        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(
            document.presentation_frames,
            session.saved_presentation_frames
        );
        let mut reopened = FlowState::new(vec![], vec![]);
        reopened.open_document(document.nodes, document.edges, document.viewport);
        reopened.presentation_frames = document.presentation_frames;
        assert_eq!(reopened.presentation_frames, state.presentation_frames);
        assert_eq!(
            reopened.presentation_frames[0].journey_edges[0].as_ref(),
            "e"
        );

        let id = state.presentation_frames[0].id.clone();
        let mut updated = state.presentation_frames[0].clone();
        updated.title = "Updated journey".into();
        assert!(state.update_presentation_frame(&id, updated));
        session.refresh(&state);
        assert!(session.dirty);
        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(state.presentation_frames[0].title, "Request journey");
    }

    #[test]
    fn layout_preview_does_not_dirty_session_until_applied() {
        let mut a = card("a", "Receive", "rectangle").size(180., 90.);
        a.position = gpui_flow::FlowPoint::new(0., 0.);
        let mut b = card("b", "Send", "diamond").size(180., 90.);
        b.position = gpui_flow::FlowPoint::new(640., 320.);
        let mut state = FlowState::new(vec![a, b], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        session.saved(
            File {
                path: "Layout review.json".into(),
                revision: "saved".into(),
            },
            Drawing::snapshot(&state, &lib).graph,
        );
        session.refresh(&state);
        assert!(!session.dirty);

        let baseline = state.nodes.clone();
        let plan = state.compute_layout(gpui_flow::LayoutPreset::Horizontal);
        assert!(plan.moved_count > 0);
        for (id, target) in &plan.positions {
            if let Some(node) = state.get_node_mut(id)
                && !node.locked
            {
                node.position = *target;
            }
        }
        assert!(!session.is_dirty_with_nodes(&state, Some(&baseline)));
        assert!(!session.dirty);

        state.nodes = baseline;
        state.rebuild_lookup();
        assert!(!session.is_dirty_with_nodes(&state, None));
        assert!(!session.dirty);

        assert!(state.apply_layout_preset(gpui_flow::LayoutPreset::Horizontal));
        assert!(session.is_dirty_with_nodes(&state, None));
        assert!(session.dirty);
    }

    #[test]
    fn multi_page_session_tracks_inactive_pages_names_order_and_active_edits() {
        use crate::spaces::architecture::formats::{
            self, DEFAULT_PAGE_ID, DEFAULT_PAGE_NAME, DrawingPage,
        };
        let lib = Library::new();
        let live = FlowState::new(vec![card("a", "Overview node", "rectangle")], vec![]);
        let page2_state = FlowState::new(vec![card("b", "Details node", "diamond")], vec![]);
        let base_pages = vec![
            DrawingPage {
                id: DEFAULT_PAGE_ID.to_owned(),
                name: DEFAULT_PAGE_NAME.to_owned(),
                graph: formats::document(&live),
            },
            DrawingPage {
                id: "page-2".to_owned(),
                name: "Details".to_owned(),
                graph: formats::document(&page2_state),
            },
        ];
        let drawing = Drawing::snapshot_pages(&live, &lib, &base_pages, DEFAULT_PAGE_ID);
        let saved_pages = drawing.pages.clone();
        let mut session = Session::default();
        let file = || File {
            path: "Pages review.json".into(),
            revision: "saved".into(),
        };
        session.saved_with_pages(
            file(),
            drawing.graph,
            drawing.pages,
            DEFAULT_PAGE_ID.to_owned(),
        );
        session.refresh_with_nodes(&live, None, &saved_pages, DEFAULT_PAGE_ID);
        assert!(!session.dirty);
        assert_eq!(session.saved_active_page, DEFAULT_PAGE_ID);
        assert_eq!(session.saved_pages.len(), 2);

        let page2_state = FlowState::new(
            saved_pages[1].graph.nodes.clone(),
            saved_pages[1].graph.edges.clone(),
        );
        session.refresh_with_nodes(&page2_state, None, &saved_pages, "page-2");
        assert!(!session.dirty);

        let mut edited = FlowState::new(
            saved_pages[1].graph.nodes.clone(),
            saved_pages[1].graph.edges.clone(),
        );
        edited.nodes[0].label = "Changed active".into();
        session.refresh_with_nodes(&edited, None, &saved_pages, "page-2");
        assert!(session.dirty);

        let mut changed = saved_pages.clone();
        changed[1].graph.nodes[0].label = "Changed inactive".into();
        session.refresh_with_nodes(&live, None, &changed, DEFAULT_PAGE_ID);
        assert!(session.dirty);

        let mut changed = saved_pages.clone();
        changed[1].name = "Renamed".into();
        session.refresh_with_nodes(&live, None, &changed, DEFAULT_PAGE_ID);
        assert!(session.dirty);

        session.refresh_with_nodes(&live, None, &saved_pages, DEFAULT_PAGE_ID);
        assert!(!session.dirty);

        let mut added = saved_pages.clone();
        added.push(DrawingPage {
            id: "page-3".to_owned(),
            name: "New page".to_owned(),
            graph: formats::empty_page_document(),
        });
        session.refresh_with_nodes(&live, None, &added, DEFAULT_PAGE_ID);
        assert!(session.dirty);

        let mut reordered = saved_pages.clone();
        reordered.swap(0, 1);
        session.refresh_with_nodes(&live, None, &reordered, DEFAULT_PAGE_ID);
        assert!(session.dirty);

        session.refresh_with_nodes(&live, None, &saved_pages[..1], DEFAULT_PAGE_ID);
        assert!(session.dirty);

        let mut renamed_active = saved_pages.clone();
        renamed_active[0].name = "Renamed overview".into();
        session.refresh_with_nodes(&live, None, &renamed_active, DEFAULT_PAGE_ID);
        assert!(session.dirty);

        session.refresh_with_nodes(&live, None, &saved_pages, DEFAULT_PAGE_ID);
        assert!(!session.dirty);
    }

    #[test]
    fn component_changes_mark_dirty_undo_clears_dirty_and_saving_resets_saved_components() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Components review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(session.saved_components.is_empty());

        let component_id = state
            .create_component_from_node(&"a".into(), Some("Review card"))
            .expect("component created");
        session.refresh(&state);
        assert!(session.dirty);
        assert!(session.saved_components.is_empty());

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert!(state.components.is_empty());

        assert!(state.redo());
        session.refresh(&state);
        assert!(session.dirty);
        assert_eq!(state.components.len(), 1);

        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(document.components.len(), 1);
        assert_eq!(document.components[0].id, component_id);
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_components.len(), 1);
        assert_eq!(session.saved_components[0].name, "Review card");

        assert!(state.rename_component(&component_id, "Renamed card"));
        session.refresh(&state);
        assert!(session.dirty);
    }

    #[test]
    fn version_snapshots_mark_dirty_and_history_scrub_preserves_clean_state() {
        use crate::spaces::architecture::formats::{self, DEFAULT_PAGE_ID};
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "History review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);

        let snapshot =
            state.capture_version_snapshot("First", gpui_flow::SnapshotTrigger::Checkpoint, 1);
        session.refresh(&state);
        assert!(session.dirty);

        let graph = formats::document(&state);
        session.saved(file(), graph.clone());
        session.refresh(&state);
        assert!(!session.dirty);

        let baseline = graph;
        let pages = vec![formats::DrawingPage {
            id: DEFAULT_PAGE_ID.to_owned(),
            name: formats::DEFAULT_PAGE_NAME.to_owned(),
            graph: baseline.clone(),
        }];
        state.nodes.clear();
        state.rebuild_lookup();
        session.refresh_with_history_baseline(&state, None, &baseline, &pages, DEFAULT_PAGE_ID);
        assert!(!session.dirty);
        assert_eq!(snapshot.id, "snap-1");

        assert!(state.delete_version_snapshot(&snapshot.id));
        session.refresh_with_history_baseline(&state, None, &baseline, &pages, DEFAULT_PAGE_ID);
        assert!(session.dirty);
    }

    #[test]
    fn fresh_untitled_session_starts_clean_with_default_overview_page() {
        use crate::spaces::architecture::formats::{
            self, DEFAULT_PAGE_ID, DEFAULT_PAGE_NAME, DrawingPage,
        };
        let empty = FlowState::new(vec![], vec![]);
        let pages = vec![DrawingPage {
            id: DEFAULT_PAGE_ID.to_owned(),
            name: DEFAULT_PAGE_NAME.to_owned(),
            graph: formats::empty_page_document(),
        }];
        let mut session = Session::default();
        session.refresh_with_nodes(&empty, None, &pages, DEFAULT_PAGE_ID);
        assert!(!session.dirty);
    }

    #[test]
    fn tool_defaults_edits_mark_dirty_undo_clears_dirty_and_saving_resets_saved_defaults() {
        let mut state = FlowState::new(vec![card("a", "Review", "rectangle")], vec![]);
        let lib = Library::new();
        let mut session = Session::default();
        let file = || File {
            path: "Defaults review.json".into(),
            revision: "saved".into(),
        };
        session.saved(file(), Drawing::snapshot(&state, &lib).graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(
            session.saved_tool_defaults,
            gpui_flow::ToolDefaults::default()
        );

        let mut defaults = gpui_flow::ToolDefaults::default();
        defaults.rectangle.fill = Some(0xdceaff);
        defaults.sticky = Some(true);
        assert!(state.set_tool_defaults(defaults.clone()));
        session.refresh(&state);
        assert!(session.dirty);
        assert_eq!(
            session.saved_tool_defaults,
            gpui_flow::ToolDefaults::default()
        );

        assert!(state.undo());
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(state.tool_defaults, gpui_flow::ToolDefaults::default());

        assert!(state.set_tool_defaults(defaults.clone()));
        let saved = Drawing::snapshot(&state, &lib);
        let bytes = saved.encode().unwrap();
        session.saved(file(), saved.graph);
        session.refresh(&state);
        assert!(!session.dirty);
        assert_eq!(session.saved_tool_defaults, defaults);
        let (document, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(document.tool_defaults, defaults);
    }
}

#[derive(Debug, Clone)]
pub(super) struct File {
    pub path: PathBuf,
    pub revision: String,
}

pub(super) struct Session {
    current: Option<File>,
    saved_nodes: Vec<FlowNode>,
    saved_edges: Vec<FlowEdge>,
    saved_paper: gpui_flow::Paper,
    saved_style: gpui_flow::VisualStyle,
    saved_design_system: gpui_flow::DesignSystem,
    saved_tool_defaults: gpui_flow::ToolDefaults,
    saved_bookmarks: Vec<gpui_flow::ViewportBookmark>,
    saved_expanded_trunks: Vec<String>,
    saved_layout_constraints: Vec<gpui_flow::LayoutConstraint>,
    saved_presentation_frames: Vec<gpui_flow::PresentationFrame>,
    saved_components: Vec<gpui_flow::ComponentDef>,
    saved_versions: Vec<gpui_flow::VersionSnapshot>,
    saved_pages: Vec<formats::DrawingPage>,
    saved_active_page: String,
    pub(super) dirty: bool,
    pub(super) recovered: bool,
    saving: Option<u64>,
    pub error: Option<SharedString>,
    pub save_failed: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            current: None,
            saved_nodes: Vec::new(),
            saved_edges: Vec::new(),
            saved_paper: gpui_flow::Paper::default(),
            saved_style: gpui_flow::VisualStyle::Clean,
            saved_design_system: gpui_flow::DesignSystem::default(),
            saved_tool_defaults: gpui_flow::ToolDefaults::default(),
            saved_bookmarks: Vec::new(),
            saved_expanded_trunks: Vec::new(),
            saved_layout_constraints: Vec::new(),
            saved_presentation_frames: Vec::new(),
            saved_components: Vec::new(),
            saved_versions: Vec::new(),
            saved_pages: vec![formats::DrawingPage {
                id: formats::DEFAULT_PAGE_ID.to_owned(),
                name: formats::DEFAULT_PAGE_NAME.to_owned(),
                graph: formats::empty_page_document(),
            }],
            saved_active_page: formats::DEFAULT_PAGE_ID.to_owned(),
            dirty: false,
            recovered: false,
            saving: None,
            error: None,
            save_failed: false,
        }
    }
}

fn normalize_pages(
    graph: &document::Document,
    pages: Vec<formats::DrawingPage>,
    active_page: String,
) -> (Vec<formats::DrawingPage>, String) {
    if pages.is_empty() {
        (
            vec![formats::DrawingPage {
                id: formats::DEFAULT_PAGE_ID.to_owned(),
                name: formats::DEFAULT_PAGE_NAME.to_owned(),
                graph: graph.clone(),
            }],
            formats::DEFAULT_PAGE_ID.to_owned(),
        )
    } else {
        let active = if pages.iter().any(|page| page.id == active_page) {
            active_page
        } else {
            pages[0].id.clone()
        };
        (pages, active)
    }
}

fn nodes_match(saved: &[FlowNode], live: &[FlowNode]) -> bool {
    saved.len() == live.len()
        && saved.iter().zip(live).all(|(old, node)| {
            if old.dimensions() != node.dimensions() {
                return false;
            }
            let mut old = old.clone();
            old.selected = node.selected;
            old.dragging = node.dragging;
            old.width = node.width;
            old.height = node.height;
            old.measured_width = node.measured_width;
            old.measured_height = node.measured_height;
            old == *node
        })
}

fn edges_match(saved: &[FlowEdge], live: &[FlowEdge]) -> bool {
    saved.len() == live.len()
        && saved.iter().zip(live).all(|(old, edge)| {
            let mut old = old.clone();
            old.selected = edge.selected;
            old == *edge
        })
}

fn document_content_matches(live: &document::Document, saved: &document::Document) -> bool {
    live.paper == saved.paper
        && live.style == saved.style
        && live.design_system == saved.design_system
        && live.tool_defaults == saved.tool_defaults
        && live.bookmarks == saved.bookmarks
        && live.expanded_trunks == saved.expanded_trunks
        && live.layout_constraints == saved.layout_constraints
        && live.presentation_frames == saved.presentation_frames
        && live.components == saved.components
        && nodes_match(&saved.nodes, &live.nodes)
        && edges_match(&saved.edges, &live.edges)
}

fn document_matches(live: &document::Document, saved: &document::Document) -> bool {
    document_content_matches(live, saved) && live.versions == saved.versions
}

fn state_matches(
    state: &FlowState,
    nodes: &[FlowNode],
    saved: &document::Document,
    versions: &[gpui_flow::VersionSnapshot],
) -> bool {
    saved.paper.unwrap_or_default() == state.paper
        && saved.style == state.style
        && saved.design_system == state.design_system
        && saved.tool_defaults == state.tool_defaults
        && saved.bookmarks == state.bookmarks
        && saved.expanded_trunks == state.expanded_trunks
        && saved.layout_constraints == state.layout_constraints
        && saved.presentation_frames == state.presentation_frames
        && saved.components == state.components
        && nodes_match(&saved.nodes, nodes)
        && edges_match(&saved.edges, &state.edges)
        && saved.versions == versions
}

impl Session {
    pub(super) fn current_path(&self) -> Option<&Path> {
        self.current.as_ref().map(|file| file.path.as_path())
    }

    pub(super) fn untitled(&self) -> bool {
        self.current.is_none() && self.saving.is_none()
    }

    #[cfg(test)]
    pub(super) fn refresh(&mut self, state: &FlowState) {
        let active = if self.saved_active_page.is_empty() {
            formats::DEFAULT_PAGE_ID.to_owned()
        } else {
            self.saved_active_page.clone()
        };
        let pages = vec![formats::DrawingPage {
            id: active.clone(),
            name: formats::DEFAULT_PAGE_NAME.to_owned(),
            graph: formats::document(state),
        }];
        self.refresh_with_nodes(state, None, &pages, &active);
    }

    pub(super) fn refresh_with_nodes(
        &mut self,
        state: &FlowState,
        preview_baseline: Option<&[gpui_flow::FlowNode]>,
        pages: &[formats::DrawingPage],
        active_page: &str,
    ) {
        self.refresh_with_baselines(state, preview_baseline, None, pages, active_page);
    }

    pub(super) fn refresh_with_history_baseline(
        &mut self,
        state: &FlowState,
        preview_baseline: Option<&[gpui_flow::FlowNode]>,
        history_baseline: &document::Document,
        pages: &[formats::DrawingPage],
        active_page: &str,
    ) {
        self.refresh_with_baselines(
            state,
            preview_baseline,
            Some(history_baseline),
            pages,
            active_page,
        );
    }

    fn refresh_with_baselines(
        &mut self,
        state: &FlowState,
        preview_baseline: Option<&[gpui_flow::FlowNode]>,
        history_baseline: Option<&document::Document>,
        pages: &[formats::DrawingPage],
        active_page: &str,
    ) {
        let nodes = preview_baseline.unwrap_or(&state.nodes);
        // Selection, layout measurements and camera navigation are transient
        // and do not constitute a drawing edit. Layer order is explicit state.
        let saved_active = self.saved_pages.iter().find(|page| page.id == active_page);
        let mut pages_dirty = self.saved_pages.len() != pages.len() || saved_active.is_none();
        if !pages_dirty {
            for (page, saved) in pages.iter().zip(&self.saved_pages) {
                if page.id != saved.id || page.name != saved.name {
                    pages_dirty = true;
                    break;
                }
                if page.id != active_page && !document_matches(&page.graph, &saved.graph) {
                    pages_dirty = true;
                    break;
                }
            }
        }
        let active_dirty = saved_active.is_some_and(|saved| match history_baseline {
            Some(baseline) => {
                !document_content_matches(baseline, &saved.graph)
                    || saved.graph.versions != state.version_snapshots
            }
            None => !state_matches(state, nodes, &saved.graph, &state.version_snapshots),
        });
        self.dirty = self.recovered || pages_dirty || active_dirty;
    }

    #[cfg(test)]
    pub(super) fn is_dirty_with_nodes(
        &mut self,
        state: &FlowState,
        preview_baseline: Option<&[gpui_flow::FlowNode]>,
    ) -> bool {
        let active = if self.saved_active_page.is_empty() {
            formats::DEFAULT_PAGE_ID.to_owned()
        } else {
            self.saved_active_page.clone()
        };
        let pages = vec![formats::DrawingPage {
            id: active.clone(),
            name: formats::DEFAULT_PAGE_NAME.to_owned(),
            graph: formats::document(state),
        }];
        self.refresh_with_nodes(state, preview_baseline, &pages, &active);
        self.dirty
    }

    fn name(&self) -> String {
        if self.recovered {
            return "Recovered drawing".into();
        }
        self.current
            .as_ref()
            .and_then(|f| f.path.file_stem())
            .map_or_else(|| "Untitled".into(), |n| n.to_string_lossy().into_owned())
    }

    fn reset_untitled(
        &mut self,
        graph: document::Document,
        pages: Vec<formats::DrawingPage>,
        active_page: String,
    ) {
        let (pages, active_page) = normalize_pages(&graph, pages, active_page);
        self.saved_nodes = graph.nodes.clone();
        self.saved_edges = graph.edges.clone();
        self.saved_paper = graph.paper.unwrap_or_default();
        self.saved_style = graph.style;
        self.saved_design_system = graph.design_system.clone();
        self.saved_tool_defaults = graph.tool_defaults.clone();
        self.saved_bookmarks = graph.bookmarks.clone();
        self.saved_expanded_trunks = graph.expanded_trunks.clone();
        self.saved_layout_constraints = graph.layout_constraints.clone();
        self.saved_presentation_frames = graph.presentation_frames.clone();
        self.saved_components = graph.components.clone();
        self.saved_versions = graph.versions.clone();
        self.saved_pages = pages;
        self.saved_active_page = active_page;
        self.dirty = false;
    }

    #[cfg(test)]
    fn saved(&mut self, file: File, graph: document::Document) {
        self.saved_with_pages(file, graph, Vec::new(), String::new());
    }

    fn saved_with_pages(
        &mut self,
        file: File,
        graph: document::Document,
        pages: Vec<formats::DrawingPage>,
        active_page: String,
    ) {
        self.reset_untitled(graph, pages, active_page);
        self.current = Some(file);
        self.recovered = false;
        self.error = None;
        self.save_failed = false;
    }
}

impl File {
    fn check_revision(&self) -> Result<(), String> {
        if read(&self.path)?.is_none_or(|data| digest(&data) != self.revision) {
            return Err(
                "The file changed on disk. Use Save As to keep your edits in a separate file."
                    .into(),
            );
        }
        Ok(())
    }
}

fn write(path: PathBuf, current: Option<&File>, bytes: &[u8]) -> Result<File, String> {
    if stencils::extension(&path) != "json" {
        return Err("Choose a filename ending in .json.".into());
    }
    let _guard = lock(&path)?;
    if let Some(file) = current.filter(|f| f.path == path) {
        file.check_revision()?;
    }
    document::write_file(&path, bytes)?;
    Ok(File {
        path,
        revision: digest(bytes),
    })
}

impl Architecture {
    pub(super) fn document_title(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let name = self.file.name();
        let status = if self.file.saving.is_some() {
            "Saving…"
        } else if self.file.dirty {
            "Unsaved"
        } else if self.file.current.is_some() {
            "Saved"
        } else {
            ""
        };
        let path = self
            .file
            .current
            .as_ref()
            .map_or_else(|| name.clone(), |f| f.path.display().to_string());
        h_flex()
            .id("drawing-name")
            .role(Role::Button)
            .focusable()
            .tab_stop(true)
            .aria_label(format!("{name} {status} · Save drawing"))
            .gap_1()
            .px_2()
            .h(px(28.))
            .rounded_md()
            .cursor_pointer()
            .text_xs()
            .hover(|el| el.bg(t.button_hover))
            .focus_visible(|el| el.bg(t.button_on))
            .child(
                div()
                    .max_w(px(if compact { 78. } else { 154. }))
                    .truncate()
                    .text_color(t.fg_strong)
                    .child(name),
            )
            .when(!status.is_empty(), |el| {
                el.child(div().size(px(5.)).rounded_full().bg(if self.file.dirty {
                    t.accent
                } else {
                    t.muted
                }))
                .child(
                    div()
                        .w(px(58.))
                        .text_color(if self.file.dirty { t.fg_strong } else { t.fg })
                        .child(status),
                )
            })
            .tooltip(move |w, cx| Tooltip::new(format!("{path} · Save ⌘S")).build(w, cx))
            .on_click(cx.listener(|s, _, _, cx| s.save_drawing(false, cx)))
            .into_any_element()
    }

    pub(super) fn refresh_dirty(&mut self, cx: &mut Context<Self>) {
        let state = self.core.state.read(cx);
        let preview = self
            .layout_preview
            .as_ref()
            .map(|session| session.baseline_nodes.clone());
        if let Some(scrub) = self.history_scrub.as_ref() {
            self.file.refresh_with_history_baseline(
                state,
                preview.as_deref(),
                &scrub.baseline_doc,
                &self.doc_pages,
                &self.active_page_id,
            );
        } else {
            self.file.refresh_with_nodes(
                state,
                preview.as_deref(),
                &self.doc_pages,
                &self.active_page_id,
            );
        }
    }

    pub(super) fn save_drawing(&mut self, save_as: bool, cx: &mut Context<Self>) {
        if self.file.saving.is_some() {
            return;
        }
        self.discard_history_scrub(cx);
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.commit_label(cx);
        self.refresh_dirty(cx);
        if self.file.dirty && !self.core.state.read(cx).version_snapshots.is_empty() {
            self.core.state.update(cx, |state, cx| {
                state.record_save_snapshot("Saved", unix_now_secs());
                cx.notify();
            });
        }
        let state = self.core.state.read(cx);
        if state.drag_state.is_some()
            || state.resize_state.is_some()
            || state.waypoint_drag.is_some()
        {
            return;
        }
        let drawing = formats::Drawing::snapshot_pages(
            state,
            &self.library.borrow(),
            &self.doc_pages,
            &self.active_page_id,
        );
        let current = self.file.current.clone();
        let picker = (save_as || current.is_none()).then(|| {
            let dir = current
                .as_ref()
                .and_then(|f| f.path.parent())
                .map(Path::to_owned)
                .or_else(dirs::document_dir)
                .unwrap_or_else(|| PathBuf::from("."));
            cx.prompt_for_new_path(&dir, Some(&format!("{}.json", self.file.name())))
        });
        self.request += 1;
        let ticket = self.request;
        self.file.saving = Some(ticket);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let path = match picker {
                Some(picker) => match picker.await {
                    Ok(Ok(path)) => Ok(path),
                    Ok(Err(error)) => Err(error.to_string()),
                    Err(_) => Ok(None),
                },
                None => Ok(current.as_ref().map(|file| file.path.clone())),
            };
            let result = cx
                .background_spawn(async move {
                    let Some(path) = path? else { return Ok(None) };
                    let json = drawing.encode()?;
                    let file = write(path, current.as_ref(), json.as_bytes())?;
                    Ok::<_, String>(Some((file, drawing)))
                })
                .await;
            _ = this.update(cx, |s, cx| {
                if s.file.saving != Some(ticket) {
                    return;
                }
                s.file.saving = None;
                match result {
                    Ok(Some((file, drawing))) => {
                        s.update_recent(recent::Change::Remember(file.path.clone()), cx);
                        let formats::Drawing {
                            graph,
                            pages,
                            active_page,
                            ..
                        } = drawing;
                        s.file.saved_with_pages(
                            file,
                            graph,
                            pages,
                            active_page.unwrap_or_default(),
                        );
                        s.refresh_dirty(cx);
                        s.queue_recovery(cx);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        s.file.error = Some(format!("Couldn’t save. {error}").into());
                        s.file.save_failed = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start_document(
        &mut self,
        file: Option<File>,
        graph: document::Document,
        assets: Library,
        pages: Vec<formats::DrawingPage>,
        active_page: String,
        cx: &mut Context<Self>,
    ) {
        self.discard_history_scrub(cx);
        self.discard_layout_preview(cx);
        self.stop_presentation_mode(None, cx);
        self.present_open = false;
        self.editing_slide_id = None;
        self.show_style = false;
        self.show_frame = false;
        self.show_text = false;
        self.clear_recovery(cx);
        self.request += 1;
        self.tool = "select";
        self.slash = None;
        self.drag = None;
        self.editing = None;
        self.draft_text = None;
        self.views_open = false;
        self.renaming_bookmark = None;
        self.port_renaming = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.clear_find_state(cx);
        self.clear_layers_state(cx);
        self.library.borrow_mut().extend(assets);
        self.filter(cx);
        self.file = Session::default();
        let (doc_pages, active_page_id) = if pages.is_empty() {
            (
                vec![formats::DrawingPage {
                    id: formats::DEFAULT_PAGE_ID.to_owned(),
                    name: formats::DEFAULT_PAGE_NAME.to_owned(),
                    graph: graph.clone(),
                }],
                formats::DEFAULT_PAGE_ID.to_owned(),
            )
        } else {
            let active = if pages.iter().any(|page| page.id == active_page) {
                active_page
            } else {
                pages[0].id.clone()
            };
            (pages, active)
        };
        self.doc_pages = doc_pages;
        self.active_page_id = active_page_id.clone();
        self.page_histories.clear();
        self.nav_back.clear();
        self.nav_forward.clear();
        self.breadcrumbs = vec![active_page_id.clone()];
        let paper = graph.paper.unwrap_or_default();
        let style = graph.style;
        let design_system = graph.design_system.clone();
        let tool_defaults = graph.tool_defaults.clone();
        let bookmarks = graph.bookmarks;
        let expanded_trunks = graph.expanded_trunks;
        let layout_constraints = graph.layout_constraints;
        let presentation_frames = graph.presentation_frames;
        let components = graph.components;
        let versions = graph.versions;
        self.edit(cx, |st| {
            st.open_document(graph.nodes, graph.edges, graph.viewport);
            st.sync_boundary_collapse();
            st.paper = paper;
            st.style = style;
            st.design_system = design_system;
            st.tool_defaults = tool_defaults;
            st.bookmarks = bookmarks;
            st.set_expanded_trunks(expanded_trunks);
            st.set_layout_constraints(layout_constraints.clone());
            st.presentation_frames = presentation_frames;
            st.set_components(components);
            st.set_version_snapshots(versions);
        });
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
        self.defaults_menu_open = false;
        self.sync_active_page(cx);
        let st = self.core.state.read(cx);
        let active_graph = formats::document(st);
        if let Some(file) = file {
            self.file.saved_with_pages(
                file,
                active_graph,
                self.doc_pages.clone(),
                self.active_page_id.clone(),
            );
        } else {
            self.file.reset_untitled(
                active_graph,
                self.doc_pages.clone(),
                self.active_page_id.clone(),
            );
        }
        self.pending_source = Some(formats::source(st, false));
    }

    pub(super) fn switch_document(
        &mut self,
        destination: Destination,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file.saving.is_some() || !self.core.state.read(cx).interactive {
            return;
        }
        self.discard_history_scrub(cx);
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.commit_label(cx);
        self.refresh_dirty(cx);
        let proceed = move |s: &mut Self, cx: &mut Context<Self>| match destination {
            Destination::Picker => s.open(files::Source::Drawing, cx),
            Destination::Recent(path) => s.open(files::Source::Recent(path), cx),
            Destination::New => {
                s.empty_sketch = s.sketch_on(cx);
                s.start_document(
                    None,
                    document::Document::new(vec![], vec![], Default::default()),
                    Library::new(),
                    Vec::new(),
                    formats::DEFAULT_PAGE_ID.to_owned(),
                    cx,
                );
            }
        };
        if !self.file.dirty {
            return proceed(self, cx);
        }
        let answer = w.prompt(
            PromptLevel::Warning,
            &format!("Discard changes to “{}”?", self.file.name()),
            Some("Cancel and save the drawing first to keep your edits."),
            &["Cancel", "Discard changes"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(1) {
                _ = this.update(cx, proceed);
            }
        })
        .detach();
    }
}
