use super::{formats, tools};
use crate::{sketch, spaces::architecture::stencils::Library};
use gpui_flow::{Connection, FlowPoint, FlowState, NodeId};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;

#[derive(Clone, Copy, Serialize)]
pub(crate) struct ShapeEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub kind: &'static str,
    pub keywords: &'static str,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct LayoutNode {
    pub key: &'static str,
    pub kind: &'static str,
    pub label: &'static str,
    pub dx: f32,
    pub dy: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct LayoutEdge {
    pub from: &'static str,
    pub to: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<&'static str>,
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct LayoutEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub keywords: &'static str,
    pub nodes: &'static [LayoutNode],
    pub edges: &'static [LayoutEdge],
}

pub(crate) const SHAPES: &[ShapeEntry] = &[
    ShapeEntry {
        id: "rectangle",
        title: "Rectangle",
        subtitle: "Process or step box",
        kind: "rectangle",
        keywords: "box rect step process card",
        width: 160.0,
        height: 88.0,
    },
    ShapeEntry {
        id: "diamond",
        title: "Diamond",
        subtitle: "Decision or branch",
        kind: "diamond",
        keywords: "decision condition branch if",
        width: 160.0,
        height: 88.0,
    },
    ShapeEntry {
        id: "ellipse",
        title: "Ellipse",
        subtitle: "Start, end or state",
        kind: "ellipse",
        keywords: "oval circle start end state",
        width: 160.0,
        height: 88.0,
    },
    ShapeEntry {
        id: "triangle",
        title: "Triangle",
        subtitle: "Warning or delta",
        kind: "triangle",
        keywords: "delta warning pyramid",
        width: 160.0,
        height: 88.0,
    },
    ShapeEntry {
        id: "note",
        title: "Note",
        subtitle: "Text note at pointer",
        kind: "text",
        keywords: "text note comment label annotation sticky",
        width: 160.0,
        height: 44.0,
    },
    ShapeEntry {
        id: "frame",
        title: "Frame",
        subtitle: "Container with padding, title & reflow",
        kind: "Boundary",
        keywords: "frame boundary group container section box panel reflow",
        width: 360.0,
        height: 240.0,
    },
];

pub(crate) const LAYOUTS: &[LayoutEntry] = &[
    LayoutEntry {
        id: "flow-3",
        title: "3-step flow",
        subtitle: "Receive → Process → Done",
        keywords: "flow pipeline sequence steps workflow chain",
        nodes: &[
            LayoutNode {
                key: "a",
                kind: "rectangle",
                label: "Receive",
                dx: -320.0,
                dy: -44.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "b",
                kind: "rectangle",
                label: "Process",
                dx: -80.0,
                dy: -44.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "c",
                kind: "rectangle",
                label: "Done",
                dx: 160.0,
                dy: -44.0,
                width: 160.0,
                height: 88.0,
            },
        ],
        edges: &[
            LayoutEdge {
                from: "a",
                to: "b",
                label: None,
            },
            LayoutEdge {
                from: "b",
                to: "c",
                label: None,
            },
        ],
    },
    LayoutEntry {
        id: "decision",
        title: "Decision branch",
        subtitle: "Check? with Yes and No paths",
        keywords: "decision branch if else fork split condition",
        nodes: &[
            LayoutNode {
                key: "check",
                kind: "diamond",
                label: "Check?",
                dx: -210.0,
                dy: -44.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "yes",
                kind: "rectangle",
                label: "Continue",
                dx: 50.0,
                dy: -116.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "no",
                kind: "rectangle",
                label: "Fallback",
                dx: 50.0,
                dy: 28.0,
                width: 160.0,
                height: 88.0,
            },
        ],
        edges: &[
            LayoutEdge {
                from: "check",
                to: "yes",
                label: Some("Yes"),
            },
            LayoutEdge {
                from: "check",
                to: "no",
                label: Some("No"),
            },
        ],
    },
    LayoutEntry {
        id: "hub-spoke",
        title: "Hub and spoke",
        subtitle: "Central hub linked to three steps",
        keywords: "hub spoke star fanout broadcast",
        nodes: &[
            LayoutNode {
                key: "hub",
                kind: "ellipse",
                label: "Hub",
                dx: -210.0,
                dy: -44.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "n1",
                kind: "rectangle",
                label: "Service A",
                dx: 50.0,
                dy: -164.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "n2",
                kind: "rectangle",
                label: "Service B",
                dx: 50.0,
                dy: -44.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "n3",
                kind: "rectangle",
                label: "Service C",
                dx: 50.0,
                dy: 76.0,
                width: 160.0,
                height: 88.0,
            },
        ],
        edges: &[
            LayoutEdge {
                from: "hub",
                to: "n1",
                label: None,
            },
            LayoutEdge {
                from: "hub",
                to: "n2",
                label: None,
            },
            LayoutEdge {
                from: "hub",
                to: "n3",
                label: None,
            },
        ],
    },
    LayoutEntry {
        id: "grid-2x2",
        title: "2×2 grid",
        subtitle: "Four aligned cards in two rows",
        keywords: "grid matrix quadrant cards boxes four",
        nodes: &[
            LayoutNode {
                key: "tl",
                kind: "rectangle",
                label: "Top left",
                dx: -180.0,
                dy: -108.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "tr",
                kind: "rectangle",
                label: "Top right",
                dx: 20.0,
                dy: -108.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "bl",
                kind: "rectangle",
                label: "Bottom left",
                dx: -180.0,
                dy: 20.0,
                width: 160.0,
                height: 88.0,
            },
            LayoutNode {
                key: "br",
                kind: "rectangle",
                label: "Bottom right",
                dx: 20.0,
                dy: 20.0,
                width: 160.0,
                height: 88.0,
            },
        ],
        edges: &[],
    },
];

pub(crate) fn browser_catalog() -> serde_json::Value {
    json!({ "shapes": SHAPES, "layouts": LAYOUTS })
}

#[derive(Clone)]
pub(super) enum PaletteAction {
    Shape(&'static ShapeEntry),
    Layout(&'static LayoutEntry),
    Stencil {
        key: String,
        label: String,
        boundary: bool,
    },
}

pub(super) struct PaletteHit {
    pub category: &'static str,
    pub title: String,
    pub subtitle: String,
    pub action: PaletteAction,
}

pub(super) struct SlashState {
    pub anchor: FlowPoint,
    pub screen: (f32, f32),
    pub selected: usize,
}

struct Candidate {
    hit: PaletteHit,
    keywords: String,
    group: u8,
}

fn candidate(
    category: &'static str,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    keywords: impl Into<String>,
    group: u8,
    action: PaletteAction,
) -> Candidate {
    Candidate {
        hit: PaletteHit {
            category,
            title: title.into(),
            subtitle: subtitle.into(),
            action,
        },
        keywords: keywords.into(),
        group,
    }
}

fn shape_candidate(entry: &'static ShapeEntry) -> Candidate {
    candidate(
        "Shape",
        entry.title,
        entry.subtitle,
        entry.keywords,
        0,
        PaletteAction::Shape(entry),
    )
}

fn layout_candidate(entry: &'static LayoutEntry) -> Candidate {
    candidate(
        "Layout",
        entry.title,
        entry.subtitle,
        entry.keywords,
        1,
        PaletteAction::Layout(entry),
    )
}

fn c4_candidate(kind: &str, label: &str) -> Candidate {
    candidate(
        "C4",
        label,
        "C4 building block",
        kind,
        2,
        PaletteAction::Stencil {
            key: kind.into(),
            label: label.into(),
            boundary: false,
        },
    )
}

fn boundary_candidate() -> Candidate {
    candidate(
        "C4",
        "Boundary",
        "Container group frame",
        "boundary group container frame c4",
        2,
        PaletteAction::Stencil {
            key: "Boundary".into(),
            label: "Boundary".into(),
            boundary: true,
        },
    )
}

fn visio_candidate(key: &str, title: &str) -> Candidate {
    candidate(
        "Flow",
        title,
        "Flow shape",
        key,
        3,
        PaletteAction::Stencil {
            key: key.into(),
            label: title.into(),
            boundary: false,
        },
    )
}

fn stencil_candidate(id: &str, name: &str, family: &str) -> Candidate {
    candidate(
        "Stencil",
        name,
        family,
        "",
        4,
        PaletteAction::Stencil {
            key: id.into(),
            label: name.into(),
            boundary: false,
        },
    )
}

fn matches(candidate: &Candidate, tokens: &[String]) -> bool {
    let haystack = format!(
        "{} {} {} {}",
        candidate.hit.title, candidate.hit.subtitle, candidate.hit.category, candidate.keywords
    )
    .to_lowercase();
    tokens.iter().all(|token| haystack.contains(token))
}

/// Search shapes, starter layouts, built-in stencils and installed library icons.
pub(super) fn search(query: &str, library: &Library) -> Vec<PaletteHit> {
    let trimmed = query.trim().to_lowercase();
    if trimmed.is_empty() {
        let mut hits = Vec::with_capacity(12);
        for entry in SHAPES {
            hits.push(shape_candidate(entry).hit);
        }
        for entry in LAYOUTS {
            hits.push(layout_candidate(entry).hit);
        }
        for key in ["Person", "System", "Container"] {
            if let Some(&(kind, label)) = formats::C4.iter().find(|&&(k, _)| k == key) {
                hits.push(c4_candidate(kind, label).hit);
            }
        }
        return hits;
    }
    let tokens: Vec<String> = trimmed.split_whitespace().map(str::to_owned).collect();
    let first = &tokens[0];
    let mut candidates = Vec::new();
    for entry in SHAPES {
        candidates.push(shape_candidate(entry));
    }
    for entry in LAYOUTS {
        candidates.push(layout_candidate(entry));
    }
    for &(kind, label) in formats::C4 {
        candidates.push(c4_candidate(kind, label));
    }
    if !SHAPES.iter().any(|entry| entry.kind == "Boundary") {
        candidates.push(boundary_candidate());
    }
    for &(key, title) in formats::VISIO {
        if SHAPES.iter().any(|entry| entry.kind == key) {
            continue;
        }
        candidates.push(visio_candidate(key, title));
    }
    for (id, stencil) in library {
        candidates.push(stencil_candidate(
            id,
            &stencil.asset.name,
            &stencil.asset.family,
        ));
    }
    let mut ranked: Vec<(u8, u8, String, String, PaletteHit)> = candidates
        .into_iter()
        .filter(|candidate| matches(candidate, &tokens))
        .map(|candidate| {
            let title = candidate.hit.title.to_lowercase();
            let rank = if title.starts_with(&trimmed) {
                0
            } else if title
                .split_whitespace()
                .any(|word| word.starts_with(first.as_str()))
            {
                1
            } else if title.contains(&trimmed) {
                2
            } else {
                3
            };
            let subtitle = candidate.hit.subtitle.to_lowercase();
            (rank, candidate.group, title, subtitle, candidate.hit)
        })
        .collect();
    ranked.sort_by(|a, b| (a.0, a.1, &a.2, &a.3).cmp(&(b.0, b.1, &b.2, &b.3)));
    ranked
        .into_iter()
        .take(12)
        .map(|(_, _, _, _, hit)| hit)
        .collect()
}

/// Create a starter layout around `anchor` as one undoable edit.
pub(super) fn place_layout(
    s: &mut FlowState,
    layout: &LayoutEntry,
    anchor: FlowPoint,
    empty_sketch: bool,
) -> Vec<NodeId> {
    let sketch = if s.nodes.is_empty() {
        empty_sketch
    } else {
        sketch::active(s)
    };
    s.push_undo();
    for n in &mut s.nodes {
        n.selected = false;
    }
    for e in &mut s.edges {
        e.selected = false;
    }
    let mut ids: HashMap<&'static str, NodeId> = HashMap::new();
    let mut created = Vec::with_capacity(layout.nodes.len());
    for spec in layout.nodes {
        let id = s.unique_id("shape");
        let mut n = formats::card(&id, spec.label, spec.kind)
            .size(spec.width, spec.height)
            .sketch(sketch);
        n.position = FlowPoint::new(anchor.x + spec.dx, anchor.y + spec.dy);
        n.selected = true;
        s.nodes.push(n);
        ids.insert(spec.key, id.clone());
        created.push(id);
    }
    s.rebuild_lookup();
    for spec in layout.edges {
        let (Some(source), Some(target)) = (ids.get(spec.from), ids.get(spec.to)) else {
            continue;
        };
        let connection = Connection {
            source: source.clone(),
            target: target.clone(),
            source_handle: None,
            target_handle: None,
        };
        let edge_id = s.unique_id("link");
        let before = s.edges.len();
        if tools::append_link(s, &connection, edge_id, true)
            && let Some(edge) = s.edges.get_mut(before)
        {
            edge.sketch = sketch;
            if let Some(label) = spec.label {
                edge.label = Some(label.into());
            }
        }
    }
    created
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::architecture::stencils::{self, Asset};
    use gpui_flow::FlowState;

    // 1x1 transparent PNG, enough to register an installed stencil in the library.
    const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

    fn library_with_stencil(name: &str, family: &str) -> Library {
        let asset: Asset = serde_json::from_value(json!({
            "name": name,
            "family": family,
            "png": PIXEL,
        }))
        .unwrap();
        let (id, stencil) = stencils::load_asset(asset).unwrap();
        let mut library = Library::new();
        library.insert(id, stencil);
        library
    }

    #[test]
    fn search_ranks_shapes_layouts_c4_and_installed_stencils() {
        let library = library_with_stencil("S3 bucket", "AWS");
        let empty = search("", &library);
        assert_eq!(empty.len(), 13);
        assert_eq!(empty.iter().filter(|h| h.category == "Shape").count(), 6);
        assert_eq!(empty.iter().filter(|h| h.category == "Layout").count(), 4);
        assert!(empty.iter().any(|h| h.title == "Frame"));
        assert_eq!(
            empty
                .iter()
                .filter(|h| h.category == "C4")
                .map(|h| h.title.as_str())
                .collect::<Vec<_>>(),
            ["Person", "Software system", "Container"]
        );
        let boundary = search("boundary", &library);
        assert_eq!(boundary[0].title, "Frame");
        assert!(matches!(
            boundary[0].action,
            PaletteAction::Shape(entry) if entry.kind == "Boundary"
        ));

        let decision = search("dec", &library);
        assert_eq!(decision[0].title, "Decision branch");
        assert!(matches!(
            decision[0].action,
            PaletteAction::Layout(entry) if entry.id == "decision"
        ));

        let note = search("note", &library);
        assert!(note.iter().any(|hit| hit.title == "Note"));

        let aws = search("aws", &library);
        assert!(
            aws.iter()
                .any(|hit| hit.title == "S3 bucket" && hit.category == "Stencil")
        );

        assert!(search("zzzz-no-such-shape", &library).is_empty());
    }

    #[test]
    fn place_layout_creates_connected_shapes_in_one_undo_step() {
        for &(layout, expected_nodes, expected_edges) in &[
            ("flow-3", 3, 2),
            ("decision", 3, 2),
            ("hub-spoke", 4, 3),
            ("grid-2x2", 4, 0),
        ] {
            let entry = LAYOUTS.iter().find(|entry| entry.id == layout).unwrap();
            let mut state = FlowState::new(vec![], vec![]);
            let anchor = FlowPoint::new(40.0, -30.0);
            let created = place_layout(&mut state, entry, anchor, true);
            assert_eq!(created.len(), expected_nodes, "{layout} nodes");
            assert_eq!(state.nodes.len(), expected_nodes, "{layout} state nodes");
            assert_eq!(state.edges.len(), expected_edges, "{layout} edges");
            for (node, spec) in state.nodes.iter().zip(entry.nodes.iter()) {
                assert_eq!(node.label, spec.label);
                assert_eq!(formats::kind(node), spec.kind);
                assert_eq!(
                    node.position,
                    FlowPoint::new(anchor.x + spec.dx, anchor.y + spec.dy)
                );
                assert_eq!(node.dimensions(), (spec.width, spec.height));
                assert!(node.sketch);
                assert!(node.selected);
            }
            for edge in &state.edges {
                assert_eq!(edge.marker_end, crate::flow_space::ARROW_HEAD);
                assert!(edge.sketch);
                assert!(state.get_node(&edge.source).is_some());
                assert!(state.get_node(&edge.target).is_some());
            }
            if layout == "decision" {
                let labels: Vec<_> = state
                    .edges
                    .iter()
                    .map(|edge| edge.label.as_deref())
                    .collect();
                assert_eq!(labels, [Some("Yes"), Some("No")]);
                let check = state.nodes.iter().find(|n| n.label == "Check?").unwrap();
                assert!(state.edges.iter().all(|edge| edge.source == check.id));
            }
            assert!(state.undo());
            assert!(state.nodes.is_empty(), "{layout} undo nodes");
            assert!(state.edges.is_empty(), "{layout} undo edges");
        }
    }
}
