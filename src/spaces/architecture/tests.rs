use super::{FlowState, SAMPLE, card, formats, kind, paint, stencils};
use gpui_flow::MarkerType;

#[test]
fn cycle_preserves_connected_step_and_round_trips_through_drawing_and_svg() {
    use super::direct::{Direction, cycle_shape, extend_flow};
    let mut step = card("step", "Valid?", "rectangle")
        .size(190., 110.)
        .sketch(true);
    step.selected = true;
    step.position.x = 300.;
    step.stroke_color = Some(0x147565);
    step.shape_style.stroke_width = Some(3);
    let mut edge = gpui_flow::FlowEdge::new("link", "start", "step");
    edge.floating = true;
    edge.label = Some("request".into());
    let mut state = FlowState::new(
        vec![card("start", "Receive", "rectangle"), step],
        vec![edge],
    );
    assert!(cycle_shape(&mut state, false));
    assert_eq!(state.undo_depth(), 1);
    let lib = stencils::Library::new();
    let json = formats::Drawing::snapshot(&state, &lib).encode().unwrap();
    let (doc, lib) = formats::Drawing::decode(json.as_bytes()).unwrap();
    let n = &doc.nodes[1];
    assert_eq!(kind(n), "diamond");
    assert_eq!(n.label, "Valid?");
    assert_eq!(n.position.x, 300.);
    assert_eq!(n.dimensions(), (190., 110.));
    assert_eq!(n.fill_color, Some(paint::color("rectangle")));
    assert_eq!(n.stroke_color, Some(0x147565));
    assert_eq!(n.shape_style.stroke_width, Some(3));
    assert!(n.sketch);
    assert_eq!(doc.edges[0].target, n.id);
    assert_eq!(doc.edges[0].label.as_deref(), Some("request"));
    let scene = paint::fragment(n, &lib);
    assert!(scene.contains("M95 3 187 55 95 107 3 55Z"));
    assert!(paint::svg(&state, &lib).unwrap().contains(&scene));
    assert!(state.undo());
    assert_eq!(kind(&state.nodes[1]), "rectangle");
    assert_eq!(state.nodes[1].fill_color, None);
    assert!(state.redo());
    let next = extend_flow(&mut state, Direction::Right, None).unwrap();
    assert_eq!(kind(state.get_node(&next).unwrap()), "diamond");
}

#[test]
fn cycle_wraps_both_ways_and_ignores_other_selections() {
    use super::direct::cycle_shape;
    let mut node = card("a", "", "rectangle");
    node.selected = true;
    node.fill_color = Some(0xabcdef);
    let mut state = FlowState::new(vec![node], vec![]);
    for (backwards, expected) in [
        (true, "triangle"),
        (false, "rectangle"),
        (false, "diamond"),
        (false, "ellipse"),
    ] {
        assert!(cycle_shape(&mut state, backwards));
        assert_eq!(kind(&state.nodes[0]), expected);
        assert_eq!(state.nodes[0].fill_color, Some(0xabcdef));
    }
    for k in ["text", "System", "Boundary", "cloud"] {
        state.nodes[0].node_type = Some(k.into());
        assert!(!cycle_shape(&mut state, false));
    }
    state.nodes[0].node_type = Some("ellipse".into());
    let mut other = card("b", "", "diamond");
    other.selected = true;
    state.nodes.push(other);
    assert!(!cycle_shape(&mut state, true));
    assert_eq!(state.undo_depth(), 4);
}

#[test]
fn reopened_shape_style_reaches_browser_and_svg_without_fading_text() {
    for sketch in [false, true] {
        let mut n = card("review", "Review", "rectangle")
            .size(260., 140.)
            .sketch(sketch);
        n.shape_style = gpui_flow::ShapeStyle {
            stroke_width: Some(5),
            opacity: 75,
            radius: Some(32),
        };
        let state = FlowState::new(vec![n], vec![]);
        let json = formats::Drawing::snapshot(&state, &stencils::Library::new())
            .encode()
            .unwrap();
        let (doc, lib) = formats::Drawing::decode(json.as_bytes()).unwrap();
        let reopened = FlowState::new(doc.nodes, doc.edges);
        let scene = paint::fragment(&reopened.nodes[0], &lib);
        assert!(scene.contains(r#"stroke-width="5""#));
        assert!(scene.contains(r#"<g opacity="0.75"><path d="M35 3H"#));
        assert!(scene.contains("</g></g><text"));
        assert!(paint::svg(&reopened, &lib).unwrap().contains(&scene));
    }
}

#[test]
fn insertion_opens_a_tight_column_in_reverse_and_undo_restores_both_endpoints() {
    use gpui_flow::{FlowEdge, FlowPoint};
    let mut bottom = card("a", "Receive", "rectangle");
    bottom.position.y = 152.;
    let top = card("b", "Send", "rectangle");
    let mut edge = FlowEdge::new("request", "a", "b");
    edge.floating = true;
    let mut state = FlowState::new(vec![bottom, top], vec![edge]);
    let mut decision = card("d", "Valid?", "diamond");
    decision.position.y = 76.;
    super::tools::place_shape(&mut state, decision, false);
    assert_eq!(state.edges.len(), 2);
    assert_eq!(state.nodes[0].position.y, 196.);
    assert_eq!(state.nodes[1].position.y, -44.);
    assert_eq!(state.edges[0].target, "d");
    assert_eq!(state.edges[1].target, "b");
    let json = formats::Drawing::snapshot(&state, &stencils::Library::new())
        .encode()
        .unwrap();
    let (doc, lib) = formats::Drawing::decode(json.as_bytes()).unwrap();
    let reopened = FlowState::new(doc.nodes, doc.edges);
    assert_eq!(reopened.edges[1].source, "d");
    assert_eq!(reopened.nodes[0].position.y, 196.);
    let svg = paint::svg(&reopened, &lib).unwrap();
    assert!(svg.contains(&paint::fragment(&reopened.nodes[2], &lib)));
    assert!(state.undo());
    assert_eq!(state.nodes.len(), 2);
    assert_eq!(state.nodes[0].position, FlowPoint::new(0., 152.));
    assert_eq!(state.nodes[1].position, FlowPoint::default());
    assert_eq!(state.edges.len(), 1);
}

#[test]
fn drag_insertion_respects_bypass_collisions_and_existing_connections() {
    use super::insertion::drag_plan;
    use gpui_flow::{DragState, FlowEdge, FlowPoint};
    let a = card("a", "Receive", "rectangle");
    let mut b = card("b", "Send", "rectangle");
    b.position.x = 240.;
    let mut d = card("d", "Valid?", "diamond");
    d.position.x = 120.;
    d.dragging = true;
    let mut edge = FlowEdge::new("request", "a", "b");
    edge.floating = true;
    let mut state = FlowState::new(vec![a, b, d], vec![edge]);
    state.drag_state = Some(DragState {
        origin_mouse: (0., 0.),
        node_origins: vec![("d".into(), FlowPoint::new(120., 200.))],
    });
    assert!(drag_plan(&state, true).is_none());
    assert!(drag_plan(&state, false).is_some());
    state.nodes[0].draggable = false;
    assert!(drag_plan(&state, false).is_none());
    state.nodes[0].draggable = true;
    let mut obstacle = card("other", "", "rectangle");
    obstacle.position.x = -200.;
    state.nodes.push(obstacle);
    assert!(drag_plan(&state, false).is_none());
    state.nodes.pop();
    state.edges[0].waypoints.push(FlowPoint::new(208., 44.));
    assert!(drag_plan(&state, false).is_none());
    state.edges[0].waypoints.clear();
    state.edges.push(FlowEdge::new("existing", "a", "d"));
    assert!(drag_plan(&state, false).is_none());
    state.edges.pop();
    state
        .drag_state
        .as_mut()
        .unwrap()
        .node_origins
        .push(("a".into(), FlowPoint::default()));
    assert!(drag_plan(&state, false).is_none());
    assert_eq!(state.undo_depth(), 0);
}

#[test]
fn insertion_makes_room_for_the_incoming_label_without_moving_pinned_shapes() {
    use gpui_flow::FlowEdge;
    for pinned in [false, true] {
        let mut source = card("a", "Review", "rectangle").size(230., 100.);
        source.draggable = !pinned;
        let mut target = card("b", "Dispatch", "rectangle").size(230., 100.);
        target.position.x = 542.;
        let edge = FlowEdge::new("link", "a", "b").floating(true).label("Paid");
        let mut state = FlowState::new(vec![source, target], vec![edge]);
        let mut step = card("c", "Verify", "rectangle").size(160., 100.);
        step.position.x = 306.;
        super::tools::place_shape(&mut state, step, false);
        assert_eq!(state.edges.len(), 2);
        if pinned {
            assert_eq!(state.nodes[0].position.x, 0.);
        } else {
            assert!(state.nodes[0].position.x < 0.);
        }
        assert_eq!(state.nodes[1].position.x, 542.);
        assert!(state.undo());
        assert_eq!(state.nodes[0].position.x, 0.);
    }
}

#[test]
fn inserting_a_decision_keeps_the_original_label_once_and_undo_rejoins_the_link() {
    use gpui_flow::{FlowEdge, FlowPoint};
    let a = card("a", "Receive", "rectangle");
    let mut b = card("b", "Send", "ellipse");
    b.position.x = 700.;
    let mut edge = FlowEdge::new("request", "a", "b");
    edge.floating = true;
    edge.dashed = true;
    edge.color = Some(0x334455);
    edge.label = Some("approved".into());
    let mut state = FlowState::new(vec![a, b], vec![edge]);
    let mut decision = card("d", "", "diamond");
    decision.position.x = 350.;
    super::tools::place_shape(&mut state, decision, false);
    assert_eq!(state.edges.len(), 2);
    assert_eq!(state.edges[0].target, "d");
    assert_eq!(state.edges[0].label.as_deref(), Some("approved"));
    assert_eq!(state.edges[1].source, "d");
    assert_eq!(state.edges[1].target, "b");
    assert!(state.edges[1].label.is_none());
    assert!(
        state
            .edges
            .iter()
            .all(|e| e.color == Some(0x334455) && e.dashed)
    );
    assert!(state.undo());
    assert_eq!(state.nodes.len(), 2);
    assert_eq!(state.edges.len(), 1);
    assert_eq!(state.edges[0].target, "b");
    super::eraser::erase(
        &mut state,
        &[FlowPoint::new(360., 0.), FlowPoint::new(360., 100.)],
        false,
    );
    assert!(state.edges.is_empty());
    assert_eq!(state.nodes.len(), 2);
    assert!(state.undo());
    assert_eq!(state.edges[0].id, "request");
}

#[test]
fn extending_a_flow_avoids_occupied_space_and_undo_removes_the_link_too() {
    let mut start = card("start", "Start", "rectangle").sketch(true);
    start.selected = true;
    let mut other = card("other", "Busy", "ellipse");
    other.position.x = 240.;
    let mut state = FlowState::new(vec![start, other], vec![]);
    let next =
        super::direct::extend_flow(&mut state, super::direct::Direction::Right, Some("diamond"))
            .unwrap();
    assert_eq!(kind(state.get_node(&next).unwrap()), "diamond");
    assert!(state.get_node(&next).unwrap().position.y >= 88.);
    assert_eq!(state.edges[0].target, next);
    assert!(state.edges[0].sketch && state.edges[0].floating);
    assert!(state.undo());
    assert!(state.edges.is_empty());
    assert_eq!(state.nodes.len(), 2);
}

#[test]
fn branching_preserves_style_zoom_and_direction_without_overlapping_siblings() {
    use super::direct::{Direction, extend_flow};
    let mut start = card("start", "Receive", "diamond").size(210., 94.);
    start.selected = true;
    start.fill_color = Some(0xffedb5);
    start.shape_style.stroke_width = Some(5);
    let mut state = FlowState::new(vec![start], vec![]);
    state.viewport.zoom = 1.5;
    for direction in [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Down,
    ] {
        let next = extend_flow(&mut state, direction, None).unwrap();
        let n = state.get_node(&next).unwrap();
        assert_eq!(n.fill_color, Some(0xffedb5));
        assert_eq!(n.shape_style.stroke_width, Some(5));
        assert_eq!(n.dimensions(), (210., 94.));
        assert_eq!(state.viewport.zoom, 1.5);
        match direction {
            Direction::Up => assert!(n.position.y < -94.),
            Direction::Down => assert!(n.position.y > 94.),
            Direction::Left => assert!(n.position.x < -210.),
            Direction::Right => unreachable!(),
        }
        for n in &mut state.nodes {
            n.selected = n.id == "start";
        }
    }
    assert!(state.nodes[4].position.x >= 210.);
    assert!(state.edges.iter().all(|e| e.source == "start"));
    state.nodes[1].selected = true;
    assert!(extend_flow(&mut state, Direction::Right, None).is_none());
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
    let super::files::Opened::Drawing(decoded, None) =
        super::files::open_path(&path, false).unwrap()
    else {
        panic!("expected editable SVG")
    };
    std::fs::remove_file(path).unwrap();
    let copy = decoded.graph;
    let embedded = decoded.assets;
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

#[test]
fn reveal_dock_uses_edge_trigger_and_stay_open_hysteresis() {
    use super::reveal_dock;
    assert!(reveal_dock(false, 0.0, false));
    assert!(reveal_dock(false, 18.0, false));
    assert!(!reveal_dock(false, 18.01, false));
    assert!(!reveal_dock(false, 25.0, false));
    assert!(!reveal_dock(false, -1.0, false));
    assert!(!reveal_dock(false, 76.0, false));
    assert!(reveal_dock(true, 0.0, false));
    assert!(reveal_dock(true, 19.0, false));
    assert!(reveal_dock(true, 25.0, false));
    assert!(reveal_dock(true, 76.0, false));
    assert!(!reveal_dock(true, 76.01, false));
    assert!(!reveal_dock(true, 77.0, false));
    assert!(!reveal_dock(true, -0.1, false));
    assert!(!reveal_dock(false, 76.0, true));
    assert!(reveal_dock(true, 0.0, true));
    assert!(reveal_dock(true, 76.0, true));
    assert!(reveal_dock(true, 106.0, true));
    assert!(reveal_dock(true, 122.0, true));
    assert!(!reveal_dock(true, 122.01, true));
    assert!(!reveal_dock(true, 123.0, true));
    assert!(!reveal_dock(true, -0.1, true));
}

#[test]
fn reveal_dock_with_defaults_keeps_dock_open_while_popover_is_reachable() {
    use super::reveal_dock_with_defaults;
    assert!(reveal_dock_with_defaults(true, 200.0, true, true));
    assert!(reveal_dock_with_defaults(true, 260.0, true, true));
    assert!(!reveal_dock_with_defaults(true, 260.01, true, true));
    assert!(!reveal_dock_with_defaults(true, 130.0, true, false));
    assert!(reveal_dock_with_defaults(false, 10.0, true, true));
    assert!(!reveal_dock_with_defaults(false, 200.0, true, true));
}

#[test]
fn restore_focus_panels_restores_saved_state_or_keeps_current() {
    use super::restore_focus_panels;
    assert_eq!(
        restore_focus_panels((false, false), Some((true, true))),
        (true, true)
    );
    assert_eq!(
        restore_focus_panels((true, false), Some((false, true))),
        (false, true)
    );
    assert_eq!(restore_focus_panels((true, true), None), (true, true));
    assert_eq!(restore_focus_panels((false, true), None), (false, true));
}
