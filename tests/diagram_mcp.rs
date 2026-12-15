use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn saved_boards_round_trip_through_stdio() {
    let root = std::env::temp_dir().join(format!("diagram-mcp-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    for (binary, focused) in [
        (env!("CARGO_BIN_EXE_subspace-diagrams"), true),
        (env!("CARGO_BIN_EXE_subspace-flow"), false),
    ] {
        let mut child = Command::new(binary)
            .arg("mcp")
            .env("SUBSPACE_DIAGRAMS_DIR", &root)
            .env("HOME", &root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut id = 0;
        let mut request = |method: &str, params: Value| {
            id += 1;
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
            )
            .unwrap();
            let reply: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
            assert_eq!(reply["id"], id, "{reply}");
            assert!(reply["error"].is_null(), "{reply}");
            if method == "initialize" {
                writeln!(
                    input,
                    "{}",
                    json!({"jsonrpc":"2.0","method":"notifications/initialized"})
                )
                .unwrap();
            }
            reply["result"].clone()
        };
        request(
            "initialize",
            json!({"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"regression","version":"1"}}),
        );
        let tools = request("tools/list", json!({}));
        let has = |name: &str| {
            tools["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["name"] == name)
        };
        assert_eq!(has("builder_write"), !focused);
        assert!(has("mindmap_write") && has("architecture_write"));
        let mut call = |tool: &str, args: Value, fail: bool| {
            let result = request("tools/call", json!({"name":tool,"arguments":args}));
            assert_eq!(result["isError"] == true, fail, "{result}");
            if fail {
                Value::Null
            } else {
                serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
            }
        };
        let boards = if focused {
            vec!["architecture", "mindmap"]
        } else {
            vec!["builder"]
        };
        for board in boards {
            let write = format!("{board}_write");
            let read = format!("{board}_read");
            let mut save = json!({"action":"save","name":"sample","nodes":[
                {"id":"a","label":"Input","x":15,"y":20,"width":310,"height":120},
                {"id":"b","label":"Output","x":390,"y":20,"sketch":true}
            ],"edges":[{"from":"a","to":"b","label":"Next"}]});
            if board == "mindmap" {
                save = json!({"action":"save","name":"sample","nodes":[{"id":"a","label":"Input"},{"id":"b","label":"Output","parent":"a"}]});
            }
            call(&read, json!({"action":"inspect","name":"../sample"}), true);
            call(&write, save.clone(), false);
            call(&write, save, true);
            let mut graph = call(&read, json!({"action":"inspect","name":"sample"}), false);
            if board == "mindmap" {
                assert_eq!(graph["nodes"][1]["parent"], "a");
            } else {
                assert_eq!(graph["nodes"][0]["width"], 310.0);
            }
            graph["action"] = json!("save");
            graph["name"] = json!("sample");
            graph["nodes"][1]["label"] = json!("Revised");
            call(&write, graph.clone(), false);
            call(&write, graph, true);
            call(&write, json!({"action":"export","name":"sample"}), false);
            let svg = std::fs::read_to_string(root.join(board).join("sample.svg")).unwrap();
            let xml = roxmltree::Document::parse(&svg).unwrap();
            assert!(
                xml.descendants().any(|n| n.text() == Some("Revised")),
                "{board}"
            );
        }
        drop(input);
        assert!(child.wait().unwrap().success());
    }
    std::fs::remove_dir_all(root).unwrap();
}
