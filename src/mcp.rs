use crate::spaces::{
    architecture, builder,
    builder::document::{Document, write_file},
    mindmap,
};
use gpui_flow::FlowNode;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use subspace_framework::agent_tools::{
    Access, AgentTool, ApprovalPolicy, Invocation, ToolSpec,
    schema::{action, flat, text},
};

macro_rules! register {
    ($board:ident) => {
        const HELP_MARKDOWN: &'static str = crate::mcp::Board::$board.guide();
        fn agent_tools(
            _: &subspace_framework::agent_tools::ToolEnvironment,
        ) -> Vec<std::sync::Arc<dyn subspace_framework::agent_tools::AgentTool>> {
            crate::mcp::Board::$board.tools()
        }
    };
}
pub(crate) use register;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub kind: Option<String>,
    pub parent: Option<String>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    #[serde(default)]
    pub sketch: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub color: Option<String>,
    #[serde(default)]
    pub sketch: bool,
}

pub fn color(s: &str) -> Result<u32, String> {
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return u32::from_str_radix(hex, 16).map_err(|e| e.to_string());
    }
    Err(format!("Expected #RRGGBB, got {s}"))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Board {
    Architecture,
    Builder,
    Mindmap,
}
struct Tool {
    board: Board,
    spec: ToolSpec,
}

impl Board {
    pub const fn guide(self) -> &'static str {
        match self {
            Self::Architecture => {
                "Recreate a reference with architecture_write save. Inventory boundaries, services and directed arrows first. Use architecture_read stencils with short keyword queries (e.g. AWS ec2, azure iot); copy the exact family:name into kind. Search by product, not caption: Application LB → load balancer, Azure Functions → function apps. Use absolute top-left x,y even inside a parent. Scale the screenshot so cloud icons occupy 144×96 including labels. Use kind Boundary with explicit width,height,stroke; parent is the enclosing boundary id. Nested frames are dashed unless filled. Set fill to the saturated stroke color for an 8% wash. Leave 40 px above children. Use #RRGGBB colors. Give each arrow from,to and any visible label. Inspect, compare sizes, labels, parents and edges, then export."
            }
            Self::Builder => {
                "Use builder_write save with nodes (id,label,kind,x,y) and edges (from,to,label). Place trigger, transform, condition, filter and output left to right with 260 px between columns. A condition edge labelled false uses its lower output. Inspect before revising, then export."
            }
            Self::Mindmap => {
                "Use mindmap_write save with nodes only. Give one root an id and label. Give every other topic a parent id. Layout and connections are automatic. Inspect before revising, then export."
            }
        }
    }
    fn names(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Architecture => ("architecture", "architecture_read", "architecture_write"),
            Self::Builder => ("builder", "builder_read", "builder_write"),
            Self::Mindmap => ("mindmap", "mindmap_read", "mindmap_write"),
        }
    }
    pub fn tools(self) -> Vec<Arc<dyn AgentTool>> {
        let (_, read, write) = self.names();
        let name = (
            "name",
            json!({"type":"string","description":"Document slug: 1–80 ASCII letters, digits, _ or -. No extension or path."}),
            true,
        );
        let mut reads = vec![
            action("list", "List saved names", vec![]),
            action("inspect", "Read graph and revision", vec![name.clone()]),
            action("guide", "Get a creation prompt", vec![]),
        ];
        if self == Self::Architecture {
            reads.push(action(
                "stencils",
                "Omit query for built-in shapes. Search installed cloud icons by keywords; copy kind verbatim. Prefer the primary service category over IoT aliases. Similar names can have different artwork: export candidates side by side and compare with the reference before choosing.",
                vec![("query",text(),false)],
            ));
        }
        let mut props =
            json!({"id":text(),"label":text(),"fill":text(),"sketch":{"type":"boolean"}});
        let mut required = vec!["id", "label"];
        if self != Self::Builder {
            props["parent"] = text();
        }
        if self != Self::Mindmap {
            props["kind"] = text();
            for field in ["x", "y", "width", "height"] {
                props[field] = json!({"type":"number"});
            }
            required.extend(["x", "y"]);
        }
        if self == Self::Architecture {
            props["stroke"] = text();
        }
        let mut fields = vec![
            name.clone(),
            (
                "revision",
                json!({"type":"string","description":"Omit for new. To replace, pass the exact revision from inspect and the complete revised graph."}),
                false,
            ),
            (
                "nodes",
                json!({"type":"array","minItems":1,"maxItems":2000,"items":{"type":"object","properties":props,"required":required,"additionalProperties":false}}),
                true,
            ),
        ];
        if self != Self::Mindmap {
            fields.push(("edges",json!({"type":"array","maxItems":5000,"items":{"type":"object","properties":{"from":text(),"to":text(),"label":text(),"color":text(),"sketch":{"type":"boolean"}},"required":["from","to"],"additionalProperties":false}}),false));
        }
        let writes = vec![
            action(
                "save",
                "Create editable JSON or replace the entire graph with revision",
                fields,
            ),
            action(
                "export",
                "Render the saved JSON to a sibling SVG, replacing any previous export",
                vec![name],
            ),
        ];
        vec![
            Arc::new(Tool {
                board: self,
                spec: ToolSpec {
                    name: read,
                    title: read,
                    description: self.guide(),
                    access: Access::Read,
                    approval: ApprovalPolicy::None,
                    arguments: flat(&reads),
                },
            }),
            Arc::new(Tool {
                board: self,
                spec: ToolSpec {
                    name: write,
                    title: write,
                    description: self.guide(),
                    access: Access::Write,
                    approval: ApprovalPolicy::PerCall,
                    arguments: flat(&writes),
                },
            }),
        ]
    }
    fn save(
        self,
        nodes: Vec<Node>,
        edges: Vec<Edge>,
        old: Option<&[u8]>,
    ) -> Result<Vec<u8>, String> {
        if nodes.is_empty() || nodes.len() > 2000 || edges.len() > 5000 {
            return Err("Use 1–2000 nodes and at most 5000 edges".into());
        }
        let mut state = match self {
            Self::Architecture => return architecture::mcp::save(nodes, edges, old),
            Self::Builder => builder::mcp::build(nodes, edges)?,
            Self::Mindmap => mindmap::mcp::build(nodes, edges)?,
        };
        use crate::flow_space::{DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH};
        state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
        Document::new(state.nodes, state.edges, state.viewport).encode()
    }
    fn open(self, bytes: &[u8], export: bool) -> Result<Value, String> {
        if self == Self::Architecture {
            return architecture::mcp::open(bytes, export);
        }
        let doc = Document::decode(bytes)?;
        if !export {
            if self == Self::Mindmap {
                let parents: std::collections::HashMap<_, _> =
                    doc.edges.iter().map(|e| (&e.target, &e.source)).collect();
                let nodes: Vec<_> = doc
                    .nodes
                    .iter()
                    .map(|n| {
                        compact(json!({
                            "id":n.id,"label":n.label,"parent":parents.get(&n.id),
                            "fill":n.fill_color.map(hex),"sketch":n.sketch
                        }))
                    })
                    .collect();
                return Ok(json!({"nodes":nodes}));
            }
            return Ok(inspect(&doc, |n| {
                n.node_type.as_deref().unwrap_or_default().to_owned()
            }));
        }
        let state = gpui_flow::FlowState::new(doc.nodes, doc.edges);
        Ok(Value::String(if self == Self::Builder {
            builder::mcp::svg(&state)
        } else {
            mindmap::mcp::svg(&state)
        }))
    }
}

fn hex(v: u32) -> String {
    format!("#{v:06x}")
}

fn compact(mut object: Value) -> Value {
    if let Some(fields) = object.as_object_mut() {
        fields.retain(|_, v| !v.is_null() && v != false);
    }
    object
}

pub fn inspect(doc: &Document, kind: impl Fn(&FlowNode) -> String) -> Value {
    let nodes: Vec<_> = doc
        .nodes
        .iter()
        .map(|n| {
            let (w, h) = n.dimensions();
            compact(json!({
                "id":n.id,"label":n.label,"kind":kind(n),"x":n.position.x,"y":n.position.y,
                "width":w,"height":h,"parent":n.parent_id,"fill":n.fill_color.map(hex),
                "stroke":n.stroke_color.map(hex),"sketch":n.sketch
            }))
        })
        .collect();
    let edges:Vec<_>=doc.edges.iter().map(|e|compact(json!({
        "from":e.source,"to":e.target,"label":e.label,"color":e.color.map(hex),"sketch":e.sketch
    }))).collect();
    json!({"nodes":nodes,"edges":edges})
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    List,
    Guide,
    Stencils {
        query: Option<String>,
    },
    Inspect {
        name: String,
    },
    Export {
        name: String,
    },
    Save {
        name: String,
        revision: Option<String>,
        nodes: Vec<Node>,
        #[serde(default)]
        edges: Vec<Edge>,
    },
}
fn root() -> Result<PathBuf, String> {
    std::env::var_os("SUBSPACE_DIAGRAMS_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::document_dir().map(|p| p.join("Subspace Diagrams")))
        .ok_or_else(|| "Set SUBSPACE_DIAGRAMS_DIR".into())
}
fn io(e: std::io::Error) -> String {
    e.to_string()
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[async_trait::async_trait]
impl AgentTool for Tool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }
    async fn call(&self, inv: Invocation) -> Result<Value, String> {
        let args: Request = serde_json::from_value(inv.arguments).map_err(|e| e.to_string())?;
        let write = matches!(args, Request::Save { .. } | Request::Export { .. });
        if write != (self.spec.access == Access::Write) {
            return Err("Choose the matching read or write tool".into());
        }
        let dir = root()?.join(self.board.names().0);
        let name = match &args {
            Request::Guide => return Ok(json!({"prompt":self.board.guide()})),
            Request::Stencils { query } if self.board == Board::Architecture => {
                return architecture::mcp::search(query.as_deref().unwrap_or_default());
            }
            Request::Stencils { .. } => return Err("Stencils require architecture_read".into()),
            Request::List => return list(&dir),
            Request::Inspect { name } | Request::Export { name } | Request::Save { name, .. } => {
                name
            }
        };
        if name.is_empty()
            || name.len() > 80
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("Use 1–80 letters, digits, - or _; no paths".into());
        }
        let path = dir.join(format!("{name}.json"));
        if write {
            let target = if matches!(args, Request::Export { .. }) {
                path.with_extension("svg")
            } else {
                path.clone()
            };
            if !inv
                .approval
                .approve(format!("Write {}", target.display()))
                .await?
            {
                return Err("Write declined".into());
            }
            fs::create_dir_all(&dir).map_err(io)?;
        }
        run(self.board, &path, args)
    }
}

fn list(dir: &Path) -> Result<Value, String> {
    let mut names = Vec::new();
    if dir.try_exists().map_err(io)? {
        for item in fs::read_dir(dir).map_err(io)? {
            let entry = item.map_err(io)?;
            if entry.file_type().map_err(io)?.is_file()
                && let Some(s) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.strip_suffix(".json"))
            {
                names.push(s.to_owned());
            }
        }
    }
    names.sort();
    Ok(json!({"names":names}))
}

fn run(board: Board, path: &Path, args: Request) -> Result<Value, String> {
    let _lock = if matches!(args, Request::Save { .. } | Request::Export { .. }) {
        let file = fs::File::options()
            .create(true)
            .append(true)
            .open(path.with_extension("lock"))
            .map_err(io)?;
        file.try_lock().map_err(|_| "Document busy; retry")?;
        Some(file)
    } else {
        None
    };
    let old = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() <= 24 * 1024 * 1024 => {
            Some(fs::read(path).map_err(io)?)
        }
        Ok(_) => return Err("Expected a regular JSON document up to 24 MiB".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(io(e)),
    };
    let revision = old.as_deref().map(digest);
    if let Request::Save {
        nodes,
        edges,
        revision: expected,
        ..
    } = args
    {
        if expected != revision {
            return Err(
                "Revision mismatch. Inspect the document before replacing it or choose a new name."
                    .into(),
            );
        }
        let bytes = board.save(nodes, edges, old.as_deref())?;
        write_file(path, &bytes)?;
        return Ok(json!({"path":path,"revision":digest(&bytes)}));
    }
    let bytes = old.ok_or("Document not found; list saved names first")?;
    if matches!(args, Request::Export { .. }) {
        let svg = board.open(&bytes, true)?;
        let target = path.with_extension("svg");
        write_file(&target, svg.as_str().ok_or("Missing SVG")?.as_bytes())?;
        return Ok(json!({"path":target,"revision":revision}));
    }
    let mut graph = board.open(&bytes, false)?;
    graph["revision"] = json!(revision);
    Ok(graph)
}
