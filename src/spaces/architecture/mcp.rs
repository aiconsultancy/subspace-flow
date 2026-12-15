use super::{
    formats::{self, Drawing},
    paint,
    stencils::{self, Library},
};
use crate::mcp::{Edge, Node, color};
use gpui_flow::{FlowEdge, FlowPoint, FlowState};
use serde_json::{Value, json};

fn cloud() -> Result<Library, String> {
    stencils::cloud(false).map_err(|e| format!("Install Packs → Cloud in Draw first: {e}"))
}

fn kinds() -> impl Iterator<Item = &'static str> {
    formats::C4
        .iter()
        .chain(formats::VISIO)
        .chain(
            formats::BASIC
                .iter()
                .filter(|p| !formats::VISIO.iter().any(|v| v.0 == p.0)),
        )
        .map(|p| p.0)
        .chain(["Boundary"])
}

fn name(s: &stencils::Stencil) -> String {
    format!("{}:{}", s.asset.family, s.asset.name)
}

pub(crate) fn search(query: &str) -> Result<Value, String> {
    let q = query.to_lowercase();
    let mut names: Vec<_> = kinds().map(str::to_owned).collect();
    if !q.trim().is_empty() {
        names.extend(cloud()?.values().map(name));
    }
    names.retain(|n| q.split_whitespace().all(|w| n.to_lowercase().contains(w)));
    // The Azure pack repeats services under IoT and their primary category.
    names.sort_by_key(|n| {
        let secondary = n.starts_with("AZURE iot:") && !n.starts_with("AZURE iot:iot ");
        let branded = n.starts_with("AZURE analytics:azure ");
        (secondary, !branded, n.len(), n.clone())
    });
    Ok(json!({"total":names.len(),"kinds":&names[..names.len().min(40)]}))
}

pub(crate) fn build(
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    mut lib: Library,
) -> Result<Vec<u8>, String> {
    let mut loaded = false;
    let mut cards = Vec::new();
    for n in nodes {
        let kind = n.kind.as_deref().unwrap_or("System");
        let icon = kind.contains(':');
        let key = if icon {
            let find = |lib: &Library| {
                lib.iter()
                    .find(|(_, s)| name(s).eq_ignore_ascii_case(kind))
                    .map(|(k, _)| k.clone())
            };
            if !loaded && find(&lib).is_none() {
                lib.extend(cloud()?);
                loaded = true;
            }
            find(&lib).ok_or_else(||format!("Unknown stencil {kind}. Search architecture_read with action stencils and copy a returned kind."))?
        } else {
            kinds()
                .find(|k| k.eq_ignore_ascii_case(kind))
                .ok_or_else(|| format!("Unknown shape {kind}; use architecture_read stencils"))?
                .to_owned()
        };
        let mut card = formats::card(&n.id, &n.label, &key).size(
            n.width.unwrap_or(if icon { 144. } else { 176. }),
            n.height.unwrap_or(if icon { 96. } else { 88. }),
        );
        card.position = FlowPoint::new(
            n.x.ok_or("Provide x for every node")?,
            n.y.ok_or("Provide y for every node")?,
        );
        card.parent_id = n.parent.map(Into::into);
        card.stroke_color = n.stroke.as_deref().map(color).transpose()?;
        card.fill_color = n.fill.as_deref().map(color).transpose()?;
        card.sketch = n.sketch;
        cards.push(card);
    }
    let mut links = Vec::new();
    for (i, e) in edges.into_iter().enumerate() {
        let mut link = FlowEdge::new(format!("edge-{i}"), e.from, e.to).floating(true);
        formats::connector(&mut link);
        link.color = e.color.as_deref().map(color).transpose()?;
        link.sketch = e.sketch;
        link.label = e.label.map(Into::into);
        links.push(link);
    }
    let mut state = FlowState::new(cards, links);
    super::fit(&mut state);
    let mut drawing = Drawing::snapshot(&state, &lib);
    drawing.graph.validate()?;
    let parents: std::collections::HashMap<_, _> = drawing
        .graph
        .nodes
        .iter()
        .map(|n| (n.id.clone(), n.parent_id.clone()))
        .collect();
    for n in &mut drawing.graph.nodes {
        if formats::kind(n) == "Boundary" {
            let mut parent = n.parent_id.as_ref();
            let mut z = -33;
            while let Some(id) = parent {
                z += 1;
                parent = parents[id].as_ref();
            }
            n.z_index = z;
        }
    }
    drawing.encode().map(String::into_bytes)
}

pub(crate) fn save(
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    old: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    let lib = old
        .map(Drawing::decode)
        .transpose()?
        .map(|(_, lib)| lib)
        .unwrap_or_default();
    build(nodes, edges, lib)
}

pub(crate) fn open(drawing: &crate::diagram::Diagram, export: bool) -> Result<Value, String> {
    let lib = &drawing.assets;
    if export {
        return paint::svg(&drawing.state, lib).map(Value::String);
    }
    Ok(crate::mcp::inspect(&drawing.state, |n| {
        let k = formats::kind(n);
        lib.get(k).map(name).unwrap_or_else(|| k.to_owned())
    }))
}
