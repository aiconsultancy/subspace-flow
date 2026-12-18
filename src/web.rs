//! Loopback HTTP transport for a single document chosen by the operator.
pub(crate) mod scene;

use crate::diagram::{Board, Diagram, Layout, lock};
use crate::spaces::architecture::defaults_store;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response,
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    path::PathBuf,
    process::ExitCode,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn launch() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(2);
    let usage = "Usage: web <architecture|builder|mindmap> <drawing.json> [port]";
    let board: Board =
        serde_json::from_value(json!(args.next().ok_or(usage)?.to_str())).map_err(|_| usage)?;
    let path = PathBuf::from(args.next().ok_or(usage)?);
    let port = match args.next() {
        Some(p) => p.to_str().ok_or(usage)?.parse::<u16>()?,
        None => 7332,
    };
    if args.next().is_some()
        || path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("json"))
    {
        return Err(usage.into());
    }
    Diagram::load(board, &path)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
            let host = listener.local_addr()?.to_string();
            let history = Arc::new(Mutex::new(EdgeHistory::default()));
            println!("http://{host}/");
            loop {
                let (stream, _) = listener.accept().await?;
                let config = Server {
                    host: host.clone(),
                    board,
                    path: path.clone(),
                    history: history.clone(),
                    workspace_defaults_path: defaults_store::default_path(),
                };
                let service = service_fn(move |req| config.clone().respond(req));
                tokio::spawn(async move {
                    let conn =
                        http1::Builder::new().serve_connection(TokioIo::new(stream), service);
                    let _ = tokio::time::timeout(Duration::from_secs(60), conn).await;
                });
            }
        })
}

#[derive(Clone)]
struct Server {
    host: String,
    board: Board,
    path: PathBuf,
    history: Arc<Mutex<EdgeHistory>>,
    workspace_defaults_path: Option<PathBuf>,
}

// Undo can restore only connectors and nodes removed from this document by this server.
// Keep the original Rust values rather than trusting client-supplied data.
#[derive(Default)]
struct EdgeHistory {
    revision: String,
    removed: HashMap<String, gpui_flow::FlowEdge>,
    removed_nodes: HashMap<String, gpui_flow::FlowNode>,
}
type Reply = Response<Full<Bytes>>;
fn reply(status: u16, mime: &str, body: impl Into<Bytes>) -> Reply {
    Response::builder().status(status).header("Content-Type",mime)
        .header("Cache-Control","no-store")
        .header("X-Content-Type-Options","nosniff")
        .header("Content-Security-Policy","default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src data:; frame-ancestors 'none'; base-uri 'none'")
        .body(Full::new(body.into())).expect("fixed response headers")
}
fn json_reply(status: u16, value: Value) -> Reply {
    reply(status, "application/json", value.to_string())
}
fn error(status: u16, message: &str) -> Reply {
    json_reply(status, json!({"error":message}))
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Server {
    async fn respond(self, req: Request<Incoming>) -> Result<Reply, Infallible> {
        let headers = req.headers();
        if headers.get("host").and_then(|v| v.to_str().ok()) != Some(&self.host)
            || headers
                .get("origin")
                .is_some_and(|v| v != format!("http://{}", self.host).as_str())
            || headers
                .get("sec-fetch-site")
                .is_some_and(|v| v != "same-origin" && v != "none")
        {
            return Ok(error(403, "Use the printed localhost URL"));
        }
        let response = match (req.method(), req.uri().path()) {
            (&Method::GET, "/") => reply(
                200,
                "text/html; charset=utf-8",
                include_str!("../web/index.html"),
            ),
            (&Method::GET, "/style.css") => {
                reply(200, "text/css", include_str!("../web/style.css"))
            }
            (&Method::GET, "/view.js") => {
                reply(200, "text/javascript", include_str!("../web/view.js"))
            }
            (&Method::GET, "/api/diagram") => self.document(Operation::Describe).await,
            (&Method::GET, "/api/scene") => self.document(Operation::Scene).await,
            (&Method::POST, "/api/preview") | (&Method::PATCH, "/api/diagram") => {
                let save = req.method() == Method::PATCH;
                if headers
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.split(';').next())
                    != Some("application/json")
                {
                    return Ok(error(415, "Send application/json"));
                }
                let Ok(body) = Limited::new(req.into_body(), 1024 * 1024).collect().await else {
                    return Ok(error(413, "Layout exceeds 1 MiB"));
                };
                let Ok(layout) = serde_json::from_slice::<Layout>(&body.to_bytes()) else {
                    return Ok(error(400, "Expected revision and positions keyed by ID"));
                };
                if layout
                    .tool_defaults
                    .as_ref()
                    .is_some_and(|defaults| !defaults.is_valid())
                {
                    return Ok(error(400, "Invalid tool defaults"));
                }
                if layout.has_invalid_stroke_pressures() {
                    return Ok(error(400, "Invalid stroke pressures"));
                }
                if save && layout.generate_presentation == Some(true) {
                    return Ok(error(400, "Generate presentation is a preview-only probe"));
                }
                if save && layout.history_preview.is_some() {
                    return Ok(error(400, "History preview is a preview-only probe"));
                }
                if save && layout.arrange_preview.is_some() {
                    return Ok(error(400, "Arrange preview is a preview-only probe"));
                }
                if save && layout.gesture_preview.is_some() {
                    return Ok(error(400, "Gesture preview is a preview-only probe"));
                }
                if !save && layout.history_action.is_some() {
                    return Ok(error(400, "History actions require saving"));
                }
                self.document(if save {
                    Operation::Save(layout)
                } else {
                    Operation::Preview(layout)
                })
                .await
            }
            (&Method::PUT, "/api/workspace-defaults") => {
                if self.board != Board::Architecture {
                    return Ok(error(400, "Workspace defaults require a Draw document"));
                }
                if headers
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.split(';').next())
                    != Some("application/json")
                {
                    return Ok(error(415, "Send application/json"));
                }
                let Ok(body) = Limited::new(req.into_body(), 64 * 1024).collect().await else {
                    return Ok(error(413, "Workspace defaults exceed 64 KiB"));
                };
                let Ok(defaults) =
                    serde_json::from_slice::<gpui_flow::ToolDefaults>(&body.to_bytes())
                else {
                    return Ok(error(400, "Expected tool defaults JSON"));
                };
                if !defaults.is_valid() {
                    return Ok(error(400, "Invalid tool defaults"));
                }
                let Some(defaults_path) = self.workspace_defaults_path.clone() else {
                    return Ok(error(500, "Workspace defaults storage unavailable"));
                };
                let save = tokio::task::spawn_blocking({
                    let defaults = defaults.clone();
                    move || defaults_store::save(&defaults_path, &defaults)
                })
                .await;
                match save {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => {
                        return Ok(error(
                            500,
                            &format!("Could not save workspace defaults: {err}"),
                        ));
                    }
                    Err(_) => return Ok(error(500, "Could not save workspace defaults")),
                }
                let path = self.path.clone();
                let board = self.board;
                let loaded = tokio::task::spawn_blocking(move || Diagram::load(board, &path)).await;
                let diagram = match loaded {
                    Ok(Ok(diagram)) => diagram,
                    Ok(Err(err)) => return Ok(error(422, &err)),
                    Err(_) => return Ok(error(500, "Could not process diagram")),
                };
                let resolved =
                    gpui_flow::ToolDefaults::resolve(&defaults, &diagram.state.tool_defaults);
                json_reply(
                    200,
                    json!({"workspaceDefaults": defaults, "resolvedDefaults": resolved}),
                )
            }
            _ => error(404, "Unknown route"),
        };
        Ok(response)
    }

    async fn document(self, op: Operation) -> Reply {
        match tokio::task::spawn_blocking(move || self.apply(op)).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(e)) => error(422, &e),
            Err(_) => error(500, "Could not process diagram"),
        }
    }
    fn apply(self, op: Operation) -> Result<Reply, String> {
        let save = matches!(op, Operation::Save(_));
        let _guard = save.then(|| lock(&self.path)).transpose()?;
        let mut diagram = Diagram::load(self.board, &self.path)?;
        let workspace_defaults = self
            .workspace_defaults_path
            .as_deref()
            .map(defaults_store::load)
            .unwrap_or_default();
        let name = self.path.file_stem().unwrap_or_default().to_string_lossy();
        let mut layout = match op {
            Operation::Describe => return Ok(json_reply(200, diagram.describe(&name))),
            Operation::Scene => {
                return Ok(json_reply(
                    200,
                    scene::describe_with_workspace(&diagram, &name, &workspace_defaults),
                ));
            }
            Operation::Save(layout) | Operation::Preview(layout) => layout,
        };
        if diagram.revision != layout.revision {
            return Ok(error(409, "This file changed. Reload before editing."));
        }
        if !save && layout.page_action.is_some() {
            return Err("Page actions require saving".into());
        }
        if !save && layout.history_action.is_some() {
            return Err("History actions require saving".into());
        }
        let insert = layout.insert.take();
        let erase = layout.erase.clone();
        let probes = usize::from(insert.is_some())
            + usize::from(erase.is_some())
            + usize::from(layout.recognize.is_some())
            + usize::from(layout.probe.is_some())
            + usize::from(layout.pick_edge.is_some())
            + usize::from(layout.drag_label.is_some())
            + usize::from(layout.layout_preview.is_some())
            + usize::from(layout.arrange_preview.is_some())
            + usize::from(layout.gesture_preview.is_some())
            + usize::from(layout.history_preview.is_some())
            + usize::from(layout.generate_presentation == Some(true));
        if probes > 1
            || (save && probes != 0)
            || ((insert.is_some()
                || layout.recognize.is_some()
                || erase.is_some()
                || layout.drag_label.is_some()
                || layout.generate_presentation == Some(true))
                && self.board != Board::Architecture)
        {
            return Err("Use one compatible probe per preview request".into());
        }
        if let Some(pencil) = layout.recognize.take() {
            return Ok(json_reply(200, pencil.preview()?));
        }
        let probe = layout.probe.clone();
        let pick = layout.pick_edge;
        let focus = layout.focus_edge.clone();
        let drag = layout.drag_label.clone();
        let removed: Vec<_> = diagram
            .state
            .edges
            .iter()
            .filter(|e| save && layout.remove_edges.contains(e.id.as_ref()))
            .cloned()
            .collect();
        let removed_nodes: Vec<_> = diagram
            .state
            .nodes
            .iter()
            .filter(|n| save && layout.remove_nodes.contains(n.id.as_ref()))
            .cloned()
            .collect();
        let mut restored_node_ids = HashSet::new();
        if !layout.restore_nodes.is_empty() {
            if self.board != Board::Architecture {
                return Err("Node restore requires a Draw document".into());
            }
            let history = self
                .history
                .lock()
                .map_err(|_| "Connector history unavailable")?;
            let mut ordered = Vec::with_capacity(layout.restore_nodes.len());
            for (id, &index) in &layout.restore_nodes {
                if history.revision != diagram.revision
                    || layout.remove_nodes.contains(id)
                    || diagram.state.nodes.iter().any(|n| n.id.as_ref() == id)
                    || diagram.state.edges.iter().any(|e| e.id.as_ref() == id)
                {
                    return Err("Invalid node restore".into());
                }
                let node = history
                    .removed_nodes
                    .get(id)
                    .ok_or("Unknown removed node")?
                    .clone();
                ordered.push((index, node));
            }
            if diagram.state.nodes.len() + ordered.len() > 2000 {
                return Err("Expected a Draw document with at most 2,000 nodes".into());
            }
            ordered.sort_by_key(|(index, _)| *index);
            let mut previous = None;
            for (index, node) in ordered {
                if previous == Some(index) {
                    return Err("Invalid node restore order".into());
                }
                previous = Some(index);
                restored_node_ids.insert(node.id.to_string());
                let insert_at = index.min(diagram.state.nodes.len());
                diagram.state.nodes.insert(insert_at, node);
            }
            diagram.state.rebuild_lookup();
        }
        if !layout.restore_edges.is_empty() {
            let history = self
                .history
                .lock()
                .map_err(|_| "Connector history unavailable")?;
            for id in layout.restore_edges.keys() {
                if history.revision != diagram.revision
                    || layout.remove_edges.contains(id)
                    || diagram.state.edges.iter().any(|e| e.id.as_ref() == id)
                {
                    return Err("Invalid connector restore".into());
                }
                diagram.state.edges.push(
                    history
                        .removed
                        .get(id)
                        .ok_or("Unknown removed connector")?
                        .clone(),
                );
            }
        }
        let has_components = layout.components.is_some() || !layout.component_bindings.is_empty();
        let design_system_changed = layout.design_system.is_some();
        let has_semantic_roles = !layout.semantic_roles.is_empty();
        let semantic_role_ids: Vec<String> = layout.semantic_roles.keys().cloned().collect();
        let bound_node_ids: Vec<String> = layout.component_bindings.keys().cloned().collect();
        let component_edit = has_components || layout.edits_component_node(&diagram.state);
        let previous_instance_ids: Vec<String> = diagram
            .state
            .nodes
            .iter()
            .filter(|node| node.component_id.is_some() || !node.component_overrides.is_empty())
            .map(|node| node.id.to_string())
            .collect();
        let has_visibility = !layout.collapsed.is_empty()
            || !layout.user_hidden.is_empty()
            || !layout.locked.is_empty()
            || !layout.z_indices.is_empty()
            || !layout.parents.is_empty()
            || !layout.pinned.is_empty()
            || !layout.frames.is_empty()
            || !layout.text_styles.is_empty()
            || !layout.reflow_frames.is_empty()
            || !layout.ports.is_empty()
            || !layout.link_pages.is_empty()
            || layout.layout_constraints.is_some()
            || has_components
            || component_edit
            || design_system_changed
            || has_semantic_roles
            || !restored_node_ids.is_empty();
        let page_action = layout.page_action.take();
        let layout_preview = layout.layout_preview.take();
        let arrange_preview = layout.arrange_preview.take();
        let gesture_preview = layout.gesture_preview.take();
        let history_preview = layout.history_preview.take();
        let history_action = layout.history_action.take();
        let generate_presentation = layout.generate_presentation.take() == Some(true);
        let style_requested = layout.style.is_some();
        let has_layout_edits = layout.has_edits();
        let preview_only = (layout_preview.is_some()
            || arrange_preview.is_some()
            || gesture_preview.is_some()
            || history_preview.is_some())
            && !has_layout_edits;
        let mut painted = if preview_only
            || ((page_action.is_some() || generate_presentation || history_action.is_some())
                && !has_layout_edits)
        {
            Vec::new()
        } else {
            diagram.apply_layout(layout)?
        };
        if !restored_node_ids.is_empty() {
            for (index, node) in diagram.state.nodes.iter().enumerate() {
                if restored_node_ids.contains(node.id.as_ref()) {
                    painted.push(index);
                }
            }
            painted.sort_unstable();
            painted.dedup();
        }
        if component_edit {
            let mut ids: HashSet<String> = bound_node_ids.into_iter().collect();
            ids.extend(previous_instance_ids);
            for node in &diagram.state.nodes {
                if node.component_id.is_some() || !node.component_overrides.is_empty() {
                    ids.insert(node.id.to_string());
                }
            }
            for (index, node) in diagram.state.nodes.iter().enumerate() {
                if ids.contains(node.id.as_ref()) {
                    painted.push(index);
                }
            }
            painted.sort_unstable();
            painted.dedup();
        }
        let mut page_action_result: Option<(bool, Option<String>)> = None;
        if let Some(action) = page_action {
            let (switched, created) = diagram.apply_page_action(action)?;
            if switched {
                painted.clear();
            }
            page_action_result = Some((switched, created));
        }
        let page_switched = page_action_result
            .as_ref()
            .is_some_and(|(switched, _)| *switched);
        if (style_requested || design_system_changed) && !page_switched {
            painted = (0..diagram.state.nodes.len()).collect();
        }
        if has_semantic_roles && !page_switched {
            for id in &semantic_role_ids {
                if let Some(index) = diagram
                    .state
                    .nodes
                    .iter()
                    .position(|node| node.id.as_ref() == id.as_str())
                {
                    painted.push(index);
                }
            }
            painted.sort_unstable();
            painted.dedup();
        }
        if let Some(probe) = history_preview {
            let preview = diagram.preview_history(&probe, &name)?;
            return Ok(json_reply(
                200,
                json!({"revision": diagram.revision, "historyPreview": preview}),
            ));
        }
        if let Some(action) = history_action {
            let result = diagram.apply_history_action(action)?;
            let revision = {
                let mut history = self
                    .history
                    .lock()
                    .map_err(|_| "Connector history unavailable")?;
                let revision = diagram.save(&self.path)?;
                if history.revision != diagram.revision {
                    history.removed.clear();
                    history.removed_nodes.clear();
                }
                diagram.revision = revision.clone();
                history.revision = revision.clone();
                if result.scene_changed {
                    history.removed.clear();
                    history.removed_nodes.clear();
                }
                revision
            };
            let scene_changed = result.scene_changed || has_layout_edits;
            let mut response = json!({
                "revision": revision,
                "versions": scene::versions_json(&diagram),
                "createdSnapshotId": result.created_snapshot_id,
                "recoveredNodes": result.recovered_nodes,
                "recoveredEdges": result.recovered_edges,
                "previousSnapshot": result.previous_snapshot,
            });
            if scene_changed {
                response["scene"] =
                    scene::describe_with_workspace(&diagram, &name, &workspace_defaults);
            }
            return Ok(json_reply(200, response));
        }
        let mut arrange_preview_response = None;
        if let Some(probe) = arrange_preview {
            arrange_preview_response = Some(diagram.preview_arrange(&probe)?);
        }
        let mut gesture_preview_response = None;
        if let Some(probe) = gesture_preview {
            gesture_preview_response = Some(diagram.preview_gesture(&probe)?);
        }
        let mut layout_preview_response = None;
        if let Some(probe) = layout_preview {
            let (preview_painted, preview_json) = diagram.preview_layout(probe)?;
            painted.extend(preview_painted);
            painted.sort_unstable();
            painted.dedup();
            layout_preview_response = Some(preview_json);
        }
        let generated_presentation =
            generate_presentation.then(|| diagram.state.build_default_presentation_frames());
        if let Some(erase) = erase {
            let mut cuts = serde_json::Map::new();
            let sweep = erase.preview(&diagram.state)?;
            for (id, parts) in sweep.cuts {
                cuts.insert(
                    id,
                    Value::Array(
                        parts
                            .iter()
                            .map(|n| scene::ink_piece(&diagram, n))
                            .collect(),
                    ),
                );
            }
            let highlight = (!sweep.links.is_empty()).then(|| {
                for edge in &mut diagram.state.edges {
                    if sweep.links.contains(&edge.id) {
                        edge.color = Some(0xb72740);
                        edge.stroke_width = Some(edge.stroke_width.unwrap_or(2.) + 2.);
                    }
                }
                scene::connections(&diagram)
            });
            return Ok(json_reply(
                200,
                json!({"cuts":cuts,"links":sweep.links,"highlight":highlight}),
            ));
        }
        if let Some(pick) = pick {
            let hit = diagram.pick_edge(pick)?;
            let edge = hit["id"]
                .as_str()
                .and_then(|id| scene::highlight(&mut diagram, id));
            return Ok(json_reply(
                200,
                json!({"edge":edge,"labelTarget":hit.get("labelTarget").cloned().unwrap_or(Value::Null)}),
            ));
        }
        let label_drag = match drag {
            Some(drag_probe) => Some(diagram.preview_label_drag(drag_probe)?),
            None => None,
        };
        let arrow = probe.map(|p| diagram.preview_arrow(p)).transpose()?;
        let revision = if save {
            if diagram.board == Board::Architecture
                && has_layout_edits
                && !diagram.state.version_snapshots.is_empty()
            {
                diagram.state.record_save_snapshot("Saved", unix_now_secs());
            }
            let mut history = self
                .history
                .lock()
                .map_err(|_| "Connector history unavailable")?;
            let revision = diagram.save(&self.path)?;
            if history.revision != diagram.revision {
                history.removed.clear();
                history.removed_nodes.clear();
            }
            diagram.revision = revision.clone();
            history.revision = revision.clone();
            let switched = page_action_result
                .as_ref()
                .is_some_and(|(switched, _)| *switched);
            if switched {
                history.removed.clear();
                history.removed_nodes.clear();
            } else {
                for edge in &diagram.state.edges {
                    history.removed.remove(edge.id.as_ref());
                }
                for edge in removed {
                    history.removed.insert(edge.id.to_string(), edge);
                }
                for node in &diagram.state.nodes {
                    history.removed_nodes.remove(node.id.as_ref());
                }
                for node in removed_nodes {
                    history.removed_nodes.insert(node.id.to_string(), node);
                }
            }
            revision
        } else {
            diagram.revision.clone()
        };
        let mut bounds = serde_json::Map::new();
        for &index in &painted {
            let n = &diagram.state.nodes[index];
            let (width, height) = n.dimensions();
            bounds.insert(
                n.id.to_string(),
                json!({"x":n.position.x,"y":n.position.y,"width":width,"height":height}),
            );
        }
        let split = insert.and_then(|p| p.preview(&mut diagram.state));
        let connections = scene::connections(&diagram);
        let trunks = scene::trunks(&diagram);
        let highlight_id = label_drag
            .as_ref()
            .and_then(|value| value["edge"].as_str())
            .map(str::to_owned)
            .or(focus);
        let highlight = highlight_id
            .as_deref()
            .and_then(|id| scene::highlight(&mut diagram, id));
        let mut response = json!({"revision":revision,"arrow":arrow,"split":split,"connections":connections,"trunks":trunks,"highlight":highlight,"symbols":scene::symbols(&diagram,&painted),"bounds":bounds,"layout_constraints":diagram.state.layout_constraints,"presentation_frames":diagram.state.presentation_frames});
        if has_components {
            response["components"] = json!(diagram.state.components);
        }
        if style_requested {
            response["style"] = json!(diagram.state.active_visual_style().id());
            response["shapes"] = scene::shape_templates(&diagram);
        }
        if design_system_changed {
            response["designSystem"] = json!(diagram.state.design_system);
            if !page_switched {
                response["shapes"] = scene::shape_templates(&diagram);
            }
        }
        if let Some(label_drag) = label_drag {
            response["labelDrag"] = label_drag;
        }
        if let Some(arrange_preview) = arrange_preview_response {
            response["arrangePreview"] = arrange_preview;
        }
        if let Some(gesture_preview) = gesture_preview_response {
            response["gesturePreview"] = gesture_preview;
        }
        if let Some(layout_preview) = layout_preview_response {
            response["layoutPreview"] = layout_preview;
        }
        if let Some(generated) = generated_presentation {
            response["generatedPresentation"] = json!(generated);
        }
        if has_visibility {
            response["visibility"] = scene::visibility(&diagram);
        }
        if let Some((switched, created)) = page_action_result {
            response["pages"] = scene::pages_json(&diagram);
            response["activePage"] = json!(diagram.active_page);
            if let Some(id) = created {
                response["createdPageId"] = json!(id);
            }
            if switched {
                response["scene"] =
                    scene::describe_with_workspace(&diagram, &name, &workspace_defaults);
            }
        }
        if save && diagram.board == Board::Architecture {
            response["toolDefaults"] = json!(diagram.state.tool_defaults);
            response["resolvedDefaults"] = json!(gpui_flow::ToolDefaults::resolve(
                &workspace_defaults,
                &diagram.state.tool_defaults
            ));
            response["versions"] = scene::versions_json(&diagram);
        }
        Ok(json_reply(200, response))
    }
}

enum Operation {
    Describe,
    Scene,
    Save(Layout),
    Preview(Layout),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::architecture::{
        formats::{self, Drawing, DrawingPage, card},
        stencils::Library,
    };
    use gpui_flow::{FlowEdge, FlowPoint, FlowState, MarkerType};

    #[test]
    fn saved_sweep_restores_exact_edges_in_order_only_in_the_current_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("draw.json");
        let nodes = ["a", "b", "c"].map(|id| card(id, id, "rectangle")).to_vec();
        let mut first = FlowEdge::new("native", "a", "b")
            .label("Paid")
            .color(0x247399)
            .marker_start(MarkerType::Diamond)
            .marker_end(MarkerType::None);
        first.waypoints = vec![FlowPoint::new(132., 67.)];
        first.dashed = true;
        let mut protected = FlowEdge::new("fixed", "b", "c");
        protected.deletable = false;
        let edges = vec![first, protected, FlowEdge::new("arrow-last", "c", "a")];
        let state = FlowState::new(nodes, edges.clone());
        std::fs::write(
            &path,
            Drawing::snapshot(&state, &Library::new()).encode().unwrap(),
        )
        .unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            body["positions"] = json!({});
            serde_json::from_value(body).unwrap()
        };
        let save = |body| server.clone().apply(Operation::Save(edit(body)));
        assert!(save(json!({"remove_edges":["native","fixed"]})).is_err());
        assert_eq!(load().state.edges, edges);
        save(json!({"remove_edges":["native","arrow-last"]})).unwrap();
        let restore = json!({"restore_edges":{"native":0,"arrow-last":2}});
        assert!(save(json!({"restore_edges":{"unknown":0}})).is_err());
        assert!(save(json!({"restore_edges":{"native":1,"arrow-last":1}})).is_err());
        server
            .clone()
            .apply(Operation::Preview(edit(restore.clone())))
            .unwrap();
        assert_eq!(load().state.edges, edges[1..2]);
        save(json!({"labels":{"a":{"text":"Changed"}}})).unwrap();
        save(restore.clone()).unwrap();
        assert_eq!(load().state.edges, edges);
        save(json!({"remove_edges":["native","arrow-last"]})).unwrap();
        let mut external = load();
        external.state.nodes[0].label = "External".into();
        external.save(&path).unwrap();
        assert!(save(restore).is_err());
        assert_eq!(load().state.edges, edges[1..2]);
    }

    #[test]
    fn layout_preview_is_rejected_on_save_and_scene_lists_all_presets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout-presets.json");
        let mut group = card("group", "Storefront", "Boundary").size(160., 100.);
        group.position = FlowPoint::new(0., 0.);
        let mut a = card("a", "Web app", "rectangle");
        a.parent_id = Some("group".into());
        let mut b = card("b", "Orders API", "rectangle");
        b.parent_id = Some("group".into());
        b.position = FlowPoint::new(360., 220.);
        let state = FlowState::new(vec![group, a, b], vec![]);
        let bytes = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let diagram = Diagram::load(Board::Architecture, &path).unwrap();
        let layout: Layout = serde_json::from_value(json!({
            "revision": diagram.revision,
            "positions": {},
            "layout_preview": {"preset": "radial"},
        }))
        .unwrap();
        let error = server.clone().apply(Operation::Save(layout)).unwrap_err();
        assert!(error.contains("Use one compatible probe"));
        assert_eq!(std::fs::read(&path).unwrap(), bytes.as_bytes());

        let preview: Layout = serde_json::from_value(json!({
            "revision": diagram.revision,
            "positions": {},
            "layout_preview": {"preset": "radial"},
        }))
        .unwrap();
        let reply = server.clone().apply(Operation::Preview(preview)).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let body = runtime.block_on(async {
            http_body_util::BodyExt::collect(reply.into_body())
                .await
                .unwrap()
                .to_bytes()
        });
        let response: Value = serde_json::from_slice(&body).unwrap();
        let layout_preview = &response["layoutPreview"];
        assert_eq!(layout_preview["preset"], json!("radial"));
        assert!(layout_preview["positions"].is_object());
        let group_size = layout_preview["sizes"]["group"].as_array().unwrap();
        assert_eq!(group_size.len(), 2);
        assert_eq!(response["bounds"]["group"]["width"], group_size[0]);
        assert_eq!(response["bounds"]["group"]["height"], group_size[1]);
        let width = group_size[0].as_f64().unwrap() as f32;
        let height = group_size[1].as_f64().unwrap() as f32;
        assert!(
            response["symbols"]["group"]
                .as_str()
                .unwrap()
                .contains(&format!("{width} {height}"))
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes.as_bytes());

        let scene = crate::web::scene::describe(&diagram, "draw");
        let presets = scene["layoutPresets"].as_array().unwrap();
        assert_eq!(presets.len(), 7);
        let ids: Vec<_> = presets
            .iter()
            .map(|preset| preset["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                "hierarchical",
                "horizontal",
                "radial",
                "grid",
                "swimlane",
                "dependency",
                "organic"
            ]
        );
        for preset in presets {
            assert!(preset["label"].as_str().is_some());
            assert!(preset["summary"].as_str().is_some());
        }
    }

    fn reply_json(reply: Reply) -> Value {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let body = runtime.block_on(async {
            http_body_util::BodyExt::collect(reply.into_body())
                .await
                .unwrap()
                .to_bytes()
        });
        serde_json::from_slice(&body).unwrap()
    }

    #[test]
    fn api_scene_exposes_radial_context_menu_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("radial-scene.json");
        let state = FlowState::new(vec![], vec![]);
        std::fs::write(
            &path,
            Drawing::snapshot(&state, &Library::new()).encode().unwrap(),
        )
        .unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path,
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let scene = reply_json(server.apply(Operation::Scene).unwrap());
        let radial = &scene["radial"];
        assert_eq!(radial["deadZonePx"], json!(24.0));
        assert_eq!(radial["radiusPx"], json!(88.0));
        assert_eq!(radial["shortcut"], json!("Shift+R"));
        let contexts = radial["contexts"].as_object().unwrap();
        for context in ["canvas", "node", "multi", "edge"] {
            assert!(
                contexts
                    .get(context)
                    .and_then(Value::as_array)
                    .is_some_and(|items| !items.is_empty()),
                "missing radial context {context}"
            );
        }
        assert_eq!(contexts["canvas"][0]["dir"], json!("north"));
        assert_eq!(contexts["canvas"][0]["digit"], json!("1"));
        assert_eq!(contexts["canvas"][0]["id"], json!("add-rectangle"));
    }

    #[test]
    fn linked_pages_page_actions_and_scene_contract_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pages-web.json");
        let lib = Library::new();
        let page1_state = FlowState::new(vec![card("a", "Overview", "rectangle")], vec![]);
        let page2_state = FlowState::new(vec![card("b", "Details", "diamond")], vec![]);
        let pages = vec![
            DrawingPage {
                id: formats::DEFAULT_PAGE_ID.to_owned(),
                name: formats::DEFAULT_PAGE_NAME.to_owned(),
                graph: formats::document(&page1_state),
            },
            DrawingPage {
                id: "page-2".to_owned(),
                name: "Details".to_owned(),
                graph: formats::document(&page2_state),
            },
        ];
        let saved = Drawing::snapshot_pages(&page1_state, &lib, &pages, formats::DEFAULT_PAGE_ID);
        let original = saved.encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();

        let diagram = load();
        let scene = crate::web::scene::describe(&diagram, "draw");
        assert_eq!(scene["activePage"], json!("page-1"));
        assert_eq!(scene["maxPages"], json!(gpui_flow::MAX_PAGES));
        assert_eq!(scene["pages"][0]["id"], json!("page-1"));
        assert_eq!(scene["pages"][1]["name"], json!("Details"));
        assert_eq!(scene["pages"][0]["nodeCount"], json!(1));
        assert_eq!(scene["nodes"][0]["linkPage"], Value::Null);
        assert_eq!(scene["nodes"][0]["linkEditable"], json!(true));

        let mut locked = load();
        locked.state.nodes[0].locked = true;
        let locked_scene = crate::web::scene::describe(&locked, "draw");
        assert_eq!(locked_scene["nodes"][0]["linkEditable"], json!(false));
        assert_eq!(
            crate::web::scene::visibility(&locked)["a"]["linkEditable"],
            json!(false)
        );

        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            body["positions"] = json!({});
            serde_json::from_value::<Layout>(body).unwrap()
        };

        let preview = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(
                    json!({"link_pages":{"a":"page-2"}}),
                )))
                .unwrap(),
        );
        assert_eq!(preview["visibility"]["a"]["linkPage"], json!("page-2"));
        assert_eq!(preview["visibility"]["a"]["linkEditable"], json!(true));
        assert!(
            preview["symbols"]["a"]
                .as_str()
                .unwrap()
                .contains(r#"data-link-page="page-2""#)
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let error = server
            .clone()
            .apply(Operation::Preview(edit(
                json!({"page_action":{"kind":"add","name":"Nope"}}),
            )))
            .unwrap_err();
        assert_eq!(error, "Page actions require saving");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        assert!(
            server
                .clone()
                .apply(Operation::Preview(edit(
                    json!({"link_pages":{"a":"missing"}}),
                )))
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let saved_reply = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({"link_pages":{"a":"page-2"}}))))
                .unwrap(),
        );
        assert_eq!(saved_reply["visibility"]["a"]["linkPage"], json!("page-2"));
        assert_eq!(load().state.nodes[0].link_page.as_deref(), Some("page-2"));

        let add_reply = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "page_action": {
                        "kind": "add",
                        "name": "Next step",
                        "link_node": "a",
                        "switch": true
                    }
                }))))
                .unwrap(),
        );
        assert_eq!(add_reply["pages"].as_array().unwrap().len(), 3);
        assert_eq!(add_reply["activePage"], json!("page-3"));
        assert_eq!(add_reply["createdPageId"], json!("page-3"));
        assert_eq!(add_reply["scene"]["activePage"], json!("page-3"));
        assert_eq!(add_reply["scene"]["revision"], add_reply["revision"]);
        assert_eq!(add_reply["scene"]["pages"].as_array().unwrap().len(), 3);
        assert!(add_reply["scene"]["nodes"].as_array().unwrap().is_empty());
        let reloaded = load();
        assert_eq!(reloaded.active_page, "page-3");
        let page1 = reloaded
            .pages
            .iter()
            .find(|page| page.id == "page-1")
            .unwrap();
        assert_eq!(page1.graph.nodes[0].link_page.as_deref(), Some("page-3"));
        assert!(server.history.lock().unwrap().removed.is_empty());

        let switch_reply = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "page_action": {"kind": "switch", "page_id": "page-1"}
                }))))
                .unwrap(),
        );
        assert_eq!(switch_reply["activePage"], json!("page-1"));
        assert_eq!(switch_reply["scene"]["revision"], switch_reply["revision"]);
        assert_eq!(switch_reply["scene"]["nodes"][0]["id"], json!("a"));
        assert_eq!(
            switch_reply["scene"]["nodes"][0]["linkPage"],
            json!("page-3")
        );

        let rename_reply = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "page_action": {"kind": "rename", "page_id": "page-3", "name": "Renamed"}
                }))))
                .unwrap(),
        );
        assert!(
            rename_reply["pages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|page| page["id"] == "page-3" && page["name"] == "Renamed")
        );
        assert!(rename_reply.get("scene").is_none());

        let reorder_reply = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "page_action": {"kind": "reorder", "order": ["page-1", "page-3", "page-2"]}
                }))))
                .unwrap(),
        );
        assert_eq!(reorder_reply["pages"][1]["id"], json!("page-3"));

        let delete_reply = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "page_action": {"kind": "delete", "page_id": "page-3"}
                }))))
                .unwrap(),
        );
        assert_eq!(delete_reply["pages"].as_array().unwrap().len(), 2);
        assert!(delete_reply.get("scene").is_none());
        let reloaded = load();
        assert_eq!(reloaded.pages.len(), 2);
        assert!(reloaded.state.nodes[0].link_page.is_none());
    }

    #[test]
    fn presentation_frames_and_generated_walkthrough_round_trip_over_http() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("presentation-web.json");
        let state = FlowState::new(
            vec![
                card("a", "Orders API", "rectangle"),
                card("b", "Ledger", "rectangle"),
            ],
            vec![FlowEdge::new("e", "a", "b")],
        );
        let original = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            if body.get("positions").is_none() {
                body["positions"] = json!({});
            }
            serde_json::from_value::<Layout>(body).unwrap()
        };

        let scene = reply_json(server.clone().apply(Operation::Scene).unwrap());
        assert_eq!(scene["presentation_frames"], json!([]));
        assert_eq!(
            scene["maxPresentationFrames"],
            json!(gpui_flow::MAX_PRESENTATION_FRAMES)
        );
        assert_eq!(
            scene["presentationHopDurationMs"],
            json!((gpui_flow::PRESENTATION_HOP_DURATION_SECS * 1000.0).round() as u64)
        );
        assert_eq!(
            scene["presentationLoopPauseMs"],
            json!((gpui_flow::PRESENTATION_LOOP_PAUSE_SECS * 1000.0).round() as u64)
        );

        let generated = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(
                    json!({"generate_presentation": true}),
                )))
                .unwrap(),
        );
        let slides = generated["generatedPresentation"].as_array().unwrap();
        assert!(!slides.is_empty());
        assert!(generated["presentation_frames"].is_array());
        let again = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(
                    json!({"generate_presentation": true}),
                )))
                .unwrap(),
        );
        assert_eq!(slides, again["generatedPresentation"].as_array().unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        assert_eq!(load().state.presentation_frames.len(), 0);

        let rejected = server
            .clone()
            .apply(Operation::Save(edit(
                json!({"generate_presentation": true}),
            )))
            .unwrap_err();
        assert!(rejected.contains("probe"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let frame = |id: &str, title: &str| {
            json!({
                "id": id,
                "title": title,
                "notes": "Follow the request",
                "viewport": {"x": 0.0, "y": 0.0, "zoom": 1.0},
                "target_node": "b",
                "reveal_nodes": ["a", "b"],
                "progressive": true,
                "journey_edges": ["e"]
            })
        };
        let saved = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(
                    json!({"presentation_frames": [frame("slide-1", "Request journey")]}),
                )))
                .unwrap(),
        );
        assert_eq!(saved["presentation_frames"][0]["id"], json!("slide-1"));
        assert_eq!(load().state.presentation_frames.len(), 1);
        assert_eq!(
            reply_json(server.clone().apply(Operation::Scene).unwrap())["presentation_frames"][0]["title"],
            json!("Request journey")
        );
        let preview_echo = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(json!({
                    "presentation_frames": [frame("slide-2", "Updated journey")]
                }))))
                .unwrap(),
        );
        assert_eq!(
            preview_echo["presentation_frames"][0]["id"],
            json!("slide-2")
        );
        assert_eq!(load().state.presentation_frames[0].id, "slide-1");

        let persisted = std::fs::read_to_string(&path).unwrap();
        let bad = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "positions": {"a": {"x": 50.0, "y": 0.0}},
                "presentation_frames": [{
                    "id": "slide-bad",
                    "title": "Broken",
                    "reveal_nodes": ["missing"]
                }]
            }))))
            .unwrap_err();
        assert_eq!(bad, "Presentation frame references an unknown node");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), persisted);
        let reloaded = load();
        assert_eq!(reloaded.state.presentation_frames[0].id, "slide-1");
        assert_eq!(reloaded.state.nodes[0].position.x, 0.);

        let bad_edge = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "presentation_frames": [{
                    "id": "slide-bad",
                    "title": "Broken",
                    "journey_edges": ["missing"]
                }]
            }))))
            .unwrap_err();
        assert_eq!(bad_edge, "Presentation frame references an unknown edge");
        assert_eq!(load().state.presentation_frames[0].id, "slide-1");

        let cleared = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({"presentation_frames": []}))))
                .unwrap(),
        );
        assert_eq!(cleared["presentation_frames"], json!([]));
        assert!(load().state.presentation_frames.is_empty());
    }

    #[test]
    fn typography_and_rich_labels_round_trip_over_http_and_reject_locked_nodes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("typography-web.json");
        let lib = Library::new();
        let note = card("note", "**Payments**\n`POST /orders`", "text").size(180., 44.);
        let mut locked = card("locked", "Locked", "rectangle");
        locked.position = FlowPoint::new(320., 0.);
        locked.locked = true;
        let state = FlowState::new(vec![note, locked], vec![]);
        let original = Drawing::snapshot(&state, &lib).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            if body.get("positions").is_none() {
                body["positions"] = json!({});
            }
            serde_json::from_value::<Layout>(body).unwrap()
        };

        let scene = reply_json(server.clone().apply(Operation::Scene).unwrap());
        let nodes = scene["nodes"].as_array().unwrap();
        let note_scene = nodes.iter().find(|node| node["id"] == "note").unwrap();
        assert_eq!(note_scene["textEditable"], json!(true));
        assert_eq!(note_scene["textStyle"], json!({}));
        let locked_scene = nodes.iter().find(|node| node["id"] == "locked").unwrap();
        assert_eq!(locked_scene["textEditable"], json!(false));

        let styled = json!({
            "text_styles": {
                "note": {
                    "font": "mono",
                    "size": "large",
                    "align": "left",
                    "bold": true
                }
            }
        });
        let preview = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(styled.clone())))
                .unwrap(),
        );
        assert_eq!(preview["visibility"]["note"]["textEditable"], json!(true));
        assert_eq!(
            preview["visibility"]["note"]["textStyle"]["font"],
            json!("mono")
        );
        assert!(
            preview["bounds"]["note"]["height"].as_f64().unwrap() > 44.0,
            "preview should report the grown note height"
        );
        let preview_symbol = preview["symbols"]["note"].as_str().unwrap();
        assert!(
            preview_symbol.contains(r#"font-family="JetBrains Mono, ui-monospace, monospace""#)
        );
        assert!(preview_symbol.contains(r#"text-anchor="start""#));
        assert!(preview_symbol.contains(r#"font-weight="700""#));
        assert!(preview_symbol.contains("<tspan"));
        assert_eq!(std::fs::read(&path).unwrap(), original.as_bytes());

        let saved = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(styled.clone())))
                .unwrap(),
        );
        assert_eq!(
            saved["visibility"]["note"]["textStyle"]["size"],
            json!("large")
        );
        assert!(saved["bounds"]["note"]["height"].as_f64().unwrap() > 44.0);
        assert!(
            saved["symbols"]["note"]
                .as_str()
                .unwrap()
                .contains("POST /orders</tspan>")
        );
        let reloaded = load();
        assert_eq!(
            reloaded.state.nodes[0].text_style.font,
            gpui_flow::TextFont::Mono
        );
        assert!(reloaded.state.nodes[0].dimensions().1 > 44.0);
        let scene_after = reply_json(server.clone().apply(Operation::Scene).unwrap());
        let note_after = scene_after["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "note")
            .unwrap();
        assert_eq!(
            note_after["textStyle"],
            json!({"font":"mono","size":"large","align":"left","bold":true})
        );
        assert!(note_after["symbol"].as_str().unwrap().contains("<tspan"));

        let persisted = std::fs::read_to_string(&path).unwrap();
        let rejected = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "text_styles": {
                    "note": {"font": "hand"},
                    "locked": {"bold": true}
                }
            }))))
            .unwrap_err();
        assert!(
            rejected.contains("locked") || rejected.contains("Invalid text style"),
            "unexpected error: {rejected}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), persisted);
        assert_eq!(
            load().state.nodes[0].text_style.font,
            gpui_flow::TextFont::Mono
        );
        assert!(
            server
                .clone()
                .apply(Operation::Preview(edit(json!({
                    "text_styles": {"missing": {"bold": true}}
                }))))
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), persisted);
    }

    #[test]
    fn visual_style_scene_preview_and_save_round_trip_over_http() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("style-web.json");
        let lib = Library::new();
        let mut a = card("a", "Orders", "rectangle");
        a.position = FlowPoint::new(0., 0.);
        let mut b = card("b", "Ledger", "rectangle");
        b.position = FlowPoint::new(320., 0.);
        let mut note = card("note", "Calls `POST /orders`", "text").size(200., 44.);
        note.position = FlowPoint::new(0., 140.);
        let edge = FlowEdge::new("e", "a", "b");
        let state = FlowState::new(vec![a, b, note], vec![edge]);
        let original = Drawing::snapshot(&state, &lib).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            if body.get("positions").is_none() {
                body["positions"] = json!({});
            }
            serde_json::from_value::<Layout>(body).unwrap()
        };

        let scene = reply_json(server.clone().apply(Operation::Scene).unwrap());
        assert_eq!(scene["style"], json!("clean"));
        let styles = scene["styles"].as_array().unwrap();
        assert_eq!(styles.len(), 7);
        let ids: Vec<_> = styles
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                "clean",
                "pencil",
                "marker",
                "notebook",
                "blueprint",
                "architectural",
                "comic"
            ]
        );
        for item in styles {
            assert!(item["label"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(item["summary"].as_str().is_some_and(|s| !s.is_empty()));
        }
        let canvases = &scene["styleCanvases"];
        for id in &ids {
            for tone in ["theme", "warm", "cool"] {
                let canvas = &canvases[id][tone];
                assert!(canvas["bg"].as_str().unwrap().starts_with('#'));
                assert!(canvas["major"].as_str().unwrap().starts_with('#'));
                assert!(canvas["minor"].as_str().unwrap().starts_with('#'));
                assert!(canvas["pattern"].as_str().is_some());
                assert!(canvas["darkSurface"].is_boolean());
            }
        }
        assert_eq!(canvases["notebook"]["theme"]["pattern"], json!("ruled"));
        assert_eq!(
            canvases["notebook"]["theme"]["marginRule"]["x"],
            json!(40.0)
        );
        assert!(
            canvases["notebook"]["theme"]["marginRule"]["color"]
                .as_str()
                .unwrap()
                .starts_with('#')
        );
        assert_eq!(canvases["blueprint"]["theme"]["darkSurface"], json!(true));
        assert_eq!(
            canvases["architectural"]["theme"]["pattern"],
            json!("cross")
        );
        assert_eq!(canvases["clean"]["theme"]["pattern"], json!("dots"));
        assert_eq!(canvases["clean"]["theme"]["marginRule"], Value::Null);
        assert!(
            scene["shapes"]["rectangle"]["symbol"]
                .as_str()
                .unwrap()
                .contains(r#"data-detail="system""#)
        );

        let preview = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(json!({"style": "blueprint"}))))
                .unwrap(),
        );
        assert_eq!(preview["style"], json!("blueprint"));
        let symbol_a = preview["symbols"]["a"].as_str().unwrap();
        assert!(symbol_a.contains("#f0f8ff"), "{symbol_a}");
        assert!(symbol_a.contains("JetBrains Mono"), "{symbol_a}");
        assert!(symbol_a.contains("#7cc0f5"), "{symbol_a}");
        let symbol_note = preview["symbols"]["note"].as_str().unwrap();
        assert!(symbol_note.contains("#f0f8ff"), "{symbol_note}");
        assert!(symbol_note.contains("JetBrains Mono"), "{symbol_note}");
        assert!(symbol_note.contains(r##"fill="#7cc0f5" fill-opacity="0.22""##));
        assert!(preview["connections"].as_str().unwrap().contains("#e6f4ff"));
        assert!(
            preview["shapes"]["rectangle"]["symbol"]
                .as_str()
                .unwrap()
                .contains("#f0f8ff")
        );
        assert_eq!(std::fs::read(&path).unwrap(), original.as_bytes());

        let saved = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({"style": "comic"}))))
                .unwrap(),
        );
        assert_eq!(saved["style"], json!("comic"));
        let persisted = std::fs::read_to_string(&path).unwrap();
        let persisted_json: Value = serde_json::from_str(&persisted).unwrap();
        assert_eq!(
            persisted_json["graph"]["style"],
            json!("comic"),
            "{persisted}"
        );
        let reloaded = load();
        assert_eq!(reloaded.state.style, gpui_flow::VisualStyle::Comic);
        assert_eq!(
            reloaded.state.active_visual_style(),
            gpui_flow::VisualStyle::Comic
        );
        let saved_a = saved["symbols"]["a"].as_str().unwrap();
        assert!(saved_a.contains("#111827"), "{saved_a}");
        assert!(saved_a.contains("stroke-width=\"2.6\""), "{saved_a}");
        assert!(saved_a.contains("Kalam"), "{saved_a}");
        assert!(
            saved["shapes"]["rectangle"]["symbol"]
                .as_str()
                .unwrap()
                .contains("Kalam")
        );
    }

    #[test]
    fn components_scene_preview_save_push_and_rollback_over_http() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("components-web.json");
        let mut a = card("a", "Orders", "rectangle");
        a.position = FlowPoint::new(0., 0.);
        let mut locked = card("locked", "Locked", "rectangle");
        locked.position = FlowPoint::new(320., 0.);
        locked.locked = true;
        let state = FlowState::new(vec![a, locked], vec![]);
        let original = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            if body.get("positions").is_none() {
                body["positions"] = json!({});
            }
            serde_json::from_value::<Layout>(body).unwrap()
        };

        let scene = reply_json(server.clone().apply(Operation::Scene).unwrap());
        assert_eq!(scene["components"], json!([]));
        assert_eq!(scene["maxComponents"], json!(gpui_flow::MAX_COMPONENTS));
        let scene_nodes = scene["nodes"].as_array().unwrap();
        let a_scene = scene_nodes.iter().find(|node| node["id"] == "a").unwrap();
        assert_eq!(a_scene["componentEditable"], json!(true));
        assert_eq!(a_scene["componentId"], Value::Null);
        assert_eq!(a_scene["componentName"], Value::Null);
        assert_eq!(a_scene["componentOverrides"], json!({}));
        let locked_scene = scene_nodes
            .iter()
            .find(|node| node["id"] == "locked")
            .unwrap();
        assert_eq!(locked_scene["componentEditable"], json!(false));

        let master = card("master", "Orders", "rectangle");
        let def =
            gpui_flow::ComponentDef::from_node("comp-1".into(), "Orders card".into(), &master);
        let def_json = serde_json::to_value(&def).unwrap();

        let create_body = json!({
            "components": [def_json.clone()],
            "component_bindings": {"a": {"component_id": "comp-1", "overrides": {}}}
        });
        let preview = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(create_body.clone())))
                .unwrap(),
        );
        assert_eq!(preview["components"][0]["id"], json!("comp-1"));
        assert_eq!(
            preview["visibility"]["components"][0]["id"],
            json!("comp-1")
        );
        assert_eq!(preview["visibility"]["a"]["componentId"], json!("comp-1"));
        assert_eq!(
            preview["visibility"]["a"]["componentName"],
            json!("Orders card")
        );
        assert_eq!(preview["visibility"]["a"]["componentEditable"], json!(true));
        let preview_symbol = preview["symbols"]["a"].as_str().unwrap();
        assert!(preview_symbol.contains(r#"data-component-id="comp-1""#));
        assert!(preview_symbol.contains(r#"data-component-overrides="0""#));
        assert!(preview["bounds"].get("a").is_some());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let saved = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(create_body)))
                .unwrap(),
        );
        assert_eq!(saved["components"][0]["id"], json!("comp-1"));
        let reloaded = load();
        assert_eq!(reloaded.state.components.len(), 1);
        assert_eq!(
            reloaded.state.nodes[0].component_id.as_deref(),
            Some("comp-1")
        );

        let add_node = json!({
            "id": "web-inst",
            "kind": "rectangle",
            "position": {"x": 240.0, "y": 80.0},
            "size": [176.0, 88.0],
            "text": "Custom card",
            "sketch": false,
            "component_id": "comp-1",
            "component_overrides": {"label": true}
        });
        let preview_inst = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(json!({
                    "add_nodes": [add_node.clone()]
                }))))
                .unwrap(),
        );
        let inst_symbol = preview_inst["symbols"]["web-inst"].as_str().unwrap();
        assert!(inst_symbol.contains(r#"data-component-id="comp-1""#));
        assert!(inst_symbol.contains(r#"data-component-overrides="1""#));
        assert!(preview_inst["bounds"].get("web-inst").is_some());

        let saved_inst = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({"add_nodes": [add_node]}))))
                .unwrap(),
        );
        assert!(
            saved_inst["symbols"]["web-inst"]
                .as_str()
                .unwrap()
                .contains(r#"data-component-id="comp-1""#)
        );
        let reloaded = load();
        let inst = reloaded.state.get_node(&"web-inst".into()).unwrap();
        assert_eq!(inst.component_id.as_deref(), Some("comp-1"));
        assert!(inst.component_overrides.label);
        assert_eq!(inst.component_overrides.count(), 1);

        // Desktop master push preserves the sibling's label override while
        // propagating non-overridden fields, and persists over HTTP.
        let mut pushed = load();
        {
            let source = pushed.state.get_node_mut(&"a".into()).unwrap();
            source.label = "Orders v2".into();
            source.fill_color = Some(0x226698);
        }
        pushed.state.sync_component_overrides();
        pushed.state.get_node_mut(&"web-inst".into()).unwrap().label = "Sibling card".into();
        pushed.state.sync_component_overrides();
        assert_eq!(pushed.state.push_instance_to_component(&"a".into()), 2);
        assert_eq!(pushed.state.components[0].label.as_ref(), "Orders v2");
        assert_eq!(pushed.state.components[0].fill_color, Some(0x226698));
        let sibling = pushed.state.get_node(&"web-inst".into()).unwrap();
        assert_eq!(sibling.label.as_ref(), "Sibling card");
        assert_eq!(sibling.fill_color, Some(0x226698));
        assert!(sibling.component_overrides.label);
        assert!(!sibling.component_overrides.fill);
        pushed.save(&path).unwrap();

        let pushed_scene = reply_json(server.clone().apply(Operation::Scene).unwrap());
        let pushed_nodes = pushed_scene["nodes"].as_array().unwrap();
        let a_node = pushed_nodes.iter().find(|node| node["id"] == "a").unwrap();
        assert_eq!(a_node["label"], json!("Orders v2"));
        assert_eq!(a_node["componentOverrides"], json!({}));
        let sibling_node = pushed_nodes
            .iter()
            .find(|node| node["id"] == "web-inst")
            .unwrap();
        assert_eq!(sibling_node["label"], json!("Sibling card"));
        assert_eq!(sibling_node["fill"], json!(0x226698));
        assert_eq!(sibling_node["componentOverrides"]["label"], json!(true));
        assert!(sibling_node["componentOverrides"].get("fill").is_none());
        assert!(
            sibling_node["symbol"]
                .as_str()
                .unwrap()
                .contains(r#"data-component-overrides="1""#)
        );

        let baseline = std::fs::read_to_string(&path).unwrap();
        let locked_err = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "positions": {"a": {"x": 900.0, "y": 0.0}},
                "component_bindings": {"locked": {"component_id": "comp-1"}}
            }))))
            .unwrap_err();
        assert_eq!(locked_err, "Cannot update component binding on locked node");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);
        assert_eq!(load().state.nodes[0].position.x, 0.0);

        let mut replacement = def.clone();
        replacement.name = "Replacement card".into();
        let replacement_json = serde_json::to_value(&replacement).unwrap();
        let missing_err = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "positions": {"a": {"x": 40.0, "y": 0.0}},
                "components": [replacement_json],
                "component_bindings": {"a": {"component_id": "comp-missing"}}
            }))))
            .unwrap_err();
        assert!(missing_err.contains("Unknown component"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);
        let after_missing = load();
        assert_eq!(after_missing.state.components[0].name, "Orders card");
        assert_eq!(after_missing.state.nodes[0].position.x, 0.0);
        assert_eq!(
            after_missing.state.nodes[0].component_id.as_deref(),
            Some("comp-1")
        );

        let mut invalid = def.clone();
        invalid.id = "bad id".into();
        let invalid_json = serde_json::to_value(&invalid).unwrap();
        let invalid_err = server
            .clone()
            .apply(Operation::Preview(edit(json!({
                "positions": {"a": {"x": 20.0, "y": 0.0}},
                "components": [invalid_json]
            }))))
            .unwrap_err();
        assert_eq!(invalid_err, "Component definition is invalid");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);

        let orphan_err = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "add_nodes": [{
                    "id": "web-orphan",
                    "kind": "rectangle",
                    "position": {"x": 0.0, "y": 0.0},
                    "size": [176.0, 88.0],
                    "text": "Orphan",
                    "sketch": false,
                    "component_id": "comp-missing"
                }]
            }))))
            .unwrap_err();
        assert!(orphan_err.contains("Unknown component"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);
    }

    #[test]
    fn components_are_rejected_on_non_draw_boards() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builder.json");
        let document =
            crate::spaces::builder::document::Document::new(vec![], vec![], Default::default());
        std::fs::write(&path, document.encode().unwrap()).unwrap();
        let revision = Diagram::load(Board::Builder, &path).unwrap().revision;
        let server = Server {
            host: String::new(),
            board: Board::Builder,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let master = card("master", "Orders", "rectangle");
        let def = gpui_flow::ComponentDef::from_node("comp-1".into(), "Orders".into(), &master);
        let layout: Layout = serde_json::from_value(json!({
            "revision": revision,
            "positions": {},
            "components": [serde_json::to_value(def).unwrap()]
        }))
        .unwrap();
        let error = server
            .clone()
            .apply(Operation::Preview(layout))
            .unwrap_err();
        assert_eq!(error, "Components require a Draw document");
        let layout: Layout = serde_json::from_value(json!({
            "revision": revision,
            "positions": {},
            "component_bindings": {"a": {"component_id": "comp-1"}}
        }))
        .unwrap();
        let error = server.apply(Operation::Preview(layout)).unwrap_err();
        assert_eq!(error, "Components require a Draw document");
    }

    #[test]
    fn semantic_design_systems_roles_preview_save_rollback_and_non_draw_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("design-system-web.json");
        let lib = Library::new();
        let mut a = card("a", "Orders API", "rectangle");
        a.position = FlowPoint::new(0., 0.);
        let mut b = card("b", "Ledger", "rectangle");
        b.position = FlowPoint::new(320., 0.);
        let mut locked = card("locked", "Locked", "rectangle");
        locked.position = FlowPoint::new(0., 140.);
        locked.locked = true;
        let mut note = card("note", "Runbook", "text").size(180., 44.);
        note.position = FlowPoint::new(320., 140.);
        let ink_node = crate::spaces::architecture::ink::stroke(
            "ink-1",
            "pencil",
            &[
                FlowPoint::new(520., 180.),
                FlowPoint::new(560., 190.),
                FlowPoint::new(600., 205.),
            ],
        );
        let state = FlowState::new(vec![a, b, locked, note, ink_node], vec![]);
        let original = Drawing::snapshot(&state, &lib).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            if body.get("positions").is_none() {
                body["positions"] = json!({});
            }
            serde_json::from_value::<Layout>(body).unwrap()
        };

        let scene = reply_json(server.clone().apply(Operation::Scene).unwrap());
        assert_eq!(scene["designSystem"], json!({}));
        let presets = scene["designSystemPresets"].as_array().unwrap();
        assert_eq!(presets.len(), 5);
        let preset_ids: Vec<_> = presets
            .iter()
            .map(|preset| preset["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            preset_ids,
            [
                "default",
                "executive-slate",
                "cloud-neon",
                "high-contrast",
                "print-mono"
            ]
        );
        for preset in presets {
            assert!(preset["label"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(preset["summary"].as_str().is_some_and(|s| !s.is_empty()));
            let tokens = preset["tokens"].as_object().unwrap();
            assert_eq!(tokens.len(), 7);
            for role in [
                "service", "store", "external", "decision", "queue", "risk", "boundary",
            ] {
                assert!(tokens[role]["fill"].is_number());
                assert!(tokens[role]["stroke"].is_number());
            }
        }
        let roles = scene["semanticRoles"].as_array().unwrap();
        assert_eq!(roles.len(), 7);
        let role_ids: Vec<_> = roles
            .iter()
            .map(|role| role["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            role_ids,
            [
                "service", "store", "external", "decision", "queue", "risk", "boundary"
            ]
        );
        for role in roles {
            assert!(role["label"].as_str().is_some());
            assert_eq!(
                role["tag"].as_str().unwrap(),
                role["label"].as_str().unwrap().to_uppercase()
            );
        }
        let scene_nodes = scene["nodes"].as_array().unwrap();
        for node in scene_nodes {
            assert_eq!(node["semanticRole"], Value::Null);
        }
        let visibility = crate::web::scene::visibility(&load());
        assert_eq!(visibility["designSystem"], json!({}));
        assert_eq!(visibility["a"]["semanticRole"], Value::Null);

        let preview = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(json!({
                    "design_system": {"preset": "executive-slate"}
                }))))
                .unwrap(),
        );
        assert_eq!(preview["designSystem"]["preset"], json!("executive-slate"));
        assert!(preview["designSystem"].get("overrides").is_none());
        for id in ["a", "b", "locked", "note", "ink-1"] {
            assert!(preview["symbols"].get(id).is_some(), "missing {id}");
        }
        let preview_a = preview["symbols"]["a"].as_str().unwrap();
        assert!(preview_a.contains(r##"fill="#1e3a5f""##), "{preview_a}");
        assert!(preview_a.contains(r##"stroke="#0f2540""##), "{preview_a}");
        assert!(
            preview["shapes"]["rectangle"]["symbol"]
                .as_str()
                .unwrap()
                .contains(r##"fill="#1e3a5f""##)
        );
        assert_eq!(preview["visibility"]["a"]["semanticRole"], Value::Null);
        assert_eq!(std::fs::read(&path).unwrap(), original.as_bytes());

        let custom_design_system = json!({
            "preset": "executive-slate",
            "name": "Board tokens",
            "overrides": {
                "risk": {
                    "fill": 0x123456,
                    "stroke": 0x654321,
                    "font": "mono",
                    "radius": 10,
                    "stroke_width": 2
                }
            }
        });
        let saved = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "design_system": custom_design_system.clone(),
                    "semantic_roles": {"a": "risk", "b": "store", "note": "queue"}
                }))))
                .unwrap(),
        );
        assert_eq!(saved["designSystem"]["preset"], json!("executive-slate"));
        assert_eq!(saved["designSystem"]["name"], json!("Board tokens"));
        assert_eq!(
            saved["designSystem"]["overrides"]["risk"]["fill"],
            json!(0x123456)
        );
        let saved_a = saved["symbols"]["a"].as_str().unwrap();
        assert!(
            saved_a.contains(r#"data-semantic-role="risk""#),
            "{saved_a}"
        );
        assert!(saved_a.contains(r#"data-role-tag="risk""#), "{saved_a}");
        assert!(saved_a.contains(">RISK</text>"), "{saved_a}");
        assert!(saved_a.contains(r##"fill="#123456""##), "{saved_a}");
        assert!(saved_a.contains(r##"stroke="#654321""##), "{saved_a}");
        assert!(saved_a.contains(r#"stroke-width="2""#), "{saved_a}");
        assert!(saved_a.contains("JetBrains Mono"), "{saved_a}");
        assert!(
            saved["symbols"]["note"]
                .as_str()
                .unwrap()
                .contains("JetBrains Mono")
        );
        assert!(
            saved["symbols"]["note"]
                .as_str()
                .unwrap()
                .contains(r#"data-semantic-role="queue""#)
        );
        assert!(
            saved["symbols"]["b"]
                .as_str()
                .unwrap()
                .contains(r#"data-role-tag="store""#)
        );
        assert_eq!(saved["visibility"]["a"]["semanticRole"], json!("risk"));
        assert_eq!(saved["visibility"]["b"]["semanticRole"], json!("store"));
        assert_eq!(
            saved["visibility"]["designSystem"]["overrides"]["risk"]["fill"],
            json!(0x123456)
        );
        assert!(
            saved["shapes"]["rectangle"]["symbol"]
                .as_str()
                .unwrap()
                .contains(r##"fill="#1e3a5f""##)
        );
        let reloaded = load();
        assert_eq!(
            reloaded.state.design_system.preset,
            gpui_flow::DesignSystemPreset::ExecutiveSlate
        );
        assert_eq!(reloaded.state.design_system.name, "Board tokens");
        assert_eq!(
            reloaded
                .state
                .design_system
                .token(gpui_flow::SemanticRole::Risk),
            gpui_flow::RoleToken {
                fill: 0x123456,
                stroke: 0x654321,
                font: gpui_flow::TextFont::Mono,
                radius: Some(10),
                stroke_width: Some(2),
            }
        );
        assert_eq!(
            reloaded.state.get_node(&"a".into()).unwrap().semantic_role,
            Some(gpui_flow::SemanticRole::Risk)
        );
        assert_eq!(
            reloaded.state.get_node(&"b".into()).unwrap().semantic_role,
            Some(gpui_flow::SemanticRole::Store)
        );
        assert_eq!(
            reloaded
                .state
                .get_node(&"note".into())
                .unwrap()
                .semantic_role,
            Some(gpui_flow::SemanticRole::Queue)
        );

        let baseline = std::fs::read_to_string(&path).unwrap();
        let role_only = reply_json(
            server
                .clone()
                .apply(Operation::Preview(edit(json!({
                    "semantic_roles": {"b": "external"}
                }))))
                .unwrap(),
        );
        assert!(role_only.get("designSystem").is_none());
        let role_symbol = role_only["symbols"]["b"].as_str().unwrap();
        assert!(role_symbol.contains(r#"data-semantic-role="external""#));
        assert!(role_symbol.contains(r#"data-role-tag="external""#));
        assert_eq!(
            role_only["visibility"]["b"]["semanticRole"],
            json!("external")
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);

        let invalid = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "positions": {"a": {"x": 900.0, "y": 0.0}},
                "design_system": {
                    "preset": "default",
                    "overrides": {
                        "service": {
                            "fill": 0x1000000,
                            "stroke": 0
                        }
                    }
                }
            }))))
            .unwrap_err();
        assert_eq!(invalid, "Invalid design system");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);
        assert_eq!(load().state.nodes[0].position.x, 0.0);
        assert_eq!(
            load().state.design_system.preset,
            gpui_flow::DesignSystemPreset::ExecutiveSlate
        );

        let locked_err = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "positions": {"a": {"x": 900.0, "y": 0.0}},
                "design_system": {"preset": "cloud-neon"},
                "semantic_roles": {"locked": "risk"}
            }))))
            .unwrap_err();
        assert!(locked_err.contains("locked"), "{locked_err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);
        assert_eq!(load().state.nodes[0].position.x, 0.0);
        assert_eq!(
            load().state.design_system.preset,
            gpui_flow::DesignSystemPreset::ExecutiveSlate
        );

        let ink_err = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "semantic_roles": {"ink-1": "risk"}
            }))))
            .unwrap_err();
        assert!(ink_err.contains("Ink"), "{ink_err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);

        let missing_err = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "semantic_roles": {"missing": "risk"}
            }))))
            .unwrap_err();
        assert!(missing_err.contains("Unknown"), "{missing_err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), baseline);

        let added = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "add_nodes": [{
                        "id": "web-queue",
                        "kind": "rectangle",
                        "position": {"x": 480.0, "y": 40.0},
                        "size": [176.0, 88.0],
                        "text": "Dispatch",
                        "sketch": false,
                        "semantic_role": "queue"
                    }]
                }))))
                .unwrap(),
        );
        assert!(
            added["symbols"]["web-queue"]
                .as_str()
                .unwrap()
                .contains(r#"data-semantic-role="queue""#)
        );
        assert!(
            added["symbols"]["web-queue"]
                .as_str()
                .unwrap()
                .contains(r#"data-role-tag="queue""#)
        );
        assert_eq!(
            load()
                .state
                .get_node(&"web-queue".into())
                .unwrap()
                .semantic_role,
            Some(gpui_flow::SemanticRole::Queue)
        );

        let page_added = reply_json(
            server
                .clone()
                .apply(Operation::Save(edit(json!({
                    "page_action": {"kind": "add", "name": "Follow-up"}
                }))))
                .unwrap(),
        );
        assert_eq!(page_added["createdPageId"], json!("page-2"));
        let reloaded = load();
        assert_eq!(
            reloaded
                .pages
                .iter()
                .find(|page| page.id == "page-2")
                .unwrap()
                .graph
                .design_system
                .preset,
            gpui_flow::DesignSystemPreset::ExecutiveSlate
        );

        let builder_dir = tempfile::tempdir().unwrap();
        let builder_path = builder_dir.path().join("builder.json");
        let document =
            crate::spaces::builder::document::Document::new(vec![], vec![], Default::default());
        std::fs::write(&builder_path, document.encode().unwrap()).unwrap();
        let revision = Diagram::load(Board::Builder, &builder_path)
            .unwrap()
            .revision;
        let builder_server = Server {
            host: String::new(),
            board: Board::Builder,
            path: builder_path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let layout: Layout = serde_json::from_value(json!({
            "revision": revision,
            "positions": {},
            "design_system": {"preset": "cloud-neon"}
        }))
        .unwrap();
        let error = builder_server
            .clone()
            .apply(Operation::Preview(layout))
            .unwrap_err();
        assert_eq!(error, "Design systems require a Draw document");
        let layout: Layout = serde_json::from_value(json!({
            "revision": revision,
            "positions": {},
            "semantic_roles": {"a": "risk"}
        }))
        .unwrap();
        let error = builder_server
            .apply(Operation::Preview(layout))
            .unwrap_err();
        assert_eq!(error, "Design systems require a Draw document");
    }

    #[test]
    fn version_history_capture_preview_diff_recover_restore_undo_and_non_draw_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history-web.json");
        let mut a = card("web-a", "Orders", "rectangle");
        a.position = FlowPoint::new(0., 0.);
        let mut b = card("web-b", "Fraud check?", "diamond");
        b.position = FlowPoint::new(260., 0.);
        let mut c = card("web-c", "Manual Review", "rectangle");
        c.position = FlowPoint::new(520., 0.);
        let state = FlowState::new(
            vec![a, b, c],
            vec![
                FlowEdge::new("ab", "web-a", "web-b"),
                FlowEdge::new("bc", "web-b", "web-c"),
            ],
        );
        let original = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: String::new(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let load = || Diagram::load(Board::Architecture, &path).unwrap();
        let edit = |mut body: Value| {
            body["revision"] = json!(load().revision);
            body["positions"] = json!({});
            serde_json::from_value::<Layout>(body).unwrap()
        };
        let save = |body| server.clone().apply(Operation::Save(edit(body))).unwrap();
        let preview = |body| {
            server
                .clone()
                .apply(Operation::Preview(edit(body)))
                .unwrap()
        };

        let captured = reply_json(save(json!({
            "history_action": {"action": "capture", "label": "Initial", "created_at": 100}
        })));
        assert_eq!(captured["createdSnapshotId"], json!("snap-1"));
        assert_eq!(captured["versions"].as_array().unwrap().len(), 1);
        assert_eq!(captured["versions"][0]["label"], json!("Initial"));
        assert_eq!(captured["versions"][0]["trigger"], json!("checkpoint"));
        assert_eq!(captured["versions"][0]["nodeCount"], json!(3));
        assert_eq!(captured["versions"][0]["edgeCount"], json!(2));
        assert_eq!(
            captured["versions"][0]["designSystemPreset"],
            json!("default")
        );

        let captured_second = reply_json(save(json!({
            "history_action": {"action": "capture", "label": "Second"}
        })));
        assert_eq!(captured_second["createdSnapshotId"], json!("snap-2"));
        let renamed = reply_json(save(json!({
            "history_action": {"action": "rename", "snapshot_id": "snap-1", "label": "Before edits"}
        })));
        assert_eq!(renamed["versions"][0]["label"], json!("Before edits"));
        let deleted = reply_json(save(json!({
            "history_action": {"action": "delete", "snapshot_id": "snap-2"}
        })));
        assert_eq!(deleted["versions"].as_array().unwrap().len(), 1);
        assert_eq!(deleted["versions"][0]["id"], json!("snap-1"));

        // Edit live drawing: remove the fraud-check node and rename the manual review node.
        save(json!({
            "remove_nodes": ["web-b"],
            "remove_edges": ["ab", "bc"],
            "labels": {"web-c": {"text": "Manual Review Updated"}}
        }));
        let edited = load();
        assert_eq!(edited.state.nodes.len(), 2);
        assert!(
            edited
                .state
                .nodes
                .iter()
                .all(|node| node.id.as_ref() != "web-b")
        );
        let bytes_before_preview = std::fs::read(&path).unwrap();
        let preview_reply = reply_json(preview(json!({
            "history_preview": {"snapshot_id": "snap-1"}
        })));
        assert_eq!(std::fs::read(&path).unwrap(), bytes_before_preview);
        let history_preview = &preview_reply["historyPreview"];
        assert_eq!(history_preview["snapshotId"], json!("snap-1"));
        assert_eq!(history_preview["label"], json!("Before edits"));
        assert_eq!(history_preview["createdAt"], json!(100));
        assert_eq!(history_preview["trigger"], json!("checkpoint"));
        let diff = &history_preview["diff"];
        assert_eq!(diff["snapshotId"], json!("snap-1"));
        assert_eq!(diff["deletedNodes"], json!(1));
        assert_eq!(diff["modifiedNodes"], json!(1));
        assert_eq!(diff["addedNodes"], json!(0));
        assert_eq!(diff["deletedEdges"], json!(2));
        assert_eq!(diff["modifiedEdges"], json!(0));
        assert_eq!(diff["addedEdges"], json!(0));
        let deleted_node = diff["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == json!("web-b"))
            .unwrap();
        assert_eq!(deleted_node["status"], json!("deleted"));
        assert_eq!(deleted_node["connectedEdges"], json!(2));
        let modified_node = diff["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == json!("web-c"))
            .unwrap();
        assert_eq!(modified_node["status"], json!("modified"));
        let preview_scene = &history_preview["scene"];
        let preview_nodes = preview_scene["nodes"].as_array().unwrap();
        assert_eq!(preview_nodes.len(), 3);
        assert!(
            preview_nodes
                .iter()
                .any(|node| node["id"] == json!("web-b"))
        );
        assert_eq!(preview_scene["versions"][0]["label"], json!("Before edits"));
        assert_eq!(
            preview_scene["maxVersions"],
            json!(gpui_flow::MAX_VERSION_SNAPSHOTS)
        );

        let recovered = reply_json(save(json!({
            "history_action": {"action": "recover-node", "snapshot_id": "snap-1", "node_id": "web-b"}
        })));
        assert_eq!(recovered["recoveredNodes"], json!(["web-b"]));
        let recovered_edges = recovered["recoveredEdges"].as_array().unwrap();
        assert_eq!(recovered_edges.len(), 2);
        assert!(recovered["scene"].is_object());
        assert_eq!(recovered["scene"]["nodes"].as_array().unwrap().len(), 3);
        let previous_snapshot = recovered["previousSnapshot"].clone();
        assert_eq!(previous_snapshot["id"], json!("previous"));
        assert!(
            previous_snapshot["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|node| node["id"] != json!("web-b"))
        );
        let recovered_reload = load();
        assert_eq!(recovered_reload.state.nodes.len(), 3);
        assert_eq!(recovered_reload.state.edges.len(), 2);
        assert!(
            recovered_reload
                .state
                .nodes
                .iter()
                .find(|node| node.id.as_ref() == "web-c")
                .is_some_and(|node| node.label == "Manual Review Updated")
        );

        let undone = reply_json(save(json!({
            "history_action": {"action": "apply-snapshot", "snapshot": previous_snapshot}
        })));
        assert!(undone["scene"].is_object());
        assert_eq!(undone["scene"]["nodes"].as_array().unwrap().len(), 2);
        let undone_reload = load();
        assert_eq!(undone_reload.state.nodes.len(), 2);
        assert!(
            undone_reload
                .state
                .nodes
                .iter()
                .all(|node| node.id.as_ref() != "web-b")
        );

        let restored = reply_json(save(json!({
            "history_action": {"action": "restore", "snapshot_id": "snap-1"}
        })));
        assert!(restored["scene"].is_object());
        assert!(restored["previousSnapshot"].is_object());
        let restored_reload = load();
        assert_eq!(restored_reload.state.nodes.len(), 3);
        assert_eq!(restored_reload.state.edges.len(), 2);
        assert!(
            restored_reload
                .state
                .nodes
                .iter()
                .find(|node| node.id.as_ref() == "web-c")
                .is_some_and(|node| node.label == "Manual Review")
        );
        assert_eq!(restored_reload.state.version_snapshots.len(), 2);
        assert!(
            restored_reload
                .state
                .version_snapshots
                .iter()
                .any(|snapshot| snapshot.id == "snap-1" && snapshot.label == "Before edits")
        );
        assert!(
            restored_reload
                .state
                .version_snapshots
                .iter()
                .any(|snapshot| snapshot.trigger == gpui_flow::SnapshotTrigger::Save)
        );
        let final_bytes = std::fs::read(&path).unwrap();
        let reopened = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reopened.state.nodes.len(), 3);
        assert!(
            reopened
                .state
                .version_snapshots
                .iter()
                .any(|snapshot| snapshot.id == "snap-1")
        );
        assert_eq!(std::fs::read(&path).unwrap(), final_bytes);

        // History preview is rejected on save, history action is rejected on preview.
        let preview_on_save = server
            .clone()
            .apply(Operation::Save(edit(json!({
                "history_preview": {"snapshot_id": "snap-1"}
            }))))
            .unwrap_err();
        assert!(preview_on_save.contains("probe"));
        let action_on_preview = server
            .clone()
            .apply(Operation::Preview(edit(json!({
                "history_action": {"action": "capture", "label": "Nope"}
            }))))
            .unwrap_err();
        assert_eq!(action_on_preview, "History actions require saving");

        // Non-Draw boards reject history actions and previews.
        let builder_dir = tempfile::tempdir().unwrap();
        let builder_path = builder_dir.path().join("builder-history.json");
        let document =
            crate::spaces::builder::document::Document::new(vec![], vec![], Default::default());
        std::fs::write(&builder_path, document.encode().unwrap()).unwrap();
        let builder_revision = Diagram::load(Board::Builder, &builder_path)
            .unwrap()
            .revision;
        let builder_server = Server {
            host: String::new(),
            board: Board::Builder,
            path: builder_path,
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let builder_edit = |mut body: Value| {
            body["revision"] = json!(builder_revision);
            body["positions"] = json!({});
            serde_json::from_value::<Layout>(body).unwrap()
        };
        let error = builder_server
            .clone()
            .apply(Operation::Save(builder_edit(json!({
                "history_action": {"action": "capture", "label": "Nope"}
            }))))
            .unwrap_err();
        assert_eq!(error, "Version history is only supported in Draw");
        let error = builder_server
            .apply(Operation::Preview(builder_edit(json!({
                "history_preview": {"snapshot_id": "snap-1"}
            }))))
            .unwrap_err();
        assert_eq!(error, "Version history is only supported in Draw");
    }

    fn http_call(server: &Server, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (client, server_io) = tokio::io::duplex(256 * 1024);
            let config = server.clone();
            let connection = tokio::spawn(async move {
                let service = hyper::service::service_fn(move |req| config.clone().respond(req));
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(hyper_util::rt::TokioIo::new(server_io), service)
                    .await;
            });
            let mut client = client;
            let payload = body.map(|value| value.to_string()).unwrap_or_default();
            let request = format!(
                "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                server.host,
                payload.len()
            );
            client.write_all(request.as_bytes()).await.unwrap();
            let mut response = Vec::new();
            tokio::time::timeout(
                std::time::Duration::from_secs(10),
                client.read_to_end(&mut response),
            )
            .await
            .unwrap()
            .unwrap();
            connection.await.unwrap();
            let split = response
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
                .expect("HTTP header terminator");
            let header = std::str::from_utf8(&response[..split]).unwrap();
            let status = header
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|code| code.parse::<u16>().ok())
                .expect("HTTP status code");
            let body = if response[split + 4..].is_empty() {
                Value::Null
            } else {
                serde_json::from_slice(&response[split + 4..]).unwrap_or(Value::Null)
            };
            (status, body)
        })
    }

    #[test]
    fn api_workspace_and_document_tool_defaults_persist_and_resolve() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("defaults-doc.json");
        let other_path = dir.path().join("second-doc.json");
        let defaults_path = dir.path().join("defaults.json");
        let original_json = Drawing::snapshot(&FlowState::new(vec![], vec![]), &Library::new())
            .encode()
            .unwrap();
        std::fs::write(&path, &original_json).unwrap();
        std::fs::write(&other_path, &original_json).unwrap();
        let server = Server {
            host: "127.0.0.1:7332".into(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: Some(defaults_path.clone()),
        };

        let (status, scene) = http_call(&server, "GET", "/api/scene", None);
        assert_eq!(status, 200, "{scene}");
        assert_eq!(scene["toolDefaults"], json!({}));
        assert_eq!(scene["workspaceDefaults"], json!({}));
        assert_eq!(
            scene["resolvedDefaults"],
            serde_json::to_value(gpui_flow::ResolvedToolDefaults::default()).unwrap()
        );

        let workspace = gpui_flow::ToolDefaults {
            rectangle: gpui_flow::ShapeToolDefaults {
                fill: Some(0xdceaff),
                stroke: Some(0x147565),
                stroke_width: Some(3),
            },
            arrow: gpui_flow::ConnectorToolDefaults {
                route: Some(gpui_flow::ConnectorRoute::Elbow),
                dashed: Some(true),
                start_marker: Some(gpui_flow::MarkerType::Diamond),
                end_marker: Some(gpui_flow::MarkerType::ArrowOpen),
            },
            pencil: gpui_flow::PencilToolDefaults {
                color: Some(0x147565),
                width: Some(5),
                recognize: Some(false),
                taper: None,
                smoothing: None,
                gestures: None,
            },
            sticky: Some(true),
            ..Default::default()
        };
        let workspace_body = serde_json::to_value(&workspace).unwrap();
        let (status, put) = http_call(
            &server,
            "PUT",
            "/api/workspace-defaults",
            Some(workspace_body.clone()),
        );
        assert_eq!(status, 200, "{put}");
        assert_eq!(put["workspaceDefaults"], workspace_body);
        let resolved_default =
            gpui_flow::ToolDefaults::resolve(&workspace, &gpui_flow::ToolDefaults::default());
        assert_eq!(
            put["resolvedDefaults"],
            serde_json::to_value(resolved_default).unwrap()
        );
        assert_eq!(
            crate::spaces::architecture::defaults_store::load(&defaults_path),
            workspace
        );
        assert!(defaults_path.exists());
        let saved_defaults = std::fs::read(&defaults_path).unwrap();
        let (status, invalid_put) = http_call(
            &server,
            "PUT",
            "/api/workspace-defaults",
            Some(json!({"rectangle": {"stroke_width": 13}})),
        );
        assert_eq!(status, 400, "{invalid_put}");
        assert_eq!(std::fs::read(&defaults_path).unwrap(), saved_defaults);
        assert_eq!(std::fs::read(&path).unwrap(), original_json.as_bytes());
        assert_eq!(
            std::fs::read(&other_path).unwrap(),
            original_json.as_bytes()
        );

        let second = Server {
            host: "127.0.0.1:7332".into(),
            board: Board::Architecture,
            path: other_path.clone(),
            history: Default::default(),
            workspace_defaults_path: Some(defaults_path.clone()),
        };
        let (status, second_scene) = http_call(&second, "GET", "/api/scene", None);
        assert_eq!(status, 200, "{second_scene}");
        assert_eq!(second_scene["toolDefaults"], json!({}));
        assert_eq!(second_scene["workspaceDefaults"], workspace_body);
        assert_eq!(
            second_scene["resolvedDefaults"],
            serde_json::to_value(resolved_default).unwrap()
        );
        assert_eq!(
            second_scene["resolvedDefaults"]["rectangle"]["fill"],
            json!(0xdceaff)
        );
        assert_eq!(second_scene["resolvedDefaults"]["sticky"], json!(true));

        let document_defaults = gpui_flow::ToolDefaults {
            rectangle: gpui_flow::ShapeToolDefaults {
                fill: Some(0xffefbb),
                stroke: None,
                stroke_width: Some(1),
            },
            note: gpui_flow::NoteToolDefaults {
                font: Some(gpui_flow::TextFont::Hand),
                size: Some(gpui_flow::TextSize::Large),
            },
            ..Default::default()
        };
        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        let patch = json!({
            "revision": revision,
            "positions": {},
            "tool_defaults": serde_json::to_value(&document_defaults).unwrap()
        });
        let (status, saved) = http_call(&server, "PATCH", "/api/diagram", Some(patch));
        assert_eq!(status, 200, "{saved}");
        assert_eq!(
            saved["toolDefaults"],
            serde_json::to_value(&document_defaults).unwrap()
        );
        let resolved_with_doc = gpui_flow::ToolDefaults::resolve(&workspace, &document_defaults);
        assert_eq!(
            saved["resolvedDefaults"],
            serde_json::to_value(resolved_with_doc).unwrap()
        );
        assert_eq!(
            saved["resolvedDefaults"]["rectangle"]["fill"],
            json!(0xffefbb)
        );
        assert_eq!(
            crate::spaces::architecture::defaults_store::load(&defaults_path),
            workspace
        );
        let on_disk = std::fs::read_to_string(&path).unwrap();
        assert!(on_disk.contains("\"tool_defaults\""));
        let loaded = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(loaded.state.tool_defaults, document_defaults);
        let (_, reopened_scene) = http_call(&server, "GET", "/api/scene", None);
        assert_eq!(
            reopened_scene["toolDefaults"],
            serde_json::to_value(&document_defaults).unwrap()
        );
        assert_eq!(
            reopened_scene["resolvedDefaults"],
            serde_json::to_value(resolved_with_doc).unwrap()
        );

        let before_invalid = std::fs::read(&path).unwrap();
        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        for invalid in [
            json!({"rectangle": {"stroke_width": 13}}),
            json!({"pencil": {"color": 16777216}}),
        ] {
            let patch = json!({
                "revision": revision,
                "positions": {},
                "tool_defaults": invalid
            });
            let (status, error) = http_call(&server, "PATCH", "/api/diagram", Some(patch));
            assert_eq!(status, 400, "{error}");
            assert_eq!(std::fs::read(&path).unwrap(), before_invalid);
        }

        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        let clear = json!({
            "revision": revision,
            "positions": {},
            "tool_defaults": {}
        });
        let (status, cleared) = http_call(&server, "PATCH", "/api/diagram", Some(clear));
        assert_eq!(status, 200, "{cleared}");
        assert_eq!(cleared["toolDefaults"], json!({}));
        assert_eq!(
            cleared["resolvedDefaults"],
            serde_json::to_value(resolved_default).unwrap()
        );
        let cleared_disk = std::fs::read_to_string(&path).unwrap();
        assert!(!cleared_disk.contains("tool_defaults"));
        assert_eq!(
            Diagram::load(Board::Architecture, &path)
                .unwrap()
                .state
                .tool_defaults,
            gpui_flow::ToolDefaults::default()
        );
    }

    #[test]
    fn api_task_tray_arrange_preview_rejects_save_and_round_trips_styled_strokes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("task-tray.json");
        let mut nodes = vec![
            card("a", "Orders", "rectangle"),
            card("b", "Payments", "rectangle"),
            card("c", "Ledger", "rectangle"),
        ];
        nodes[0].position = FlowPoint::new(40., 80.);
        nodes[1].position = FlowPoint::new(300., 30.);
        nodes[2].position = FlowPoint::new(520., 180.);
        let state = FlowState::new(nodes, vec![]);
        let original = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: "127.0.0.1:7332".into(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };

        let (status, scene) = http_call(&server, "GET", "/api/scene", None);
        assert_eq!(status, 200);
        let tray = &scene["taskTray"];
        assert_eq!(tray["routes"], json!(["Straight", "Elbow", "Curve"]));
        assert_eq!(tray["shapeWidths"][0]["value"], json!(1));
        assert_eq!(tray["alignActions"][4]["id"], json!("row"));
        assert_eq!(tray["defaults"]["arrowEndMarker"], json!("ArrowClosed"));
        assert_eq!(tray["defaults"]["pencilWidth"], Value::Null);

        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        let preview = json!({
            "revision": revision,
            "positions": {"b": {"x": 640.0, "y": 240.0}},
            "arrange_preview": {
                "node_ids": ["a", "b", "c"],
                "action": "row"
            }
        });
        let (status, reply) = http_call(&server, "POST", "/api/preview", Some(preview));
        assert_eq!(status, 200, "{reply}");
        assert_eq!(
            reply["arrangePreview"],
            json!({
                "moved": 2,
                "positions": {
                    "b": {"x": 640.0, "y": 80.0},
                    "c": {"x": 340.0, "y": 80.0}
                }
            })
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let patch = json!({
            "revision": revision,
            "positions": {},
            "arrange_preview": {
                "node_ids": ["a", "b"],
                "action": "left"
            }
        });
        let (status, error) = http_call(&server, "PATCH", "/api/diagram", Some(patch));
        assert_eq!(status, 400);
        assert!(error["error"].as_str().unwrap().contains("Arrange preview"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let save_body = json!({
            "revision": revision,
            "positions": {},
            "add_nodes": [{
                "id": "ink-pen",
                "kind": "pencil",
                "position": {"x": 20.0, "y": 30.0},
                "size": [108.0, 58.0],
                "text": "",
                "sketch": false,
                "samples": [
                    {"x": 20.0, "y": 30.0},
                    {"x": 60.0, "y": 44.0},
                    {"x": 100.0, "y": 30.0}
                ],
                "stroke_color": 0x147565,
                "stroke_width": 3
            }],
            "add_edges": [{
                "id": "arrow-styled",
                "source": "a",
                "target": "b"
            }],
            "edge_routes": {
                "arrow-styled": {
                    "edge_type": crate::flow_space::ELBOW,
                    "waypoints": []
                }
            },
            "dashes": {"arrow-styled": true},
            "start_markers": {"arrow-styled": "Diamond"},
            "end_markers": {"arrow-styled": "ArrowOpen"}
        });
        let (status, saved) = http_call(&server, "PATCH", "/api/diagram", Some(save_body));
        assert_eq!(status, 200, "{saved}");
        let loaded = Diagram::load(Board::Architecture, &path).unwrap();
        let pen = loaded.state.get_node(&"ink-pen".into()).unwrap();
        assert_eq!(pen.stroke_color, Some(0x147565));
        assert_eq!(pen.shape_style.stroke_width, Some(3));
        let edge = loaded
            .state
            .edges
            .iter()
            .find(|edge| edge.id == "arrow-styled")
            .unwrap();
        assert_eq!(edge.edge_type, crate::flow_space::ELBOW);
        assert!(edge.dashed);
        assert_eq!(edge.marker_start, gpui_flow::MarkerType::Diamond);
        assert_eq!(edge.marker_end, gpui_flow::MarkerType::ArrowOpen);
        let svg = crate::spaces::architecture::paint::svg(&loaded.state, &Library::new()).unwrap();
        assert!(svg.contains("stroke=\"#147565\""));
        assert!(svg.contains("stroke-width=\"3\""));
    }

    #[test]
    fn api_variable_width_pressures_taper_smoothing_erase_and_reject_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pressure-ink.json");
        let empty = Drawing::snapshot(&FlowState::new(vec![], vec![]), &Library::new())
            .encode()
            .unwrap();
        std::fs::write(&path, &empty).unwrap();
        let server = Server {
            host: "127.0.0.1:7332".into(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: None,
        };
        let samples = json!([
            {"x": 20.0, "y": 40.0},
            {"x": 60.0, "y": 50.0},
            {"x": 100.0, "y": 40.0}
        ]);
        let pressure_values = vec![0.2_f32, 0.8, 0.35];
        let pressures = serde_json::to_value(&pressure_values).unwrap();
        let tool_defaults = gpui_flow::ToolDefaults {
            pencil: gpui_flow::PencilToolDefaults {
                color: Some(0x147565),
                width: Some(5),
                recognize: None,
                taper: Some(false),
                smoothing: Some(false),
                gestures: None,
            },
            ..Default::default()
        };
        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        let patch = json!({
            "revision": revision,
            "positions": {},
            "tool_defaults": serde_json::to_value(&tool_defaults).unwrap(),
            "add_nodes": [{
                "id": "ink-var",
                "kind": "pencil",
                "position": {"x": 12.0, "y": 32.0},
                "size": [96.0, 26.0],
                "text": "",
                "sketch": false,
                "samples": samples.clone(),
                "pressures": pressures.clone(),
                "stroke_color": 0x147565,
                "stroke_width": 5
            }]
        });
        let (status, saved) = http_call(&server, "PATCH", "/api/diagram", Some(patch));
        assert_eq!(status, 200, "{saved}");
        let loaded = Diagram::load(Board::Architecture, &path).unwrap();
        let node = loaded.state.get_node(&"ink-var".into()).unwrap();
        assert_eq!(node.stroke_pressures, vec![0.2, 0.8, 0.35]);
        assert_eq!(node.shape_style.stroke_width, Some(5));
        assert_eq!(loaded.state.tool_defaults.pencil.taper, Some(false));
        assert_eq!(loaded.state.tool_defaults.pencil.smoothing, Some(false));
        let svg = crate::spaces::architecture::paint::svg(&loaded.state, &Library::new()).unwrap();
        assert!(svg.contains("data-variable-ink=\"1\""), "{svg}");
        assert!(svg.contains("fill=\"#147565\""), "{svg}");

        let (status, scene) = http_call(&server, "GET", "/api/scene", None);
        assert_eq!(status, 200, "{scene}");
        assert_eq!(
            scene["nodes"][0]["stroke_pressures"],
            serde_json::to_value(&pressure_values).unwrap()
        );
        assert_eq!(scene["resolvedDefaults"]["pencil"]["taper"], json!(false));
        assert_eq!(
            scene["resolvedDefaults"]["pencil"]["smoothing"],
            json!(false)
        );
        assert_eq!(scene["taskTray"]["defaults"]["pencilTaper"], json!(true));
        assert_eq!(scene["taskTray"]["defaults"]["pencilSmooth"], json!(true));

        let disk_before_preview = std::fs::read(&path).unwrap();
        let revision = loaded.revision.clone();
        let preview = json!({
            "revision": revision,
            "positions": {},
            "erase": {
                "samples": [{"x": 60.0, "y": 0.0}, {"x": 60.0, "y": 100.0}],
                "zoom": 1.0,
                "whole": false
            }
        });
        let (status, reply) = http_call(&server, "POST", "/api/preview", Some(preview));
        assert_eq!(status, 200, "{reply}");
        let pieces = reply["cuts"]["ink-var"].as_array().unwrap();
        assert_eq!(pieces.len(), 2);
        for piece in pieces {
            let points = piece["stroke_points"].as_array().unwrap();
            let cut_pressures = piece["stroke_pressures"].as_array().unwrap();
            assert_eq!(points.len(), cut_pressures.len());
            assert!(!cut_pressures.is_empty());
            assert!(
                cut_pressures
                    .iter()
                    .all(|p| p.as_f64().is_some_and(|p| (0.0..=1.0).contains(&p)))
            );
            assert!(
                piece["symbol"]
                    .as_str()
                    .unwrap()
                    .contains("data-variable-ink=\"1\"")
            );
        }
        assert_eq!(std::fs::read(&path).unwrap(), disk_before_preview);

        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        for bad_pressures in [
            json!([0.2, 0.8]),
            json!([0.2, 1.5, 0.35]),
            json!([-0.1, 0.8, 0.35]),
        ] {
            let bad = json!({
                "revision": revision,
                "positions": {},
                "add_nodes": [{
                    "id": "ink-bad",
                    "kind": "pencil",
                    "position": {"x": 12.0, "y": 32.0},
                    "size": [96.0, 26.0],
                    "text": "",
                    "sketch": false,
                    "samples": samples.clone(),
                    "pressures": bad_pressures
                }]
            });
            let (status, error) = http_call(&server, "PATCH", "/api/diagram", Some(bad));
            assert_eq!(status, 400, "{error}");
            assert_eq!(std::fs::read(&path).unwrap(), disk_before_preview);
        }
    }

    #[test]
    fn api_gesture_preview_recognizes_gestures_and_pencil_gestures_defaults_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gesture-preview.json");
        let defaults_path = dir.path().join("gesture-defaults.json");
        let mut a = card("a", "A", "rectangle").size(60., 40.);
        a.position = FlowPoint::new(20., 20.);
        let mut b = card("b", "B", "rectangle").size(60., 40.);
        b.position = FlowPoint::new(120., 30.);
        let mut outside = card("outside", "Outside", "rectangle").size(60., 40.);
        outside.position = FlowPoint::new(360., 20.);
        let mut scratch = card("scratch", "Scratch", "rectangle").size(100., 50.);
        scratch.position = FlowPoint::new(0., 300.);
        let state = FlowState::new(vec![a, b, outside, scratch], vec![]);
        let original = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        std::fs::write(&path, &original).unwrap();
        let server = Server {
            host: "127.0.0.1:7332".into(),
            board: Board::Architecture,
            path: path.clone(),
            history: Default::default(),
            workspace_defaults_path: Some(defaults_path.clone()),
        };
        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;

        let zigzag: Vec<Value> = {
            let mut points = Vec::new();
            let ys = [310., 314., 318., 322., 326., 330., 334., 338., 342., 346.];
            for (index, y) in ys.iter().enumerate() {
                let (from, to) = if index % 2 == 0 {
                    (-10., 270.)
                } else {
                    (270., -10.)
                };
                for step in 0..=24 {
                    if index > 0 && step == 0 {
                        continue;
                    }
                    let t = step as f32 / 24.;
                    points.push(json!({"x": from + (to - from) * t, "y": y}));
                }
            }
            points
        };
        let lasso: Vec<Value> = {
            let corners = [(0., 0.), (200., 0.), (200., 140.), (0., 140.), (0., 0.)];
            let mut points = Vec::new();
            for pair in corners.windows(2) {
                let (start_x, start_y) = pair[0];
                let (end_x, end_y) = pair[1];
                for step in 0..20 {
                    let t = step as f32 / 20.;
                    points.push(json!({
                        "x": start_x + (end_x - start_x) * t,
                        "y": start_y + (end_y - start_y) * t
                    }));
                }
            }
            points
        };
        let align: Vec<Value> = (0..=16)
            .map(|index| {
                let t = index as f32 / 16.;
                json!({"x": -20. + 340. * t, "y": 55.})
            })
            .collect();

        let (status, reply) = http_call(
            &server,
            "POST",
            "/api/preview",
            Some(json!({
                "revision": revision,
                "positions": {},
                "gesture_preview": {"samples": zigzag, "zoom": 1.0}
            })),
        );
        assert_eq!(status, 200, "{reply}");
        assert_eq!(
            reply["gesturePreview"],
            json!({
                "gesture": {
                    "kind": "scratch-delete",
                    "node_ids": ["scratch"],
                    "edge_ids": []
                }
            })
        );

        let (status, reply) = http_call(
            &server,
            "POST",
            "/api/preview",
            Some(json!({
                "revision": revision,
                "positions": {},
                "gesture_preview": {"samples": lasso.clone(), "zoom": 1.0}
            })),
        );
        assert_eq!(status, 200, "{reply}");
        assert_eq!(
            reply["gesturePreview"],
            json!({
                "gesture": {
                    "kind": "lasso-select",
                    "node_ids": ["a", "b"]
                }
            })
        );

        let (status, reply) = http_call(
            &server,
            "POST",
            "/api/preview",
            Some(json!({
                "revision": revision,
                "positions": {"b": {"x": 210.0, "y": 30.0}},
                "gesture_preview": {"samples": align, "zoom": 1.0}
            })),
        );
        assert_eq!(status, 200, "{reply}");
        assert_eq!(
            reply["gesturePreview"]["gesture"]["kind"],
            json!("align-line")
        );
        assert_eq!(reply["gesturePreview"]["applied"], json!(true));
        assert_eq!(
            reply["gesturePreview"]["positions"],
            json!({
                "a": {"x": 20.0, "y": 25.0},
                "b": {"x": 210.0, "y": 25.0}
            })
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let patch = json!({
            "revision": revision,
            "positions": {},
            "gesture_preview": {"samples": lasso, "zoom": 1.0}
        });
        let (status, error) = http_call(&server, "PATCH", "/api/diagram", Some(patch));
        assert_eq!(status, 400, "{error}");
        assert!(error["error"].as_str().unwrap().contains("Gesture preview"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let workspace = gpui_flow::ToolDefaults {
            pencil: gpui_flow::PencilToolDefaults {
                gestures: Some(true),
                ..Default::default()
            },
            ..Default::default()
        };
        let (status, put) = http_call(
            &server,
            "PUT",
            "/api/workspace-defaults",
            Some(serde_json::to_value(&workspace).unwrap()),
        );
        assert_eq!(status, 200, "{put}");
        assert_eq!(put["workspaceDefaults"]["pencil"]["gestures"], json!(true));
        assert_eq!(put["resolvedDefaults"]["pencil"]["gestures"], json!(true));
        assert_eq!(
            crate::spaces::architecture::defaults_store::load(&defaults_path)
                .pencil
                .gestures,
            Some(true)
        );
        let (status, scene) = http_call(&server, "GET", "/api/scene", None);
        assert_eq!(status, 200, "{scene}");
        assert_eq!(
            scene["workspaceDefaults"]["pencil"]["gestures"],
            json!(true)
        );
        assert_eq!(scene["resolvedDefaults"]["pencil"]["gestures"], json!(true));

        let document_defaults = gpui_flow::ToolDefaults {
            pencil: gpui_flow::PencilToolDefaults {
                gestures: Some(false),
                ..Default::default()
            },
            ..Default::default()
        };
        let revision = Diagram::load(Board::Architecture, &path).unwrap().revision;
        let patch = json!({
            "revision": revision,
            "positions": {},
            "tool_defaults": serde_json::to_value(&document_defaults).unwrap()
        });
        let (status, saved) = http_call(&server, "PATCH", "/api/diagram", Some(patch));
        assert_eq!(status, 200, "{saved}");
        assert_eq!(saved["toolDefaults"]["pencil"]["gestures"], json!(false));
        assert_eq!(
            saved["resolvedDefaults"]["pencil"]["gestures"],
            json!(false)
        );
        let loaded = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(loaded.state.tool_defaults.pencil.gestures, Some(false));
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains(r#""gestures""#)
        );
        let (status, scene) = http_call(&server, "GET", "/api/scene", None);
        assert_eq!(status, 200, "{scene}");
        assert_eq!(scene["toolDefaults"]["pencil"]["gestures"], json!(false));
        assert_eq!(
            scene["workspaceDefaults"]["pencil"]["gestures"],
            json!(true)
        );
        assert_eq!(
            scene["resolvedDefaults"]["pencil"]["gestures"],
            json!(false)
        );

        // Scratch-deleting a pre-existing non-`web-` node and undoing across a save
        // restores the original Rust node via `restore_nodes`.
        let rev = Diagram::load(Board::Architecture, &path).unwrap().revision;
        let (status, removed) = http_call(
            &server,
            "PATCH",
            "/api/diagram",
            Some(json!({
                "revision": rev,
                "positions": {},
                "remove_nodes": ["scratch"]
            })),
        );
        assert_eq!(status, 200, "{removed}");
        let rev = removed["revision"].as_str().unwrap().to_owned();
        assert!(
            Diagram::load(Board::Architecture, &path)
                .unwrap()
                .state
                .get_node(&"scratch".into())
                .is_none()
        );
        let (status, previewed) = http_call(
            &server,
            "POST",
            "/api/preview",
            Some(json!({
                "revision": rev,
                "positions": {},
                "restore_nodes": {"scratch": 3}
            })),
        );
        assert_eq!(status, 200, "{previewed}");
        assert!(previewed["bounds"]["scratch"].is_object());
        let (status, bad) = http_call(
            &server,
            "PATCH",
            "/api/diagram",
            Some(json!({
                "revision": rev,
                "positions": {},
                "restore_nodes": {"unknown": 0}
            })),
        );
        assert_eq!(status, 422, "{bad}");
        let (status, restored) = http_call(
            &server,
            "PATCH",
            "/api/diagram",
            Some(json!({
                "revision": rev,
                "positions": {},
                "restore_nodes": {"scratch": 3}
            })),
        );
        assert_eq!(status, 200, "{restored}");
        let reloaded = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reloaded.state.nodes.len(), 4);
        assert_eq!(reloaded.state.nodes[3].id.as_ref(), "scratch");
    }
}
