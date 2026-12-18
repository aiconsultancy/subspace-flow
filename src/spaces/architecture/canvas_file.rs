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

pub(super) fn data_directory() -> Result<PathBuf, String> {
    #[cfg(feature = "capture")]
    if let Some(out) = std::env::var_os("SUBSPACE_CAPTURE_DIR") {
        return Ok(PathBuf::from(out));
    }
    dirs::data_local_dir()
        .map(|root| root.join("subspace-diagrams"))
        .ok_or_else(|| "No local data directory.".into())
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
        let Opened::Json(_, _, opened) = open_path(&path, false).unwrap() else {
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
}

#[derive(Debug, Clone)]
pub(super) struct File {
    pub path: PathBuf,
    pub revision: String,
}

#[derive(Default)]
pub(super) struct Session {
    current: Option<File>,
    saved_nodes: Vec<FlowNode>,
    saved_edges: Vec<FlowEdge>,
    saved_paper: gpui_flow::Paper,
    saved_bookmarks: Vec<gpui_flow::ViewportBookmark>,
    saved_expanded_trunks: Vec<String>,
    saved_layout_constraints: Vec<gpui_flow::LayoutConstraint>,
    pub(super) dirty: bool,
    pub(super) recovered: bool,
    saving: Option<u64>,
    pub error: Option<SharedString>,
    pub save_failed: bool,
}

impl Session {
    pub(super) fn current_path(&self) -> Option<&Path> {
        self.current.as_ref().map(|file| file.path.as_path())
    }

    pub(super) fn untitled(&self) -> bool {
        self.current.is_none() && self.saving.is_none()
    }

    pub(super) fn refresh(&mut self, state: &FlowState) {
        self.refresh_with_nodes(state, None);
    }

    pub(super) fn refresh_with_nodes(
        &mut self,
        state: &FlowState,
        preview_baseline: Option<&[gpui_flow::FlowNode]>,
    ) {
        let nodes = preview_baseline.unwrap_or(&state.nodes);
        // Selection, layout measurements and camera navigation are transient
        // and do not constitute a drawing edit. Layer order is explicit state.
        self.dirty = self.recovered
            || self.saved_paper != state.paper
            || self.saved_bookmarks != state.bookmarks
            || self.saved_expanded_trunks != state.expanded_trunks
            || self.saved_layout_constraints != state.layout_constraints
            || self.saved_nodes.len() != nodes.len()
            || self.saved_edges.len() != state.edges.len()
            || self.saved_nodes.iter_mut().zip(nodes).any(|(old, n)| {
                old.selected = n.selected;
                old.dragging = n.dragging;
                // JSON materialises measured sizes as explicit dimensions.
                if old.dimensions() != n.dimensions() {
                    return true;
                }
                old.width = n.width;
                old.height = n.height;
                old.measured_width = n.measured_width;
                old.measured_height = n.measured_height;
                old != n
            })
            || self
                .saved_edges
                .iter_mut()
                .zip(&state.edges)
                .any(|(old, e)| {
                    old.selected = e.selected;
                    old != e
                });
    }

    pub(super) fn is_dirty_with_nodes(
        &mut self,
        state: &FlowState,
        preview_baseline: Option<&[gpui_flow::FlowNode]>,
    ) -> bool {
        self.refresh_with_nodes(state, preview_baseline);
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

    fn saved(&mut self, file: File, graph: document::Document) {
        self.current = Some(file);
        self.recovered = false;
        self.saved_nodes = graph.nodes;
        self.saved_edges = graph.edges;
        self.saved_paper = graph.paper.unwrap_or_default();
        self.saved_bookmarks = graph.bookmarks;
        self.saved_expanded_trunks = graph.expanded_trunks;
        self.saved_layout_constraints = graph.layout_constraints;
        self.dirty = false;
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

    pub(super) fn save_drawing(&mut self, save_as: bool, cx: &mut Context<Self>) {
        if self.file.saving.is_some() {
            return;
        }
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.commit_label(cx);
        let state = self.core.state.read(cx);
        if state.drag_state.is_some()
            || state.resize_state.is_some()
            || state.waypoint_drag.is_some()
        {
            return;
        }
        let drawing = formats::Drawing::snapshot(state, &self.library.borrow());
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
                    Ok::<_, String>(Some((file, drawing.graph)))
                })
                .await;
            _ = this.update(cx, |s, cx| {
                if s.file.saving != Some(ticket) {
                    return;
                }
                s.file.saving = None;
                match result {
                    Ok(Some((file, graph))) => {
                        s.update_recent(recent::Change::Remember(file.path.clone()), cx);
                        s.file.saved(file, graph);
                        s.file.refresh(s.core.state.read(cx));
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
        cx: &mut Context<Self>,
    ) {
        self.discard_layout_preview(cx);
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
        self.clear_find_state(cx);
        self.clear_layers_state(cx);
        self.library.borrow_mut().extend(assets);
        self.filter(cx);
        self.file = Session::default();
        let paper = graph.paper.unwrap_or_default();
        let bookmarks = graph.bookmarks;
        let expanded_trunks = graph.expanded_trunks;
        let layout_constraints = graph.layout_constraints;
        self.edit(cx, |st| {
            st.open_document(graph.nodes, graph.edges, graph.viewport);
            st.sync_boundary_collapse();
            st.paper = paper;
            st.bookmarks = bookmarks;
            st.set_expanded_trunks(expanded_trunks);
            st.set_layout_constraints(layout_constraints.clone());
        });
        let st = self.core.state.read(cx);
        let saved_trunks = st.expanded_trunks.clone();
        let saved_constraints = st.layout_constraints.clone();
        if let Some(file) = file {
            self.file.saved(
                file,
                document::Document::new(st.nodes.clone(), st.edges.clone(), st.viewport)
                    .with_paper(st.paper)
                    .with_bookmarks(st.bookmarks.clone())
                    .with_expanded_trunks(saved_trunks)
                    .with_layout_constraints(saved_constraints),
            );
        } else {
            self.file.saved_expanded_trunks = saved_trunks;
            self.file.saved_layout_constraints = saved_constraints;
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
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.commit_label(cx);
        self.file.refresh(self.core.state.read(cx));
        let proceed = move |s: &mut Self, cx: &mut Context<Self>| match destination {
            Destination::Picker => s.open(files::Source::Drawing, cx),
            Destination::Recent(path) => s.open(files::Source::Recent(path), cx),
            Destination::New => {
                s.empty_sketch = s.sketch_on(cx);
                s.start_document(
                    None,
                    document::Document::new(vec![], vec![], Default::default()),
                    Library::new(),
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
