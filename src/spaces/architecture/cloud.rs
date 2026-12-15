use super::{document::Document, formats, stencils::Library};
use gpui_flow::{FlowEdge, FlowNode, FlowPoint, Viewport};
use gpui_kit::Context;

impl super::Architecture {
    pub(super) fn open_example(&mut self, provider: &'static str, cx: &mut Context<Self>) {
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to open an example.".into();
        } else if !self.installed {
            self.toast = "Install Cloud in Packs, then choose the example.".into();
            self.pane = super::Pane::Packs;
        } else {
            let graph = example(provider, &self.library.borrow());
            match graph {
                Ok(graph) => {
                    self.request += 1;
                    self.file = Default::default();
                    self.replace(graph, Library::new(), false, cx);
                    self.pending_source =
                        Some(super::formats::source(self.core.state.read(cx), false));
                    self.toast =
                        format!("{provider} example opened. Undo to restore the previous drawing.")
                            .into();
                }
                Err(e) => self.toast = e.into(),
            }
        }
        cx.notify();
    }
}

pub(super) fn example(provider: &str, lib: &Library) -> Result<Document, String> {
    match provider {
        "AWS" => aws(lib),
        "Azure" => azure(lib),
        other => Err(format!("Unknown cloud provider: {other}")),
    }
}

fn boundary(
    id: &str,
    label: &str,
    parent: Option<&str>,
    [x, y, w, h]: [f32; 4],
    z: i32,
    stroke: u32,
    fill: Option<u32>,
) -> FlowNode {
    let mut node = formats::card(id, label, "Boundary").size(w, h).z_index(z);
    node.position = FlowPoint::new(x, y);
    node.parent_id = parent.map(Into::into);
    node.stroke_color = Some(stroke);
    node.fill_color = fill;
    node
}

fn service(
    lib: &Library,
    id: &str,
    label: &str,
    parent: Option<&str>,
    [cx, cy]: [f32; 2],
    family: &str,
    name: &str,
) -> Result<FlowNode, String> {
    let Some((key, _)) = lib
        .iter()
        .find(|(_, s)| s.asset.family == family && s.asset.name == name)
    else {
        return Err(format!(
            "Missing {family} stencil: {name}. Install the cloud pack."
        ));
    };
    let mut node = formats::card(id, label, key).size(144., 96.);
    node.position = FlowPoint::new(cx - 72., cy - 48.);
    node.parent_id = parent.map(Into::into);
    Ok(node)
}

fn link(from: &str, to: &str, label: &str) -> FlowEdge {
    let mut edge = FlowEdge::new(format!("{from}-{to}"), from, to)
        .floating(true)
        .color(0x658097);
    formats::connector(&mut edge);
    if !label.is_empty() {
        edge.label = Some(label.into());
    }
    edge
}

#[rustfmt::skip]
fn aws(lib: &Library) -> Result<Document, String> {
    let mut nodes = vec![
        boundary("cloud", "AWS Cloud", None, [168., 12., 952., 574.], -4, 0x52677d, None),
        boundary("region", "Region  ·  us-east-1", Some("cloud"), [188., 54., 912., 512.], -3, 0x147eba, None),
        boundary("vpc", "VPC  ·  10.0.0.0/16", Some("region"), [208., 96., 680., 450.], -2, 0x8c4fff, Some(0x8c4fff)),
        service(lib, "users", "Customers", None, [72., 350.], "AWS general", "users")?,
        service(lib, "alb", "Application LB", Some("vpc"), [310., 350.], "AWS network", "elb application load balancer")?,
        service(lib, "orders", "Amazon DynamoDB", Some("region"), [994., 350.], "AWS database", "dynamodb")?,
    ];
    let mut edges = vec![link("users", "alb", "")];
    for (zone, label, web, api, y) in [
        ("zone-a", "Availability Zone  ·  us-east-1a", "web-a", "api-a", 250.),
        ("zone-b", "Availability Zone  ·  us-east-1b", "web-b", "api-b", 450.),
    ] {
        nodes.push(boundary(zone, label, Some("vpc"), [446., y - 100., 396., 176.], -1, 0x1686bc, None));
        nodes.push(service(lib, web, "EC2 web server", Some(zone), [544., y], "AWS compute", "ec2")?);
        nodes.push(service(lib, api, "EC2 orders API", Some(zone), [744., y], "AWS compute", "ec2")?);
        edges.extend([link("alb", web, ""), link(web, api, "HTTP"), link(api, "orders", "")]);
    }
    Ok(Document::new(nodes, edges, Viewport::default()))
}

#[rustfmt::skip]
fn azure(lib: &Library) -> Result<Document, String> {
    let nodes = vec![
        boundary("subscription", "Azure subscription  ·  Fleet telemetry", None, [172., 12., 982., 552.], -2, 0x0078d4, None),
        boundary("ingest", "Resource group  ·  Ingestion", Some("subscription"), [194., 62., 450., 480.], -1, 0x1688c4, Some(0x1688c4)),
        boundary("data", "Resource group  ·  Processing and storage", Some("subscription"), [724., 62., 408., 480.], -1, 0x008575, Some(0x008575)),
        service(lib, "edge", "IoT Edge", None, [72., 318.], "AZURE iot", "iot edge")?,
        service(lib, "hub", "IoT Hub", Some("ingest"), [306., 318.], "AZURE iot", "iot hub")?,
        service(lib, "stream", "Stream Analytics", Some("ingest"), [548., 318.], "AZURE analytics", "stream analytics jobs")?,
        service(lib, "bus", "Service Bus", Some("data"), [820., 168.], "AZURE integration", "service bus")?,
        service(lib, "alerts", "Logic Apps", Some("data"), [1022., 168.], "AZURE integration", "logic apps")?,
        service(lib, "state", "Azure Cosmos DB", Some("data"), [820., 318.], "AZURE databases", "azure cosmos db")?,
        service(lib, "updates", "Azure Functions", Some("data"), [1022., 318.], "AZURE compute", "function apps")?,
        service(lib, "archive", "Blob Storage", Some("data"), [820., 468.], "AZURE storage", "blob storage")?,
        service(lib, "reports", "Synapse Analytics", Some("data"), [1022., 468.], "AZURE analytics", "azure synapse analytics")?,
    ];
    let mut edges = vec![
        link("edge", "hub", ""),
        link("hub", "stream", "Telemetry"),
        link("stream", "bus", "Alerts"),
        link("bus", "alerts", ""),
        link("stream", "state", "Live"),
        link("state", "updates", ""),
        link("stream", "archive", "History"),
        link("archive", "reports", ""),
    ];
    for edge in &mut edges {
        edge.color = Some(0x1683bc);
    }
    Ok(Document::new(nodes, edges, Viewport::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::architecture::stencils;
    use gpui_flow::FlowState;

    #[test]
    #[ignore = "requires the installed diagrams 0.25.1 wheel"]
    fn cloud_examples_reopen_without_installed_stencils() {
        let lib = stencils::cloud(false).unwrap();
        for (provider, links, services) in [("AWS", 7, 7), ("Azure", 8, 9)] {
            let graph = example(provider, &lib).unwrap();
            assert_eq!(graph.edges.len(), links);
            assert_eq!(
                graph
                    .nodes
                    .iter()
                    .filter(|n| formats::kind(n) != "Boundary")
                    .count(),
                services
            );
            let state = FlowState::new(graph.nodes, graph.edges);
            let svg = super::super::paint::svg(&state, &lib).unwrap();
            let xml = roxmltree::Document::parse(&svg).unwrap();
            assert_eq!(
                xml.descendants()
                    .filter(|n| n.has_tag_name("image"))
                    .count(),
                services
            );
            let json = formats::Drawing::snapshot(&state, &lib).encode().unwrap();
            let (copy, assets) = formats::Drawing::decode(json.as_bytes()).unwrap();
            for node in &copy.nodes {
                let kind = formats::kind(node);
                if kind != "Boundary" {
                    assert!(assets.contains_key(kind), "Missing icon for {}", node.label);
                }
            }
        }
    }
}
