//! Kiểm thử toàn diện cho `uicraft_agent::mcp` (JSON-RPC 2.0 over `stdio`) và `uicraft_agent::cli`.

use std::io::Cursor;

use serde_json::{Value, json};
use uicraft_agent::AgentTarget;
use uicraft_agent::cli::dispatch_cli_args;
use uicraft_agent::mcp::{handle_json_rpc_line, serve_reader_writer};
use uicraft_behaviors::{NodeId, Role, SemanticAction, SemanticsNode, SemanticsTree};

struct MockApp {
    project_name: String,
    deleted: bool,
    focused: Option<NodeId>,
}

impl MockApp {
    fn new() -> Self {
        Self {
            project_name: "draft".to_string(),
            deleted: false,
            focused: None,
        }
    }
}

impl AgentTarget for MockApp {
    fn semantics(&self) -> Option<SemanticsTree> {
        let mut tree = SemanticsTree::with_capacity(NodeId(0), 6);
        tree.focused = self.focused;
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Bridge Test App").with_children([
                NodeId(1),
                NodeId(2),
                NodeId(3),
                NodeId(4),
            ]),
        );
        tree.push(
            SemanticsNode::new(NodeId(1), Role::TextInput, "Project Name")
                .with_text_value(self.project_name.clone()),
        );
        tree.push(
            SemanticsNode::new(NodeId(2), Role::Button, "Delete Workspace")
                .with_confirm("Xóa toàn bộ dữ liệu dự án?"),
        );
        tree.push(
            SemanticsNode::new(NodeId(3), Role::PasswordInput, "API Token")
                .with_text_value("super-secret-123")
                .with_secret(),
        );
        tree.push(SemanticsNode::new(NodeId(4), Role::Button, "Hidden Admin").with_off_limits());
        Some(tree)
    }

    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        match (target, action) {
            (NodeId(1), SemanticAction::SetText(t)) => self.project_name = t,
            (NodeId(2), SemanticAction::Click) => self.deleted = true,
            (id, SemanticAction::Focus) => self.focused = Some(id),
            _ => {}
        }
    }
}

#[test]
fn mcp_stdio_bridge_handles_handshake_tools_and_guardrails() {
    let mut app = MockApp::new();

    let script = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}).to_string(),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(), // notification -> no reply
        json!({"jsonrpc":"2.0","id":2,"method":"ping"}).to_string(),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}).to_string(),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"snapshot","arguments":{}}}).to_string(),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"query","arguments":{"role":"textbox","text":"project"}}}).to_string(),
        json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"act","arguments":{"ref":"n1","action":{"type":"set_text","text":"native-ui"}}}}).to_string(),
        // Guardrail `confirm` chặn khi confirmed=false
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"act","arguments":{"ref":"n2","action":{"type":"click"}}}}).to_string(),
        // Xác nhận confirmed=true -> thực thi thành công
        json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"act","arguments":{"ref":"n2","action":{"type":"click"},"confirmed":true}}}).to_string(),
        // Guardrail `off_limits` -> trả isError=true
        json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"act","arguments":{"ref":"n4","action":{"type":"click"}}}}).to_string(),
    ]
    .join("\n");

    let mut out = Vec::new();
    serve_reader_writer(&mut app, Cursor::new(script.as_bytes()), &mut out).unwrap();

    let lines: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    // 9 responses (notification không phát response)
    assert_eq!(lines.len(), 9);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(
        lines[0]["result"]["serverInfo"]["name"],
        "uicraft-agent-mcp"
    );
    assert_eq!(lines[1]["id"], 2);
    assert_eq!(lines[2]["result"]["tools"].as_array().unwrap().len(), 3);

    // Snapshot che secret & ẩn off_limits
    let snap_txt = lines[3]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(!snap_txt.contains("super-secret-123"));
    assert!(!snap_txt.contains("Hidden Admin"));

    // Query tìm đúng TextInput n1
    let query_txt = lines[4]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(query_txt.contains("\"ref\":\"n1\""));

    // SetText đổi state thật
    assert_eq!(app.project_name, "native-ui");

    // Confirm guardrail hoạt động đúng
    let need_confirm = lines[6]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(need_confirm.contains("needs_confirmation"));
    assert!(app.deleted); // sau bước id=8 với confirmed=true

    // Off-limits trả isError=true
    assert_eq!(lines[8]["result"]["isError"], true);

    // Kiểm tra mã lỗi JSON-RPC chuẩn (-32700 parse error, -32601 method not found)
    let bad_json: Value =
        serde_json::from_str(&handle_json_rpc_line(&mut app, "{bad json").unwrap()).unwrap();
    assert_eq!(bad_json["error"]["code"], -32700);
    let unknown_method: Value = serde_json::from_str(
        &handle_json_rpc_line(
            &mut app,
            r#"{"jsonrpc":"2.0","id":99,"method":"unknown/op"}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(unknown_method["error"]["code"], -32601);
}

#[test]
fn cli_dispatcher_supports_snapshot_query_act_and_guardrails() {
    let mut app = MockApp::new();

    let snap = dispatch_cli_args(&mut app, &["snapshot"]).unwrap();
    assert!(snap.contains("Bridge Test App"));
    assert!(!snap.contains("Hidden Admin"));

    let found = dispatch_cli_args(
        &mut app,
        &["query", "--role", "button", "--text", "delete", "--enabled"],
    )
    .unwrap();
    assert!(found.contains("\"ref\":\"n2\""));

    let _ = dispatch_cli_args(&mut app, &["act", "n1", "set-text", "pi-agent-ok"]).unwrap();
    assert_eq!(app.project_name, "pi-agent-ok");

    // Không có --confirm -> NeedsConfirmation, chưa xóa
    let blocked = dispatch_cli_args(&mut app, &["act", "n2", "click"]).unwrap();
    assert!(blocked.contains("needs_confirmation"));
    assert!(!app.deleted);

    // Có --confirm -> xóa thành công
    let applied = dispatch_cli_args(&mut app, &["act", "n2", "click", "--confirm"]).unwrap();
    assert!(applied.contains("applied"));
    assert!(app.deleted);

    // act-json
    let _ = dispatch_cli_args(
        &mut app,
        &[
            "act-json",
            r#"{"ref":"n1","action":{"type":"set_text","text":"via-json"}}"#,
        ],
    )
    .unwrap();
    assert_eq!(app.project_name, "via-json");

    // off_limits bị từ chối
    assert!(dispatch_cli_args(&mut app, &["act", "n4", "click"]).is_err());
}
