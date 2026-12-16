//! Loopback HTTP transport for a single document chosen by the operator.
mod scene;

use crate::diagram::{Board, Diagram, Layout, lock};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response,
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use std::{convert::Infallible, path::PathBuf, process::ExitCode, time::Duration};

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
            println!("http://{host}/");
            loop {
                let (stream, _) = listener.accept().await?;
                let config = Server {
                    host: host.clone(),
                    board,
                    path: path.clone(),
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
                self.document(if save {
                    Operation::Save(layout)
                } else {
                    Operation::Preview(layout)
                })
                .await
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
        let name = self.path.file_stem().unwrap_or_default().to_string_lossy();
        let mut layout = match op {
            Operation::Describe => return Ok(json_reply(200, diagram.describe(&name))),
            Operation::Scene => return Ok(json_reply(200, scene::describe(&diagram, &name))),
            Operation::Save(layout) | Operation::Preview(layout) => layout,
        };
        if diagram.revision != layout.revision {
            return Ok(error(409, "This file changed. Reload before editing."));
        }
        let insert = layout.insert.take();
        let erase = layout.erase.clone();
        let probes = usize::from(insert.is_some())
            + usize::from(erase.is_some())
            + usize::from(layout.recognize.is_some())
            + usize::from(layout.probe.is_some())
            + usize::from(layout.pick_edge.is_some());
        if probes > 1
            || (save && probes != 0)
            || ((insert.is_some() || layout.recognize.is_some() || erase.is_some())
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
        let painted = diagram.apply_layout(layout)?;
        if let Some(erase) = erase {
            let mut cuts = serde_json::Map::new();
            for (id, parts) in erase.preview(&diagram.state)? {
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
            return Ok(json_reply(200, json!({"cuts":cuts})));
        }
        if let Some(pick) = pick {
            let hit = diagram.pick_edge(pick)?;
            let edge = hit["id"]
                .as_str()
                .and_then(|id| scene::highlight(&mut diagram, id));
            return Ok(json_reply(200, json!({"edge":edge})));
        }
        let arrow = probe.map(|p| diagram.preview_arrow(p)).transpose()?;
        let revision = if save {
            diagram.save(&self.path)?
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
        let highlight = focus
            .as_deref()
            .and_then(|id| scene::highlight(&mut diagram, id));
        Ok(json_reply(
            200,
            json!({"revision":revision,"arrow":arrow,"split":split,"connections":connections,"highlight":highlight,"symbols":scene::symbols(&diagram,&painted),"bounds":bounds}),
        ))
    }
}

enum Operation {
    Describe,
    Scene,
    Save(Layout),
    Preview(Layout),
}
