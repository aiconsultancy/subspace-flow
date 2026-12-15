use super::{FlowState, SAMPLE, card, formats, kind, paint, stencils};
use gpui_flow::MarkerType;

#[test]
fn extending_a_flow_avoids_occupied_space_and_undo_removes_the_link_too() {
    let mut start = card("start", "Start", "rectangle").sketch(true);
    start.selected = true;
    let mut other = card("other", "Busy", "ellipse");
    other.position.x = 240.;
    let mut state = FlowState::new(vec![start, other], vec![]);
    let next = super::direct::extend_flow(&mut state).unwrap();
    assert!(state.get_node(&next).unwrap().position.y >= 88.);
    assert_eq!(state.edges[0].target, next);
    assert!(state.edges[0].sketch && state.edges[0].floating);
    assert!(state.undo());
    assert!(state.edges.is_empty());
    assert_eq!(state.nodes.len(), 2);
}

#[test]
fn sketch_round_trip_keeps_contours_connections_and_undo() {
    let graph = formats::parse(SAMPLE).unwrap();
    let mut state = FlowState::new(graph.nodes, graph.edges);
    let lib = stencils::Library::new();
    let clean = paint::svg(&state, &lib).unwrap();
    crate::sketch::toggle(&mut state);
    let svg = paint::svg(&state, &lib).unwrap();
    let xml = roxmltree::Document::parse(&svg).unwrap();
    assert!(
        xml.descendants()
            .filter(|n| n.attribute("stroke-linejoin") == Some("round"))
            .count()
            >= state.nodes.len() * 2
    );
    let bytes = formats::Drawing::snapshot(&state, &lib).encode().unwrap();
    let (copy, _) = formats::Drawing::decode(bytes.as_bytes()).unwrap();
    assert!(copy.edges.iter().all(|e| e.sketch));
    assert!(copy.nodes.iter().all(|n| n.sketch));
    assert!(state.undo());
    assert_eq!(paint::svg(&state, &lib).unwrap(), clean);
}

#[test]
fn c4_groups_and_cross_boundary_links_survive_both_languages() {
    let graph = formats::parse(SAMPLE).unwrap();
    assert_eq!(graph.nodes.len(), 6);
    assert_eq!(graph.edges.len(), 4);
    assert_eq!(
        graph.nodes.iter().filter(|n| n.parent_id.is_some()).count(),
        3
    );
    let state = FlowState::new(graph.nodes, graph.edges);
    for c4 in [true, false] {
        let source = formats::source(&state, c4);
        let copy = formats::parse(&source).unwrap_or_else(|e| panic!("{e}\n{source}"));
        assert_eq!(copy.nodes.len(), 6, "{source}");
        assert_eq!(copy.edges.len(), 4, "{source}");
        assert_eq!(
            copy.nodes.iter().filter(|n| n.parent_id.is_some()).count(),
            3,
            "{source}"
        );
        assert!(
            copy.edges
                .iter()
                .any(|e| e.label.as_deref() == Some("Charges"))
        );
        if c4 {
            assert!(
                copy.nodes
                    .iter()
                    .any(|n| kind(n) == "ContainerDb" && n.label.contains("PostgreSQL"))
            );
        }
    }
}
#[test]
fn d2_nested_shapes_direction_and_style() {
    let graph=formats::parse("infra: {api: Web; db: Orders {shape: cylinder; style.fill: \"#2244aa\"}}\nclient <-> infra.api: HTTPS\ninfra.api -> infra.db: Query").unwrap();
    let db = graph.nodes.iter().find(|n| n.label == "Orders").unwrap();
    assert_eq!(kind(db), "cylinder");
    assert_eq!(db.fill_color, Some(0x2244aa));
    assert_eq!(db.parent_id.as_deref(), Some("infra"));
    assert_eq!(graph.edges[0].marker_start, MarkerType::ArrowClosed);
    assert!(formats::parse("bad: {").is_err());
    assert!(formats::parse("C4Context\nSystem(a,\"A\")\nRel(a,missing,\"Uses\")").is_err());
}
#[test]
fn editable_drawing_embeds_custom_svg_without_external_files() {
    let raw=br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><circle cx="50" cy="50" r="35"/></svg>"#;
    let path = std::env::temp_dir().join(format!("architecture-{}.svg", std::process::id()));
    std::fs::write(&path, raw).unwrap();
    let library = stencils::import(&path).unwrap();
    let key = library.first_key_value().unwrap().0;
    let state = FlowState::new(vec![card("a", "Custom & <shape>", key)], vec![]);
    let svg = paint::svg(&state, &library).unwrap();
    roxmltree::Document::parse(&svg).unwrap();
    std::fs::write(&path, &svg).unwrap();
    let super::files::Opened::Drawing(copy, embedded, None) =
        super::files::open_path(&path, false).unwrap()
    else {
        panic!("expected editable SVG")
    };
    std::fs::remove_file(path).unwrap();
    assert!(embedded.contains_key(kind(&copy.nodes[0])));
    assert!(svg.contains("data:image/png;base64,"));
    assert!(svg.contains("Custom &amp; &lt;shape&gt;"));
    let native = formats::Drawing::snapshot(&state, &library)
        .encode()
        .unwrap();
    let (g, icons) = formats::Drawing::decode(native.as_bytes()).unwrap();
    assert!(icons.contains_key(kind(&g.nodes[0])));
}
#[test]
#[ignore = "pass a real Visio file in FLOW_STENCIL"]
fn actual_visio_masters() {
    let path = std::path::PathBuf::from(std::env::var_os("FLOW_STENCIL").unwrap());
    let shapes = stencils::import(&path).unwrap();
    eprintln!(
        "{} masters: {:?}",
        shapes.len(),
        shapes
            .values()
            .take(4)
            .map(|s| &s.asset.name)
            .collect::<Vec<_>>()
    );
    assert!(!shapes.is_empty());
}
#[test]
#[ignore = "downloads the pinned 33 MiB icon collection"]
fn install_cloud_pack_and_reopen() {
    let installed = stencils::cloud(true).unwrap();
    for family in ["AWS ", "AZURE ", "GCP ", "K8S "] {
        assert!(
            installed
                .values()
                .any(|s| s.asset.family.starts_with(family))
        );
    }
    eprintln!("{} unique cloud shapes", installed.len());
    assert_eq!(installed.len(), stencils::cloud(false).unwrap().len());
}

#[test]
#[ignore = "downloads and checks each optional pack including Visio"]
fn install_extra_packs() {
    for p in stencils::PACKS {
        let lib = p.install().unwrap_or_else(|e| panic!("{}: {e}", p.name));
        eprintln!("{}: {}", p.name, lib.len());
        assert_eq!(lib.len(), stencils::cached(p.key).unwrap().len());
    }
}
