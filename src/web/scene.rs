use crate::{
    diagram::{Board, Diagram},
    spaces::{
        architecture::{
            CYCLE,
            brush::Appearance,
            formats::{BASIC, card},
            notes, paint, palette,
        },
        mindmap,
    },
};
use serde_json::{Value, json};

pub fn connections(diagram: &Diagram) -> String {
    diagram
        .state
        .export_svg_with_nodes(false, |_| Some(String::new()))
}

pub fn describe(diagram: &Diagram, name: &str) -> Value {
    let state = &diagram.state;
    let mut graph = diagram.describe(name);
    if diagram.board == Board::Architecture {
        graph["shapeCycle"] = json!(CYCLE);
        graph["palette"] = palette::browser_palette(state);
        let sketch = state.nodes.is_empty() || crate::sketch::active(state);
        for &(kind, _) in BASIC {
            let n = card(kind, "", kind).size(160., 88.).sketch(sketch);
            if let Some(style) = Appearance::read(&n) {
                graph["shapes"][kind] = json!({"appearance":style,"resolved":style.resolved(&n),
                    "symbol":symbol(&n,paint::fragment(&n,&diagram.assets))});
            }
        }
    }
    for (i, n) in state.nodes.iter().enumerate() {
        let node = &mut graph["nodes"][i];
        if n.hidden || node.get("asset").is_some() {
            continue;
        }
        let fragment = match diagram.board {
            Board::Architecture => {
                node["editableLabel"] = json!(notes::editable(n));
                if notes::resizable(n) {
                    node["resize"] = json!({"minWidth":n.min_width.unwrap_or(60.),"minHeight":n.min_height.unwrap_or(32.),
                        "maxWidth":n.max_width,"maxHeight":n.max_height,"ratio":n.keep_aspect_ratio});
                }
                if let Some(style) = Appearance::read(n) {
                    node["appearance"] = json!(style);
                    node["resolved"] = json!(style.resolved(n));
                }
                paint::fragment(n, &diagram.assets)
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
    graph
}

pub fn symbols(diagram: &Diagram, indices: &[usize]) -> Value {
    let mut result = serde_json::Map::new();
    for &i in indices {
        let n = &diagram.state.nodes[i];
        result.insert(
            n.id.to_string(),
            json!(symbol(n, paint::fragment(n, &diagram.assets))),
        );
    }
    Value::Object(result)
}

fn symbol(n: &gpui_flow::FlowNode, fragment: String) -> String {
    let (width, height) = n.dimensions();
    let (x, y) = (n.position.x, n.position.y);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {width} {height}" font-family="sans-serif" font-size="13" text-anchor="middle">{fragment}</svg>"#
    )
}
