//! Phase 9.6: Kiểm thử MCP Streamable HTTP (`McpHttpServer`, 0 dep mới) và tool `take_screenshot`.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;

use serde_json::{Value, json};
use uicraft_agent::{AgentTarget, McpHttpConfig, McpHttpServer};
use uicraft_behaviors::{NodeId, Role, SemanticAction, SemanticsNode, SemanticsTree};

struct ScreenshotMockApp {
    clicks: u32,
}

impl AgentTarget for ScreenshotMockApp {
    fn semantics(&self) -> Option<SemanticsTree> {
        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "HTTP MCP Lab").with_children([NodeId(1)]),
        );
        tree.push(SemanticsNode::new(
            NodeId(1),
            Role::Button,
            format!("Run Action ({})", self.clicks),
        ));
        Some(tree)
    }

    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        if target == NodeId(1) && action == SemanticAction::Click {
            self.clicks += 1;
        }
    }

    fn capture_screenshot_png(&mut self) -> Option<Vec<u8>> {
        // Minimal valid PNG header + IEND stub for protocol verification (full PNG encoder tested in uicraft-runtime).
        Some(vec![
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 0, b'I', b'E', b'N', b'D',
        ])
    }
}

fn send_http_request(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    auth: Option<&str>,
    body: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).expect("connect tcp");
    let auth_header = auth
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n{auth_header}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).expect("write http");
    stream.flush().expect("flush");

    let mut raw = String::new();
    stream.read_to_string(&mut raw).expect("read response");
    let (head, resp_body) = raw.split_once("\r\n\r\n").expect("http separator");
    let status = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u16>()
        .unwrap();
    (status, resp_body.to_string())
}

#[test]
fn mcp_streamable_http_enforces_auth_and_serves_screenshot_tool() {
    let mut server = McpHttpServer::bind(
        McpHttpConfig::new("127.0.0.1:0").with_auth_token("uicraft-dev-secret"),
    )
    .expect("bind loopback");
    let addr = server.local_addr();

    let server_handle = thread::spawn(move || {
        let mut app = ScreenshotMockApp { clicks: 0 };
        for _ in 0..6 {
            server.serve_one(&mut app).expect("serve request");
        }
        app.clicks
    });

    // 1. Health check (public)
    let (status, body) = send_http_request(addr, "GET", "/health", None, "");
    assert_eq!(status, 200);
    assert!(body.contains("mcp-streamable-http"));

    // 2. Missing Bearer token -> 401 Unauthorized
    let (status, _) = send_http_request(
        addr,
        "POST",
        "/mcp",
        None,
        &json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string(),
    );
    assert_eq!(status, 401);

    // 3. Authorized initialize
    let (status, body) = send_http_request(
        addr,
        "POST",
        "/mcp",
        Some("uicraft-dev-secret"),
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}).to_string(),
    );
    assert_eq!(status, 200);
    let init: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "uicraft-agent-mcp");

    // 4. tools/list includes `take_screenshot`
    let (status, body) = send_http_request(
        addr,
        "POST",
        "/mcp",
        Some("uicraft-dev-secret"),
        &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}).to_string(),
    );
    assert_eq!(status, 200);
    let tools: Value = serde_json::from_str(&body).unwrap();
    let tool_names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(tool_names.contains(&"take_screenshot"));
    assert!(tool_names.contains(&"observe"));

    // 5. act click increments state
    let (status, _) = send_http_request(
        addr,
        "POST",
        "/mcp",
        Some("uicraft-dev-secret"),
        &json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{"name":"act","arguments":{"ref":"n1","action":{"type":"click"}}}
        })
        .to_string(),
    );
    assert_eq!(status, 200);

    // 6. take_screenshot returns standard MCP image content block with valid base64 PNG
    let (status, body) = send_http_request(
        addr,
        "POST",
        "/mcp",
        Some("uicraft-dev-secret"),
        &json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{"name":"take_screenshot","arguments":{}}
        })
        .to_string(),
    );
    assert_eq!(status, 200);
    let shot: Value = serde_json::from_str(&body).unwrap();
    let content = &shot["result"]["content"][0];
    assert_eq!(content["type"], "image");
    assert_eq!(content["mimeType"], "image/png");
    let b64 = content["data"].as_str().unwrap();
    // "\x89PNG\r\n\x1a\n" encodes in Base64 starting with "iVBORw0KGgo"
    assert!(b64.starts_with("iVBORw0KGgo"), "unexpected png b64: {b64}");

    let final_clicks = server_handle.join().expect("join server");
    assert_eq!(final_clicks, 1);
}
