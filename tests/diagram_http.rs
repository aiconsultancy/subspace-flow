use gpui_flow::{FlowEdge, FlowNode};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn preview_and_revision_checked_layout_round_trip() {
    let file = std::env::temp_dir().join(format!("diagram-http-{}.json", std::process::id()));
    let document = json!({
        "version":1, "viewport":{"x":10,"y":-20,"zoom":0.8},
        "nodes":[FlowNode::new("a",0.,0.),FlowNode::new("b",300.,0.)],
        "edges":[FlowEdge::new("wire","a","b")]
    });
    let bytes = document.to_string();
    fs::write(&file, &bytes).unwrap();
    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_subspace-diagrams"))
            .args(["web", "builder"])
            .arg(&file)
            .arg("0")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let base = BufReader::new(server.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    let url = format!("{base}api/diagram");
    let get = |path: &str| -> Value {
        let body = ureq::get(format!("{base}api/{path}"))
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap();
        serde_json::from_str(&body).unwrap()
    };
    let graph = get("diagram");
    assert!(graph.get("connections").is_none());
    let layout = json!({"revision":graph["revision"],"positions":{"a":{"x":40,"y":60}}});
    let preview = ureq::post(format!("{base}api/preview"))
        .header("Content-Type", "application/json")
        .send(layout.to_string())
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
    let preview: Value = serde_json::from_str(&preview).unwrap();
    assert_ne!(preview["connections"], get("scene")["connections"]);
    let patch = |body: &Value| {
        ureq::patch(&url)
            .header("Content-Type", "application/json")
            .send(body.to_string())
    };
    let mut invalid = layout.clone();
    invalid["positions"]["missing"] = json!({"x":10,"y":20});
    assert!(matches!(patch(&invalid), Err(ureq::Error::StatusCode(422))));
    assert_eq!(fs::read_to_string(&file).unwrap(), bytes);
    patch(&layout).unwrap();
    assert!(matches!(patch(&layout), Err(ureq::Error::StatusCode(409))));
    assert!(matches!(
        ureq::get(&url)
            .header("Origin", "https://example.org")
            .call(),
        Err(ureq::Error::StatusCode(403))
    ));
    let saved = get("scene");
    assert_eq!(saved["connections"], preview["connections"]);
    assert_eq!(saved["nodes"][0]["x"], 40.);
    assert_eq!(saved["viewport"], graph["viewport"]);
    assert_eq!(saved["edges"], graph["edges"]);
    drop(server);
    fs::remove_file(file.with_extension("lock")).unwrap();
    fs::remove_file(file).unwrap();
}
