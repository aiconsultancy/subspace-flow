use crate::{
    diagram::{Board, Diagram},
    spaces::{architecture::paint, mindmap},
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
    for (i, n) in state.nodes.iter().enumerate() {
        let node = &mut graph["nodes"][i];
        if n.hidden || node.get("asset").is_some() {
            continue;
        }
        let fragment = match diagram.board {
            Board::Architecture => paint::fragment(n, &diagram.assets),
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
        let (width, height) = n.dimensions();
        let (x, y) = (n.position.x, n.position.y);
        node["symbol"] = json!(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {width} {height}" font-family="sans-serif" font-size="13" text-anchor="middle">{fragment}</svg>"#
        ));
    }
    graph["connections"] = json!(connections(diagram));
    graph
}
