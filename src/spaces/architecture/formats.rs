use super::{
    document::Document,
    stencils::{self, Asset, Library},
};
use crate::flow_space::{SRC_R, TGT_L, node_card};
use crate::spaces::layout::{LayoutDirection, layout_nodes};
use gpui_flow::{EdgeType, FlowEdge, FlowNode, FlowPoint, FlowState, MarkerType, Viewport};
use mermaid_rs_renderer::ir::C4RelKind;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

pub const SAMPLE: &str = r#"C4Container
Person(user, "Customer")
System_Boundary(shop, "Storefront") {
  Container(web, "Web app", "React")
  Container(api, "Orders API", "Rust")
  ContainerDb(db, "Orders", "PostgreSQL")
}
System_Ext(pay, "Payments")
Rel(user, web, "Shops")
Rel(web, api, "HTTPS")
Rel(api, db, "SQL")
Rel(api, pay, "Charges")
"#;

pub const BASIC: &[(&str, &str)] = &[
    ("rectangle", "Rectangle"),
    ("diamond", "Diamond"),
    ("ellipse", "Ellipse"),
    ("triangle", "Triangle"),
    ("text", "Text"),
];
pub fn simple(k: &str) -> bool {
    BASIC.iter().chain(VISIO).any(|(key, _)| *key == k)
}
pub fn is_basic(k: &str) -> bool {
    matches!(k, "rectangle" | "diamond" | "ellipse" | "triangle")
}
pub const C4: &[(&str, &str)] = &[
    ("Person", "Person"),
    ("Person_Ext", "External person"),
    ("System", "Software system"),
    ("System_Ext", "External system"),
    ("SystemDb", "System database"),
    ("SystemQueue", "System queue"),
    ("Container", "Container"),
    ("ContainerDb", "Database"),
    ("ContainerQueue", "Message queue"),
    ("Component", "Component"),
    ("ComponentDb", "Component database"),
    ("ComponentQueue", "Component queue"),
];
pub const VISIO: &[(&str, &str)] = &[
    ("rectangle", "Process"),
    ("diamond", "Decision"),
    ("oval", "Start / end"),
    ("cylinder", "Data store"),
    ("parallelogram", "Input / output"),
    ("document", "Document"),
    ("cloud", "Cloud"),
    ("hexagon", "Preparation"),
];

pub fn kind(node: &FlowNode) -> &str {
    node.node_type.as_deref().unwrap_or("System")
}
pub fn title(kind: &str) -> &str {
    BASIC
        .iter()
        .chain(C4)
        .chain(VISIO)
        .find(|(k, _)| *k == kind)
        .map_or(kind, |(_, t)| *t)
}
pub fn card(id: &str, label: &str, kind: &str) -> FlowNode {
    if kind == "Boundary" {
        return FlowNode::new(id, 0., 0.)
            .node_type(kind)
            .label(label)
            .z_index(-1)
            .drag_handle_height(36.)
            .resizable(true);
    }
    node_card(id, label, kind, [0., 0., 176., 88.], &[TGT_L, SRC_R])
        .resizable(true)
        .min_size(64., 44.)
}
pub fn connector(edge: &mut FlowEdge) {
    edge.edge_type = EdgeType::SmoothStep {
        border_radius: 8.,
        offset: 18.,
    };
    edge.marker_end = MarkerType::ArrowClosed;
}
fn link(i: usize, from: &str, to: &str, label: &str) -> FlowEdge {
    let mut edge = FlowEdge::new(format!("rel-{i}"), from, to);
    connector(&mut edge);
    if !label.is_empty() {
        edge.label = Some(label.into());
    }
    edge
}

pub const DEFAULT_PAGE_ID: &str = "page-1";
pub const DEFAULT_PAGE_NAME: &str = "Overview";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawingPage {
    pub id: String,
    pub name: String,
    pub graph: Document,
}

pub struct DecodedDrawing {
    pub graph: Document,
    pub assets: Library,
    pub pages: Vec<DrawingPage>,
    pub active_page: String,
}

#[derive(Serialize, Deserialize)]
pub struct Drawing {
    pub graph: Document,
    pub assets: Vec<Asset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<DrawingPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_page: Option<String>,
}

pub fn document(state: &FlowState) -> Document {
    Document::new(state.nodes.clone(), state.edges.clone(), state.viewport)
        .with_paper(state.paper)
        .with_style(state.style)
        .with_design_system(state.design_system.clone())
        .with_tool_defaults(state.tool_defaults.clone())
        .with_bookmarks(state.bookmarks.clone())
        .with_expanded_trunks(state.expanded_trunks.clone())
        .with_layout_constraints(state.layout_constraints.clone())
        .with_presentation_frames(state.presentation_frames.clone())
        .with_components(state.components.clone())
        .with_versions(state.version_snapshots.clone())
}

pub fn empty_page_document() -> Document {
    Document::new(vec![], vec![], Viewport::default())
}

fn embedded_assets<'a>(
    graphs: impl IntoIterator<Item = &'a Document>,
    lib: &Library,
) -> Vec<Asset> {
    let mut seen = HashSet::new();
    graphs
        .into_iter()
        .flat_map(|graph| graph.nodes.iter())
        .map(kind)
        .filter(|k| seen.insert(*k))
        .filter_map(|k| lib.get(k))
        .map(|s| s.asset.clone())
        .collect()
}

impl Drawing {
    pub fn snapshot(state: &FlowState, lib: &Library) -> Self {
        let graph = document(state);
        let assets = embedded_assets(std::iter::once(&graph), lib);
        Self {
            graph,
            assets,
            pages: Vec::new(),
            active_page: None,
        }
    }
    pub fn snapshot_pages(
        active_state: &FlowState,
        lib: &Library,
        pages: &[DrawingPage],
        active_page_id: &str,
    ) -> Self {
        let active_graph = document(active_state);
        let mut final_pages = pages.to_vec();
        if final_pages.is_empty() {
            final_pages.push(DrawingPage {
                id: DEFAULT_PAGE_ID.to_owned(),
                name: DEFAULT_PAGE_NAME.to_owned(),
                graph: active_graph.clone(),
            });
        } else if let Some(page) = final_pages
            .iter_mut()
            .find(|page| page.id == active_page_id)
        {
            page.graph = active_graph.clone();
        }
        let assets = embedded_assets(final_pages.iter().map(|page| &page.graph), lib);
        let single_default = final_pages.len() == 1
            && final_pages[0].id == DEFAULT_PAGE_ID
            && final_pages[0].name == DEFAULT_PAGE_NAME;
        let (pages, active_page) = if single_default {
            (Vec::new(), None)
        } else {
            (final_pages, Some(active_page_id.to_owned()))
        };
        Self {
            graph: active_graph,
            assets,
            pages,
            active_page,
        }
    }
    pub fn encode(&self) -> Result<String, String> {
        validate(&self.graph)?;
        if !self.pages.is_empty() {
            validate_pages(&self.pages, self.active_page.as_deref())?;
        }
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        if json.len() > 24 * 1024 * 1024 {
            return Err("Document exceeds 24 MiB".into());
        }
        Ok(json)
    }
    pub fn decode_full(bytes: &[u8]) -> Result<DecodedDrawing, String> {
        let drawing: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let assets: Library = drawing
            .assets
            .into_iter()
            .map(stencils::load_asset)
            .collect::<Result<_, _>>()?;
        let (graph, pages, active_page) = if drawing.pages.is_empty() {
            validate(&drawing.graph)?;
            let graph = drawing.graph;
            let active_page = DEFAULT_PAGE_ID.to_owned();
            let pages = vec![DrawingPage {
                id: active_page.clone(),
                name: DEFAULT_PAGE_NAME.to_owned(),
                graph: graph.clone(),
            }];
            (graph, pages, active_page)
        } else {
            validate_pages(&drawing.pages, drawing.active_page.as_deref())?;
            let pages = drawing.pages;
            let active_page = drawing
                .active_page
                .clone()
                .unwrap_or_else(|| pages[0].id.clone());
            let graph = pages
                .iter()
                .find(|page| page.id == active_page)
                .ok_or("Active page does not exist")?
                .graph
                .clone();
            (graph, pages, active_page)
        };
        if pages.iter().any(|page| {
            page.graph
                .nodes
                .iter()
                .any(|n| kind(n).starts_with("icon:") && !assets.contains_key(kind(n)))
        }) {
            return Err("Missing embedded shape".into());
        }
        Ok(DecodedDrawing {
            graph,
            assets,
            pages,
            active_page,
        })
    }
    pub fn decode(bytes: &[u8]) -> Result<(Document, Library), String> {
        let decoded = Self::decode_full(bytes)?;
        Ok((decoded.graph, decoded.assets))
    }
}

fn validate(graph: &Document) -> Result<(), String> {
    if graph.nodes.len() > 2000 || graph.edges.len() > 5000 {
        return Err("Limit: 2,000 nodes and 5,000 connections".into());
    }
    graph.validate()?;
    for n in &graph.nodes {
        if n.stroke_points.len() > super::ink::MAX_POINTS
            || n.stroke_points
                .iter()
                .any(|p| !(0.0..=1.0).contains(&p.x) || !(0.0..=1.0).contains(&p.y))
        {
            return Err("Drawing strokes require at most 4096 points inside the shape".into());
        }
        let mut parent = n.parent_id.as_ref();
        for depth in 0..=32 {
            let Some(id) = parent else {
                break;
            };
            if depth == 32 {
                return Err("Group nesting exceeds 32 levels".into());
            }
            let p = graph
                .nodes
                .iter()
                .find(|n| &n.id == id)
                .ok_or("Missing parent")?;
            if kind(p) != "Boundary" {
                return Err("Only boundaries can contain objects".into());
            }
            parent = p.parent_id.as_ref();
        }
    }
    Ok(())
}

fn validate_pages(pages: &[DrawingPage], active_page: Option<&str>) -> Result<(), String> {
    if pages.is_empty() || pages.len() > gpui_flow::MAX_PAGES {
        return Err(format!(
            "Drawings may have 1 to {} pages",
            gpui_flow::MAX_PAGES
        ));
    }
    let mut ids = HashSet::new();
    for page in pages {
        if !gpui_flow::is_valid_page_id(&page.id) {
            return Err("Invalid page ID".into());
        }
        if !ids.insert(page.id.as_str()) {
            return Err("Page IDs must be unique".into());
        }
        if !gpui_flow::is_valid_page_name(&page.name) {
            return Err("Invalid page name".into());
        }
    }
    if let Some(active) = active_page
        && !ids.contains(active)
    {
        return Err("Active page does not exist".into());
    }
    for page in pages {
        validate(&page.graph)?;
        for node in &page.graph.nodes {
            if let Some(target) = &node.link_page {
                if target.as_ref() == page.id.as_str() {
                    return Err("A page cannot link to itself".into());
                }
                if !ids.contains(target.as_ref()) {
                    return Err("Linked page does not exist".into());
                }
            }
        }
    }
    Ok(())
}

pub fn parse(source: &str) -> Result<Document, String> {
    if source.len() > 1024 * 1024 {
        return Err("Source exceeds 1 MiB".into());
    }
    let first = source
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("%%"))
        .unwrap_or("");
    let (nodes, edges) = if first.to_ascii_lowercase().starts_with("c4") {
        from_c4(source)?
    } else {
        from_d2(source)?
    };
    if nodes.is_empty() {
        return Err("No shapes found".into());
    }
    let mut graph = Document::new(nodes, edges, Viewport::default());
    validate(&graph)?;
    for e in &mut graph.edges {
        let a = graph.nodes.iter().find(|n| n.id == e.source).unwrap();
        let b = graph.nodes.iter().find(|n| n.id == e.target).unwrap();
        e.floating = (a.parent_id.is_some() && a.parent_id == b.parent_id)
            || kind(a) == "Boundary"
            || kind(b) == "Boundary";
    }
    arrange(&mut graph.nodes, &graph.edges);
    Ok(graph)
}

type Graph = (Vec<FlowNode>, Vec<FlowEdge>);
fn from_c4(source: &str) -> Result<Graph, String> {
    let data = mermaid_rs_renderer::parse_mermaid(source)
        .map_err(|e| e.to_string())?
        .graph
        .c4;
    let mut nodes = Vec::new();
    for b in data.boundaries.into_iter().filter(|b| b.id != "global") {
        let mut node = card(&b.id, &b.label, "Boundary");
        if b.parent_boundary != "global" {
            node.parent_id = Some(b.parent_boundary.into());
        }
        nodes.push(node);
    }
    for s in data.shapes {
        let name = s.kind.as_str();
        let kind = match name.trim_start_matches("external_") {
            "person" => "Person",
            "system" => "System",
            "system_db" => "SystemDb",
            "system_queue" => "SystemQueue",
            "container" => "Container",
            "container_db" => "ContainerDb",
            "container_queue" => "ContainerQueue",
            "component" => "Component",
            "component_db" => "ComponentDb",
            _ => "ComponentQueue",
        };
        let kind = if name.starts_with("external_") {
            format!("{kind}_Ext")
        } else {
            kind.to_owned()
        };
        let detail = s.techn.or(s.type_label).unwrap_or_default();
        let label = format!("{}\n{}\n{}", s.label, detail, s.descr.unwrap_or_default());
        let mut node = card(&s.id, label.trim_end(), &kind);
        if s.parent_boundary != "global" {
            node.parent_id = Some(s.parent_boundary.into());
        }
        nodes.push(node);
    }
    let edges = data
        .rels
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let mut e = link(i, &r.from, &r.to, &r.label);
            match r.kind {
                C4RelKind::BiRel => e.marker_start = MarkerType::ArrowClosed,
                C4RelKind::RelBack => std::mem::swap(&mut e.source, &mut e.target),
                _ => {}
            }
            e
        })
        .collect();
    Ok((nodes, edges))
}

fn from_d2(source: &str) -> Result<Graph, String> {
    let graph =
        d2_little::compiler::compile("architecture.d2", source).map_err(|e| e.to_string())?;
    if !graph.layers.is_empty() || !graph.scenarios.is_empty() || !graph.steps.is_empty() {
        return Err("Open one D2 board at a time".into());
    }
    let mut nodes = Vec::new();
    for (idx, o) in graph.objects.iter().enumerate() {
        if idx == graph.root {
            continue;
        }
        let k = if !o.children.is_empty() || !o.children_array.is_empty() {
            "Boundary"
        } else {
            match o.shape.value.as_str() {
                "person" => "Person",
                "circle" | "oval" => "oval",
                "cylinder" => "cylinder",
                "diamond" => "diamond",
                "document" | "page" => "document",
                "cloud" => "cloud",
                "hexagon" => "hexagon",
                "parallelogram" => "parallelogram",
                _ => "rectangle",
            }
        };
        let mut n = card(o.abs_id(), &o.label.value, k);
        if let Some(parent) = o.parent.filter(|p| *p != graph.root) {
            n.parent_id = Some(graph.objects[parent].abs_id().into());
        }
        n.fill_color = o
            .style
            .fill
            .as_ref()
            .and_then(|v| v.value.strip_prefix('#'))
            .filter(|v| v.len() == 6)
            .and_then(|v| u32::from_str_radix(v, 16).ok());
        nodes.push(n);
    }
    let edges = graph
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut out = link(
                i,
                graph.objects[e.src].abs_id(),
                graph.objects[e.dst].abs_id(),
                &e.label.value,
            );
            if e.src_arrow {
                out.marker_start = MarkerType::ArrowClosed;
            }
            if !e.dst_arrow {
                out.marker_end = MarkerType::None;
            }
            out.dashed = e.style.stroke_dash.as_ref().is_some_and(|d| d.value != "0");
            out
        })
        .collect();
    Ok((nodes, edges))
}

// Lay out each boundary as a single vertex in its parent's graph.
pub fn arrange(nodes: &mut [FlowNode], edges: &[FlowEdge]) {
    let mut members = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        members
            .entry(n.parent_id.clone())
            .or_insert_with(Vec::new)
            .push(i);
    }
    let mut levels = vec![None];
    let mut cursor = 0;
    while cursor < levels.len() {
        if let Some(children) = members.get(&levels[cursor]) {
            let groups = children
                .iter()
                .filter(|&&i| kind(&nodes[i]) == "Boundary")
                .map(|&i| Some(nodes[i].id.clone()))
                .collect::<Vec<_>>();
            levels.extend(groups);
        }
        cursor += 1;
    }
    let mut owner = HashMap::new();
    for parent in levels.iter().rev() {
        let Some(children) = members.get(parent) else {
            continue;
        };
        let mut siblings = children
            .iter()
            .map(|&i| nodes[i].clone())
            .collect::<Vec<_>>();
        for n in &siblings {
            owner.insert(n.id.clone(), n.id.clone());
        }
        let links = edges
            .iter()
            .filter_map(|e| {
                let (a, b) = (owner.get(&e.source)?, owner.get(&e.target)?);
                (a != b).then(|| FlowEdge::new("", a.clone(), b.clone()))
            })
            .collect::<Vec<_>>();
        let vertical = parent.is_some();
        layout_nodes(
            &mut siblings,
            &links,
            if vertical {
                LayoutDirection::TopBottom
            } else {
                LayoutDirection::LeftRight
            },
        );
        let (mut w, mut h) = (0f32, 0f32);
        let mut z = 0;
        for (&i, s) in children.iter().zip(siblings) {
            let (nw, nh) = s.dimensions();
            nodes[i].position = FlowPoint::new(
                s.position.x - 16.
                    + if vertical {
                        0.
                    } else {
                        (s.position.x - 40.) * 0.23
                    },
                s.position.y + 6.,
            );
            w = w.max(nodes[i].position.x + nw + 24.);
            h = h.max(nodes[i].position.y + nh + 24.);
            z = z.min(nodes[i].z_index);
        }
        if let Some(id) = parent {
            let n = nodes.iter_mut().find(|n| n.id == *id).unwrap();
            n.width = Some(w);
            n.height = Some(h);
            n.z_index = z - 1;
            for value in owner.values_mut() {
                if children.iter().any(|&i| nodes[i].id == *value) {
                    *value = id.clone();
                }
            }
        }
    }
    for parent in levels.iter().flatten() {
        let offset = nodes.iter().find(|n| n.id == *parent).unwrap().position;
        if let Some(children) = members.get(&Some(parent.clone())) {
            for &i in children {
                nodes[i].position.x += offset.x;
                nodes[i].position.y += offset.y;
            }
        }
    }
}

pub fn source(state: &FlowState, c4: bool) -> String {
    let mut out = if !c4 {
        "direction: right\n"
    } else if state.nodes.iter().any(|n| kind(n).starts_with("Component")) {
        "C4Component\n"
    } else if state.nodes.iter().any(|n| kind(n).starts_with("Container")) {
        "C4Container\n"
    } else {
        "C4Context\n"
    }
    .to_owned();
    let mut ids = HashMap::new();
    let mut todo = vec![(None, String::new(), 0, 0)];
    while let Some((parent, prefix, depth, skip)) = todo.pop() {
        let pad = "  ".repeat(depth);
        if skip > 0 {
            writeln!(out, "{pad}}}").unwrap();
        }
        for (i, node) in state
            .nodes
            .iter()
            .enumerate()
            .skip(skip)
            .filter(|(_, n)| n.parent_id == parent)
        {
            let id = format!("n{i}");
            let k = kind(node);
            let mut lines = node.label.lines();
            let name = lines.next().unwrap_or("");
            let label = serde_json::to_string(name).unwrap();
            let full = format!("{prefix}{id}");
            ids.insert(node.id.clone(), full.clone());
            if k == "Boundary" {
                if c4 {
                    writeln!(out, "{pad}Boundary({id}, {label}) {{").unwrap();
                } else {
                    writeln!(out, "{pad}{id}: {label} {{").unwrap();
                }
                todo.push((parent.clone(), prefix.clone(), depth, i + 1));
                todo.push((
                    Some(node.id.clone()),
                    if c4 {
                        String::new()
                    } else {
                        format!("{full}.")
                    },
                    depth + 1,
                    0,
                ));
                break;
            } else if c4 {
                let role = if C4.iter().any(|(r, _)| *r == k.trim_end_matches("_Ext")) {
                    k
                } else if k == "cylinder" {
                    "ContainerDb"
                } else {
                    "System"
                };
                let details = lines
                    .take(2)
                    .map(|s| format!(", {}", serde_json::to_string(s).unwrap()))
                    .collect::<String>();
                writeln!(out, "{pad}{role}({id}, {label}{details})").unwrap();
            } else {
                let shape = match k {
                    "Person" | "Person_Ext" => "person",
                    "document" => "page",
                    k if k.contains("Db") => "cylinder",
                    k if VISIO.iter().any(|(key, _)| *key == k) => k,
                    _ => "rectangle",
                };
                let fill = node
                    .fill_color
                    .map(|c| format!("; style.fill: \"#{c:06x}\""))
                    .unwrap_or_default();
                writeln!(out, "{pad}{id}: {label} {{shape: {shape}{fill}}}").unwrap();
            }
        }
    }
    for e in &state.edges {
        let (Some(a), Some(b)) = (ids.get(&e.source), ids.get(&e.target)) else {
            continue;
        };
        let label = serde_json::to_string(e.label.as_deref().unwrap_or("")).unwrap();
        let (start, end) = (
            e.marker_start != MarkerType::None,
            e.marker_end != MarkerType::None,
        );
        if c4 {
            let rel = if start && end { "BiRel" } else { "Rel" };
            let (a, b) = if start && !end { (b, a) } else { (a, b) };
            writeln!(out, "{rel}({a}, {b}, {label})").unwrap();
        } else {
            let arrow = match (start, end) {
                (true, true) => "<->",
                (true, false) => "<-",
                (false, true) => "->",
                _ => "--",
            };
            let style = if e.dashed {
                " {style.stroke-dash: 4}"
            } else {
                ""
            };
            writeln!(out, "{a} {arrow} {b}: {label}{style}").unwrap();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn custom_library() -> (Library, String) {
        let raw = br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect x="8" y="8" width="48" height="48" fill="#226698"/></svg>"##;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shape.svg");
        std::fs::write(&path, raw).unwrap();
        let lib = stencils::import(&path).unwrap();
        let key = lib.first_key_value().unwrap().0.clone();
        (lib, key)
    }

    #[test]
    fn single_page_drawing_omits_pages_and_round_trips() {
        let state = FlowState::new(vec![card("a", "Overview", "rectangle")], vec![]);
        let lib = Library::new();
        let bytes = Drawing::snapshot(&state, &lib).encode().unwrap();
        let value: serde_json::Value = serde_json::from_str(&bytes).unwrap();
        assert!(value.get("pages").is_none());
        assert!(value.get("active_page").is_none());

        let decoded = Drawing::decode_full(bytes.as_bytes()).unwrap();
        assert_eq!(decoded.pages.len(), 1);
        assert_eq!(decoded.pages[0].id, DEFAULT_PAGE_ID);
        assert_eq!(decoded.pages[0].name, DEFAULT_PAGE_NAME);
        assert_eq!(decoded.active_page, DEFAULT_PAGE_ID);
        assert_eq!(decoded.graph.nodes.len(), 1);

        let pages = vec![DrawingPage {
            id: DEFAULT_PAGE_ID.to_owned(),
            name: DEFAULT_PAGE_NAME.to_owned(),
            graph: empty_page_document(),
        }];
        let bytes = Drawing::snapshot_pages(&state, &lib, &pages, DEFAULT_PAGE_ID)
            .encode()
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&bytes).unwrap();
        assert!(value.get("pages").is_none());
        assert!(value.get("active_page").is_none());
        let decoded = Drawing::decode_full(bytes.as_bytes()).unwrap();
        assert_eq!(decoded.graph.nodes.len(), 1);
    }

    #[test]
    fn multi_page_drawing_round_trips_pages_assets_and_active_page() {
        let (lib, icon_key) = custom_library();
        let mut live = FlowState::new(vec![card("card", "Overview", "rectangle")], vec![]);
        live.nodes[0].link_page = Some("page-2".into());
        let second_graph = Document::new(
            vec![card("icon", "Service", &icon_key)],
            vec![],
            Viewport::default(),
        );
        let stale_pages = vec![
            DrawingPage {
                id: DEFAULT_PAGE_ID.to_owned(),
                name: DEFAULT_PAGE_NAME.to_owned(),
                graph: empty_page_document(),
            },
            DrawingPage {
                id: "page-2".to_owned(),
                name: "Service map".to_owned(),
                graph: second_graph,
            },
        ];
        let drawing = Drawing::snapshot_pages(&live, &lib, &stale_pages, DEFAULT_PAGE_ID);
        assert_eq!(drawing.pages.len(), 2);
        assert_eq!(drawing.active_page.as_deref(), Some(DEFAULT_PAGE_ID));
        assert_eq!(drawing.pages[0].graph.nodes.len(), 1);
        assert_eq!(
            drawing.pages[0].graph.nodes[0].link_page.as_deref(),
            Some("page-2")
        );
        assert_eq!(drawing.assets.len(), 1);

        let json = drawing.encode().unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["active_page"], json!(DEFAULT_PAGE_ID));
        assert_eq!(value["pages"].as_array().unwrap().len(), 2);
        assert_eq!(value["pages"][1]["name"], json!("Service map"));

        let decoded = Drawing::decode_full(json.as_bytes()).unwrap();
        assert_eq!(decoded.active_page, DEFAULT_PAGE_ID);
        assert_eq!(decoded.pages.len(), drawing.pages.len());
        for (decoded_page, page) in decoded.pages.iter().zip(&drawing.pages) {
            assert_eq!(decoded_page.id, page.id);
            assert_eq!(decoded_page.name, page.name);
            assert_eq!(decoded_page.graph.nodes.len(), page.graph.nodes.len());
        }
        assert_eq!(decoded.graph, decoded.pages[0].graph);
        assert_eq!(
            decoded.pages[0].graph.nodes[0].link_page.as_deref(),
            Some("page-2")
        );
        assert!(decoded.assets.contains_key(&icon_key));

        value["active_page"] = json!("page-2");
        let switched = serde_json::to_string(&value).unwrap();
        let decoded = Drawing::decode_full(switched.as_bytes()).unwrap();
        assert_eq!(decoded.active_page, "page-2");
        assert_eq!(decoded.graph, decoded.pages[1].graph);
        assert_eq!(decoded.graph.nodes[0].id.as_ref(), "icon");
    }

    #[test]
    fn multi_page_drawing_validates_ids_names_links_and_active_page() {
        let base = || DrawingPage {
            id: DEFAULT_PAGE_ID.to_owned(),
            name: DEFAULT_PAGE_NAME.to_owned(),
            graph: empty_page_document(),
        };
        let other = || DrawingPage {
            id: "page-2".to_owned(),
            name: "Details".to_owned(),
            graph: empty_page_document(),
        };
        let encode = |pages: Vec<DrawingPage>, active: Option<&str>| {
            Drawing {
                graph: pages
                    .first()
                    .map(|page| page.graph.clone())
                    .unwrap_or_else(empty_page_document),
                assets: vec![],
                pages,
                active_page: active.map(str::to_owned),
            }
            .encode()
        };

        let mut duplicate = other();
        duplicate.name = "Second".to_owned();
        assert!(encode(vec![other(), duplicate], Some("page-2")).is_err());
        let mut bad_id = other();
        bad_id.id = "bad id".to_owned();
        assert!(encode(vec![base(), bad_id], None).is_err());
        let mut bad_name = other();
        bad_name.name = "  ".to_owned();
        assert!(encode(vec![base(), bad_name], None).is_err());

        let mut self_link = base();
        self_link.graph.nodes = vec![card("a", "A", "rectangle").link_page(DEFAULT_PAGE_ID)];
        assert!(
            encode(vec![self_link, other()], Some(DEFAULT_PAGE_ID))
                .unwrap_err()
                .contains("itself")
        );

        let mut dangling = base();
        dangling.graph.nodes = vec![card("a", "A", "rectangle").link_page("page-9")];
        assert!(
            encode(vec![dangling, other()], Some(DEFAULT_PAGE_ID))
                .unwrap_err()
                .contains("Linked page")
        );

        let mut linked = vec![base(), other()];
        linked[0].graph.nodes = vec![card("a", "A", "rectangle").link_page("page-2")];
        assert!(
            encode(linked.clone(), Some("page-9"))
                .unwrap_err()
                .contains("Active page")
        );
        assert!(encode(linked, Some("page-2")).is_ok());

        let many: Vec<_> = (0..=gpui_flow::MAX_PAGES)
            .map(|index| DrawingPage {
                id: format!("page-{}", index + 1),
                name: format!("Page {}", index + 1),
                graph: empty_page_document(),
            })
            .collect();
        assert!(encode(many, Some("page-1")).is_err());
    }
}
