//! Compare the model exports with the editable examples, independently of model IDs.
use super::{cloud, files, formats, stencils};
use std::path::PathBuf;

fn normal(s: &str) -> String {
    s.split_whitespace().collect::<String>().to_lowercase()
}

#[test]
#[ignore = "requires Cloud and the replayed MCP exports in DIAGRAM_EVAL_DIR"]
fn score_mcp_reproductions() {
    let root = PathBuf::from(std::env::var_os("DIAGRAM_EVAL_DIR").unwrap());
    let library = stencils::cloud(false).unwrap();
    for provider in ["AWS", "Azure"] {
        let reference = cloud::example(provider, &library).unwrap();
        for model in ["sonnet", "terra", "hydrogen"] {
            let path = root
                .join(model)
                .join("architecture")
                .join(provider.to_lowercase());
            let open = |ext| {
                let (files::Opened::Drawing(decoded, _) | files::Opened::Json(decoded, _)) =
                    files::open_path(&path.with_extension(ext), false).unwrap()
                else {
                    panic!("Expected an editable drawing")
                };
                decoded.graph
            };
            let actual = open("json");
            let svg = open("svg");
            assert!(
                actual.encode().unwrap() == svg.encode().unwrap(),
                "{model} {provider}: SVG metadata differs from JSON"
            );
            let mut matched = std::collections::HashMap::new();
            let mut icons = 0;
            let mut parents = 0;
            let mut placed = 0;
            let frame = &reference.nodes[0];
            let outer = actual
                .nodes
                .iter()
                .find(|n| n.parent_id.is_none() && formats::kind(n) == "Boundary")
                .unwrap();
            let relative = |n: &gpui_flow::FlowNode, root: &gpui_flow::FlowNode| {
                let (w, h) = n.dimensions();
                let (rw, rh) = root.dimensions();
                (
                    (n.position.x + w / 2. - root.position.x) / rw,
                    (n.position.y + h / 2. - root.position.y) / rh,
                )
            };
            for node in &reference.nodes {
                let (x, y) = relative(node, frame);
                let nearest = actual
                    .nodes
                    .iter()
                    .filter(|n| {
                        normal(&n.label) == normal(&node.label)
                            && !matched.values().any(|id| id == &n.id)
                    })
                    .map(|n| {
                        let (a, b) = relative(n, outer);
                        (n, (a - x).hypot(b - y))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((n, error)) = nearest {
                    matched.insert(node.id.clone(), n.id.clone());
                    if formats::kind(node) != "Boundary" && formats::kind(n) == formats::kind(node)
                    {
                        icons += 1;
                    }
                    if error <= 0.06 {
                        placed += 1;
                    }
                }
            }
            for node in &reference.nodes {
                if let Some(n) = actual
                    .nodes
                    .iter()
                    .find(|n| matched.get(&node.id) == Some(&n.id))
                    && node.parent_id.as_ref().map(|p| matched.get(p))
                        == n.parent_id.as_ref().map(Some)
                {
                    parents += 1;
                }
            }
            let edges = reference
                .edges
                .iter()
                .filter(|e| {
                    actual.edges.iter().any(|a| {
                        matched.get(&e.source) == Some(&a.source)
                            && matched.get(&e.target) == Some(&a.target)
                    })
                })
                .count();
            println!(
                "{model} {provider}: labels {} parents {parents} icons {icons} edges {edges} placement {placed}",
                matched.len()
            );
            assert_eq!(actual.nodes.len(), reference.nodes.len());
            assert_eq!(actual.edges.len(), reference.edges.len());
            assert_eq!(matched.len(), reference.nodes.len());
            assert_eq!(edges, reference.edges.len());
            assert_eq!(parents, reference.nodes.len());
        }
    }
}
