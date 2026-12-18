use crate::{
    diagram::{Board, Diagram},
    spaces::{
        architecture::{
            CYCLE,
            brush::Appearance,
            eraser,
            formats::{BASIC, card, kind},
            ink, notes, paint, palette, recognition,
        },
        mindmap,
    },
};
use serde_json::{Value, json};

pub fn connections(diagram: &Diagram) -> String {
    diagram
        .state
        .export_svg_transparent(false, |_| Some(String::new()))
}

pub(crate) fn trunks(diagram: &Diagram) -> Vec<Value> {
    gpui_flow::edges::detect_trunks(&diagram.state)
        .into_iter()
        .map(|trunk| {
            let count = trunk.edge_ids.len();
            json!({
                "id": trunk.id,
                "edgeIds": trunk.edge_ids,
                "expanded": trunk.expanded,
                "count": count,
                "badge": {"x": trunk.badge_center.x, "y": trunk.badge_center.y},
                "bidirectional": trunk.bidirectional,
            })
        })
        .collect()
}

pub fn highlight(diagram: &mut Diagram, id: &str) -> Option<Value> {
    let state = &mut diagram.state;
    let index = state
        .edges
        .iter()
        .position(|e| e.id.as_ref() == id && e.selectable && !e.hidden && !e.temporary)?;
    let (x, y) = gpui_flow::edges::compute_edge_label_position(state, &state.edges[index])?;
    let center = state.viewport.screen_to_flow(x, y);
    let edge = &state.edges[index];
    let endpoints = if !state.is_edge_proxied(edge) && crate::diagram::reconnectable(edge) {
        let ((sx, sy), _, (tx, ty), _) = gpui_flow::edges::resolved_edge_endpoints(state, edge)?;
        Some(
            json!({"source":state.viewport.screen_to_flow(sx,sy),"target":state.viewport.screen_to_flow(tx,ty)}),
        )
    } else {
        None
    };
    let labels: Vec<Value> = gpui_flow::edges::layout_edge_labels(state)
        .into_iter()
        .filter(|label| label.edge_id.as_ref() == id)
        .map(|label| {
            let (target_id, ox, oy) = match &label.target {
                gpui_flow::EdgeLabelTarget::Primary => {
                    let (ox, oy) = edge
                        .label_placement
                        .map_or((0.0, 0.0), |p| (p.offset_x, p.offset_y));
                    ("primary".to_owned(), ox, oy)
                }
                gpui_flow::EdgeLabelTarget::Extra(extra_id) => {
                    let (ox, oy) = edge
                        .extra_labels
                        .iter()
                        .find(|extra| extra.id == *extra_id)
                        .map_or((0.0, 0.0), |extra| (extra.offset_x, extra.offset_y));
                    (extra_id.to_string(), ox, oy)
                }
            };
            json!({
                "id": target_id,
                "text": label.text.as_ref(),
                "x": label.center.x,
                "y": label.center.y,
                "t": label.t,
                "offset_x": ox,
                "offset_y": oy,
            })
        })
        .collect();
    let edge = &mut state.edges[index];
    let original = (edge.color, edge.stroke_width);
    edge.color = Some(0x00877c);
    edge.stroke_width = Some(edge.stroke_width.unwrap_or(2.) + 1.);
    let svg = connections(diagram);
    let edge = &mut diagram.state.edges[index];
    (edge.color, edge.stroke_width) = original;
    Some(json!({"id":id,"center":center,"endpoints":endpoints,"labels":labels,"svg":svg}))
}

pub(crate) fn link_editable(n: &gpui_flow::FlowNode) -> bool {
    !n.locked && !n.hidden && !n.user_hidden && n.stroke_points.is_empty()
}

pub(crate) fn versions_json(diagram: &Diagram) -> Value {
    Value::Array(
        diagram
            .state
            .version_snapshots
            .iter()
            .map(|snapshot| {
                json!({
                    "id": snapshot.id,
                    "label": snapshot.label,
                    "createdAt": snapshot.created_at,
                    "trigger": snapshot.trigger,
                    "nodeCount": snapshot.nodes.len(),
                    "edgeCount": snapshot.edges.len(),
                    "style": snapshot.style.id(),
                    "designSystemPreset": snapshot.design_system.preset.id(),
                })
            })
            .collect(),
    )
}

pub fn pages_json(diagram: &Diagram) -> Value {
    Value::Array(
        diagram
            .pages
            .iter()
            .map(|page| {
                let node_count = if page.id == diagram.active_page {
                    diagram.state.nodes.len()
                } else {
                    page.graph.nodes.len()
                };
                json!({"id":page.id,"name":page.name,"nodeCount":node_count})
            })
            .collect(),
    )
}

fn page_names(diagram: &Diagram) -> std::collections::HashMap<String, String> {
    diagram
        .pages
        .iter()
        .map(|page| (page.id.clone(), page.name.clone()))
        .collect()
}

pub(crate) fn ports_editable(n: &gpui_flow::FlowNode) -> bool {
    !n.locked
        && !n.hidden
        && !n.user_hidden
        && kind(n) != "Boundary"
        && n.stroke_points.is_empty()
        && !kind(n).starts_with("icon:")
}

pub(crate) fn frame_json(n: &gpui_flow::FlowNode) -> Value {
    json!({
        "padding": n.frame_style.padding,
        "gap": n.frame_style.gap,
        "title": n.frame_style.title,
        "background": n.frame_style.background,
        "reflow": n.frame_style.reflow,
        "fill": n.fill_color,
        "stroke": n.stroke_color,
    })
}

pub(crate) fn boundary_resize_json(n: &gpui_flow::FlowNode) -> Option<Value> {
    (kind(n) == "Boundary" && !n.locked && !n.hidden && n.resizable).then(|| {
        json!({
            "minWidth": n.min_width.unwrap_or(gpui_flow::MIN_FRAME_WIDTH),
            "minHeight": n.min_height.unwrap_or(gpui_flow::MIN_FRAME_HEIGHT),
            "maxWidth": n.max_width,
            "maxHeight": n.max_height,
            "ratio": false,
        })
    })
}

pub fn shape_templates(diagram: &Diagram) -> Value {
    let doc_style = diagram.state.active_visual_style();
    let design_system = &diagram.state.design_system;
    let mut shapes = serde_json::Map::new();
    for &(kind, _) in BASIC {
        let n = card(kind, "", kind).size(160., 88.);
        if let Some(style) = Appearance::read(&n) {
            shapes.insert(
                kind.into(),
                json!({
                    "appearance": style,
                    "resolved": style.resolved(&n),
                    "symbol": symbol(
                        &n,
                        paint::fragment_with_pages_with_design(
                            &n,
                            &diagram.assets,
                            0,
                            0,
                            None,
                            doc_style,
                            design_system,
                        ),
                    ),
                }),
            );
        }
    }
    Value::Object(shapes)
}

pub fn describe(diagram: &Diagram, name: &str) -> Value {
    describe_with_workspace(diagram, name, &gpui_flow::ToolDefaults::default())
}

pub(crate) fn describe_with_workspace(
    diagram: &Diagram,
    name: &str,
    workspace_defaults: &gpui_flow::ToolDefaults,
) -> Value {
    let state = &diagram.state;
    let doc_style = state.active_visual_style();
    let names = page_names(diagram);
    let mut graph = diagram.describe(name);
    graph["pages"] = pages_json(diagram);
    graph["activePage"] = json!(diagram.active_page);
    graph["maxPages"] = json!(gpui_flow::MAX_PAGES);
    graph["components"] = json!(state.components);
    graph["maxComponents"] = json!(gpui_flow::MAX_COMPONENTS);
    if diagram.board == Board::Architecture {
        graph["toolDefaults"] = serde_json::to_value(&state.tool_defaults).unwrap();
        graph["workspaceDefaults"] = serde_json::to_value(workspace_defaults).unwrap();
        graph["resolvedDefaults"] = serde_json::to_value(gpui_flow::ToolDefaults::resolve(
            workspace_defaults,
            &state.tool_defaults,
        ))
        .unwrap();
        graph["versions"] = versions_json(diagram);
        graph["maxVersions"] = json!(gpui_flow::MAX_VERSION_SNAPSHOTS);
        graph["shapeCycle"] = json!(CYCLE);
        graph["semanticZoom"] = json!({
            "systemMax": gpui_flow::SEMANTIC_SYSTEM_MAX_ZOOM,
            "serviceMax": gpui_flow::SEMANTIC_SERVICE_MAX_ZOOM,
        });
        graph["pencil"] = json!({"padding":ink::PADDING,"arrowPadding":ink::ARROW_PADDING,"maxPoints":ink::MAX_POINTS,"eraserRadius":eraser::RADIUS,
            "holdMs":recognition::HOLD_MS,"slop":recognition::SLOP,
            "close":recognition::CLOSE,"minSamples":recognition::MIN_SAMPLES});
        graph["bendOffset"] = json!(crate::flow_space::BEND_OFFSET_PX);
        graph["arrowHead"] = json!(crate::flow_space::ARROW_HEAD);
        graph["markers"] = json!(crate::flow_space::MARKER_CYCLE);
        graph["cardinalities"] = json!(gpui_flow::CARDINALITY_CYCLE);
        graph["routes"] = json!({"Straight":gpui_flow::EdgeType::Straight,"Elbow":crate::flow_space::ELBOW,"Curve":gpui_flow::EdgeType::SimpleBezier});
        graph["palette"] = palette::browser_palette(state);
        graph["slash"] = crate::spaces::architecture::slash::browser_catalog();
        graph["radial"] = crate::spaces::architecture::radial::browser_catalog();
        graph["taskTray"] = crate::spaces::architecture::task_tray::browser_catalog();
        graph["search"] = crate::spaces::architecture::search::browser_taxonomy();
        graph["gridBase"] = json!(gpui_flow::GRID_BASE_WORLD);
        graph["cameraTransitionMs"] = json!(gpui_flow::CAMERA_TRANSITION_MS);
        graph["maxBookmarks"] = json!(gpui_flow::MAX_BOOKMARKS);
        graph["layoutPresets"] = json!(
            gpui_flow::LayoutPreset::ALL
                .iter()
                .map(|preset| json!({
                    "id": preset.id(),
                    "label": preset.label(),
                    "summary": preset.summary(),
                }))
                .collect::<Vec<_>>()
        );
        graph["maxExtraLabels"] = json!(gpui_flow::MAX_EDGE_EXTRA_LABELS);
        graph["layout_constraints"] = json!(state.layout_constraints);
        graph["maxPresentationFrames"] = json!(gpui_flow::MAX_PRESENTATION_FRAMES);
        graph["presentationHopDurationMs"] =
            json!((gpui_flow::PRESENTATION_HOP_DURATION_SECS * 1000.0).round() as u64);
        graph["presentationLoopPauseMs"] =
            json!((gpui_flow::PRESENTATION_LOOP_PAUSE_SECS * 1000.0).round() as u64);
        graph["constraintKinds"] = json!(
            gpui_flow::ConstraintKind::ALL
                .iter()
                .map(|kind| json!({
                    "id": kind.id(),
                    "label": kind.label(),
                    "shortLabel": kind.short_label(),
                }))
                .collect::<Vec<_>>()
        );
        let (canvas_bg, canvas_grid) = (0xf8fafc, 0xcbd5e1);
        let mut tones = serde_json::Map::new();
        for tone in gpui_flow::PaperTone::ALL {
            let key = match tone {
                gpui_flow::PaperTone::Theme => "theme",
                gpui_flow::PaperTone::Warm => "warm",
                gpui_flow::PaperTone::Cool => "cool",
            };
            let (bg, major, minor) = gpui_flow::Paper {
                tone,
                ..Default::default()
            }
            .resolve_colors(canvas_bg, canvas_grid);
            tones.insert(
                key.into(),
                json!({"bg": bg, "major": major, "minor": minor}),
            );
        }
        graph["paperPalette"] = Value::Object(tones);
        graph["style"] = json!(doc_style.id());
        graph["styles"] = json!(
            gpui_flow::VisualStyle::ALL
                .iter()
                .map(|style| json!({
                    "id": style.id(),
                    "label": style.label(),
                    "summary": style.summary(),
                }))
                .collect::<Vec<_>>()
        );
        let mut style_canvases = serde_json::Map::new();
        for style in gpui_flow::VisualStyle::ALL {
            let mut tones = serde_json::Map::new();
            for tone in gpui_flow::PaperTone::ALL {
                let key = match tone {
                    gpui_flow::PaperTone::Theme => "theme",
                    gpui_flow::PaperTone::Warm => "warm",
                    gpui_flow::PaperTone::Cool => "cool",
                };
                let resolved = style.resolve_canvas(
                    gpui_flow::Paper {
                        pattern: gpui_flow::PaperPattern::Dots,
                        tone,
                    },
                    0xf8fafc,
                    0xcbd5e1,
                );
                let pattern = match resolved.pattern {
                    gpui_flow::BackgroundPattern::Dots => "dots",
                    gpui_flow::BackgroundPattern::Lines => "lines",
                    gpui_flow::BackgroundPattern::Cross => "cross",
                    gpui_flow::BackgroundPattern::Ruled => "ruled",
                    gpui_flow::BackgroundPattern::Plain => "plain",
                };
                let margin_rule = resolved
                    .margin_rule
                    .map(|(x, color)| json!({"x": x, "color": format!("#{color:06x}")}))
                    .unwrap_or(Value::Null);
                tones.insert(
                    key.into(),
                    json!({
                        "bg": format!("#{:06x}", resolved.bg),
                        "major": format!("#{:06x}", resolved.major),
                        "minor": format!("#{:06x}", resolved.minor),
                        "pattern": pattern,
                        "marginRule": margin_rule,
                        "darkSurface": resolved.dark_surface,
                    }),
                );
            }
            style_canvases.insert(style.id().into(), Value::Object(tones));
        }
        graph["styleCanvases"] = Value::Object(style_canvases);
        graph["shapes"] = shape_templates(diagram);
    }
    graph["designSystem"] = json!(state.design_system);
    graph["designSystemPresets"] = json!(
        gpui_flow::DesignSystemPreset::ALL
            .iter()
            .map(|preset| {
                let mut tokens = serde_json::Map::new();
                for role in gpui_flow::SemanticRole::ALL {
                    tokens.insert(role.id().to_owned(), json!(preset.token(role)));
                }
                json!({
                    "id": preset.id(),
                    "label": preset.label(),
                    "summary": preset.summary(),
                    "tokens": Value::Object(tokens),
                })
            })
            .collect::<Vec<_>>()
    );
    graph["semanticRoles"] = json!(
        gpui_flow::SemanticRole::ALL
            .iter()
            .map(|role| json!({
                "id": role.id(),
                "label": role.label(),
                "tag": role.tag(),
            }))
            .collect::<Vec<_>>()
    );
    for (i, n) in state.nodes.iter().enumerate() {
        let node = &mut graph["nodes"][i];
        node["userHidden"] = json!(n.user_hidden);
        node["locked"] = json!(n.locked);
        node["pinned"] = json!(n.pinned);
        node["portsEditable"] = json!(ports_editable(n));
        node["linkPage"] = json!(n.link_page);
        node["linkEditable"] = json!(link_editable(n));
        node["textEditable"] = json!(notes::editable(n));
        node["textStyle"] = json!(n.text_style);
        node["semanticRole"] = json!(n.semantic_role);
        node["componentId"] = json!(n.component_id);
        node["componentName"] = json!(
            n.component_id
                .as_deref()
                .and_then(|id| state.component(id))
                .map(|def| def.name.clone())
        );
        node["componentOverrides"] = json!(n.component_overrides);
        node["componentEditable"] = json!(n.can_be_component());
        if !n.stroke_pressures.is_empty() {
            node["stroke_pressures"] = json!(n.stroke_pressures);
        }
        if node.get("asset").is_some()
            || (diagram.board != Board::Architecture
                && n.hidden
                && !state.has_collapsed_boundary_ancestor(n.id.as_str()))
        {
            continue;
        }
        let fragment = match diagram.board {
            Board::Architecture => {
                if ink::editable(n) {
                    node["selected"] = json!(n.selected);
                }
                node["editableLabel"] = json!(notes::editable(n));
                if notes::resizable(n) {
                    node["resize"] = json!({"minWidth":n.min_width.unwrap_or(60.),"minHeight":n.min_height.unwrap_or(32.),
                        "maxWidth":n.max_width,"maxHeight":n.max_height,"ratio":n.keep_aspect_ratio});
                }
                if let Some(style) = Appearance::read(n) {
                    node["appearance"] = json!(style);
                    node["resolved"] = json!(style.resolved(n));
                }
                if kind(n) == "Boundary" {
                    let child_count = state.boundary_descendant_count(n.id.as_str());
                    let proxy_count = state.boundary_proxy_edge_count(n.id.as_str());
                    node["frame"] = frame_json(n);
                    if let Some(resize) = boundary_resize_json(n) {
                        node["resize"] = resize;
                    }
                    node["collapsed"] = json!(n.collapsed);
                    node["childCount"] = json!(child_count);
                    node["proxyCount"] = json!(proxy_count);
                    paint::fragment_with_pages_with_design(
                        n,
                        &diagram.assets,
                        child_count,
                        proxy_count,
                        Some(&names),
                        doc_style,
                        &state.design_system,
                    )
                } else {
                    paint::fragment_with_pages_with_design(
                        n,
                        &diagram.assets,
                        0,
                        0,
                        Some(&names),
                        doc_style,
                        &state.design_system,
                    )
                }
            }
            Board::Mindmap => mindmap::render::node_svg_fragment(n, state, false),
            Board::Builder => {
                if n.sketch {
                    let (w, h) = n.dimensions();
                    let panel = crate::sketch::panel_svg(
                        n,
                        n.fill_color.unwrap_or(0xffffff),
                        n.stroke_color.unwrap_or(0x64748b),
                    );
                    node["panel"] = json!(format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{panel}</svg>"#
                    ));
                }
                continue;
            }
        };
        node["symbol"] = json!(symbol(n, fragment));
    }
    graph["connections"] = json!(connections(diagram));
    graph["trunks"] = json!(trunks(diagram));
    graph["expanded_trunks"] = json!(state.expanded_trunks);
    graph
}

pub fn ink_piece(diagram: &Diagram, n: &gpui_flow::FlowNode) -> Value {
    let (width, height) = n.dimensions();
    let doc_style = diagram.state.active_visual_style();
    json!({"x":n.position.x,"y":n.position.y,"width":width,"height":height,
        "stroke_points":n.stroke_points,"stroke_pressures":n.stroke_pressures,"symbol":symbol(n,paint::fragment_with_pages_with_design(n,&diagram.assets,0,0,None,doc_style,&diagram.state.design_system))})
}

pub fn symbols(diagram: &Diagram, indices: &[usize]) -> Value {
    let names = page_names(diagram);
    let doc_style = diagram.state.active_visual_style();
    let mut result = serde_json::Map::new();
    for &i in indices {
        let n = &diagram.state.nodes[i];
        let fragment = if kind(n) == "Boundary" {
            let child_count = diagram.state.boundary_descendant_count(n.id.as_str());
            let proxy_count = diagram.state.boundary_proxy_edge_count(n.id.as_str());
            paint::fragment_with_pages_with_design(
                n,
                &diagram.assets,
                child_count,
                proxy_count,
                Some(&names),
                doc_style,
                &diagram.state.design_system,
            )
        } else {
            paint::fragment_with_pages_with_design(
                n,
                &diagram.assets,
                0,
                0,
                Some(&names),
                doc_style,
                &diagram.state.design_system,
            )
        };
        result.insert(n.id.to_string(), json!(symbol(n, fragment)));
    }
    Value::Object(result)
}

pub fn visibility(diagram: &Diagram) -> Value {
    let state = &diagram.state;
    let mut nodes = serde_json::Map::new();
    for n in &state.nodes {
        let mut info = json!({
            "hidden": n.hidden,
            "userHidden": n.user_hidden,
            "locked": n.locked,
            "pinned": n.pinned,
            "collapsed": n.collapsed,
            "z": n.z_index,
            "parent": n.parent_id,
            "label": n.label,
            "linkPage": n.link_page,
            "linkEditable": link_editable(n),
            "textEditable": notes::editable(n),
            "textStyle": n.text_style,
            "semanticRole": n.semantic_role,
            "componentId": n.component_id,
            "componentName": n.component_id
                .as_deref()
                .and_then(|id| state.component(id))
                .map(|def| def.name.clone()),
            "componentOverrides": n.component_overrides,
            "componentEditable": n.can_be_component(),
        });
        if let Some(style) = Appearance::read(n) {
            info["appearance"] = json!(style);
            info["resolved"] = json!(style.resolved(n));
        }
        if kind(n) == "Boundary" {
            info["childCount"] = json!(state.boundary_descendant_count(n.id.as_str()));
            info["proxyCount"] = json!(state.boundary_proxy_edge_count(n.id.as_str()));
            info["frame"] = frame_json(n);
            info["resize"] = boundary_resize_json(n).unwrap_or(Value::Null);
        } else {
            info["handles"] = json!(n.handles);
            info["portsEditable"] = json!(ports_editable(n));
        }
        nodes.insert(n.id.to_string(), info);
    }
    nodes.insert("components".into(), json!(state.components));
    nodes.insert("designSystem".into(), json!(state.design_system));
    Value::Object(nodes)
}

fn symbol(n: &gpui_flow::FlowNode, fragment: String) -> String {
    let (width, height) = n.dimensions();
    let (x, y) = (n.position.x, n.position.y);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {width} {height}" font-family="sans-serif" font-size="13" text-anchor="middle">{fragment}</svg>"#
    )
}
