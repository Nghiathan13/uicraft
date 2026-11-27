//! **MCP Bridge (Model Context Protocol — JSON-RPC 2.0 over `stdio`)** bọc mỏng quanh `uicraft-agent`.
//!
//! 0 dependency mới (chỉ dùng `serde_json` sẵn có). Expose đúng 4 tool chuẩn:
//! - `snapshot` — chụp cây component gọn nhẹ (ẩn `off_limits`, che `secret`).
//! - `observe` — quan sát thay đổi UI dạng delta siêu tiết kiệm token (lần đầu trả full, các lần sau chỉ trả diff hoặc `unchanged: true`).
//! - `query` — lọc theo `role`, `text`, `only_enabled`.
//! - `act` — thực thi hành động qua `ref` kèm Guardrails (`confirm`, `disabled`, `off_limits`).
//!
//! Bất kỳ ứng dụng Native Rust nào cài `AgentTarget` chỉ cần gọi `uicraft_agent::mcp::serve_stdio(&mut app)`
//! là cắm thẳng được vào Claude Desktop, Cursor, Antigravity, VS Code hoặc bất kỳ MCP client nào.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use crate::{
    ActStep, AgentObserver, AgentQuery, AgentTarget, act, encode_base64, parse_role_name, query,
    snapshot,
};

/// Phiên bản giao thức MCP mặc định được thương lượng trong `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Phiên làm việc MCP giữ trạng thái [`AgentObserver`] để tool `observe` trả về delta chính xác
/// xuyên suốt nhiều lượt gọi JSON-RPC.
#[derive(Debug, Default)]
pub struct McpSession {
    observer: AgentObserver,
}

impl McpSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observer(&self) -> &AgentObserver {
        &self.observer
    }

    /// Xử lý 1 dòng JSON-RPC 2.0 MCP trong phiên làm việc (hỗ trợ stateful `observe`).
    pub fn handle_json_rpc_line<T: AgentTarget>(
        &mut self,
        target: &mut T,
        line: &str,
    ) -> Option<String> {
        handle_json_rpc_line_inner(target, Some(&mut self.observer), line)
    }
}

/// Xử lý 1 dòng JSON-RPC 2.0 MCP (stateless).
/// Trả về `Some(json_response)` cho request có `id`, hoặc `None` cho notification (vd `notifications/initialized`).
pub fn handle_json_rpc_line<T: AgentTarget>(target: &mut T, line: &str) -> Option<String> {
    handle_json_rpc_line_inner(target, None, line)
}

fn handle_json_rpc_line_inner<T: AgentTarget>(
    target: &mut T,
    observer: Option<&mut AgentObserver>,
    line: &str,
) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let req: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return Some(error_response(
                Value::Null,
                -32700,
                &format!("Parse error: {e}"),
            ));
        }
    };

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);

    // Notification (không có `id`) -> không trả response theo chuẩn JSON-RPC 2.0.
    let req_id = id?;

    match method {
        "initialize" => {
            let client_ver = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL_VERSION);
            let result = json!({
                "protocolVersion": client_ver,
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "uicraft-agent-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            });
            Some(ok_response(req_id, result))
        }
        "ping" => Some(ok_response(req_id, json!({}))),
        "tools/list" => Some(ok_response(req_id, json!({ "tools": tool_definitions() }))),
        "tools/call" => Some(handle_tools_call(target, observer, req_id, &params)),
        other => Some(error_response(
            req_id,
            -32601,
            &format!("Method not found: {other}"),
        )),
    }
}

/// Chạy vòng lặp MCP JSON-RPC 2.0 trên bất kỳ cặp `BufRead` / `Write` nào (test in-memory cực nhanh!).
pub fn serve_reader_writer<T, R, W>(target: &mut T, reader: R, mut writer: W) -> io::Result<()>
where
    T: AgentTarget,
    R: BufRead,
    W: Write,
{
    let mut session = McpSession::new();
    for line in reader.lines() {
        let line = line?;
        if let Some(reply) = session.handle_json_rpc_line(target, &line) {
            writeln!(writer, "{reply}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

/// Khởi chạy MCP Server trực tiếp trên `stdin` / `stdout` cho các MCP Client (Claude, Cursor, Antigravity...).
pub fn serve_stdio<T: AgentTarget>(target: &mut T) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve_reader_writer(target, stdin.lock(), stdout.lock())
}

fn handle_tools_call<T: AgentTarget>(
    target: &mut T,
    observer: Option<&mut AgentObserver>,
    req_id: Value,
    params: &Value,
) -> String {
    let Some(tool_name) = params.get("name").and_then(Value::as_str) else {
        return error_response(req_id, -32602, "Missing `params.name`");
    };
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match tool_name {
        "snapshot" => match snapshot(target) {
            Ok(snap) => ok_response(req_id, tool_text_result(snap.to_json_compact(), false)),
            Err(e) => ok_response(req_id, tool_text_result(e.to_string(), true)),
        },
        "observe" => {
            let reset = args.get("reset").and_then(Value::as_bool).unwrap_or(false);
            let mut ephemeral = AgentObserver::new();
            let obs = observer.unwrap_or(&mut ephemeral);
            if reset {
                obs.reset();
            }
            match obs.observe(target) {
                Ok(delta) => ok_response(req_id, tool_text_result(delta.to_json_compact(), false)),
                Err(e) => ok_response(req_id, tool_text_result(e.to_string(), true)),
            }
        }
        "query" => {
            let role = match args.get("role").and_then(Value::as_str) {
                Some(r) => match parse_role_name(r) {
                    Some(parsed) => Some(parsed),
                    None => {
                        return ok_response(
                            req_id,
                            tool_text_result(format!("Unknown role: `{r}`"), true),
                        );
                    }
                },
                None => None,
            };
            let filter = AgentQuery {
                role,
                text: args
                    .get("text")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned),
                only_enabled: args
                    .get("only_enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            };
            match query(target, &filter) {
                Ok(items) => {
                    let txt = serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string());
                    ok_response(req_id, tool_text_result(txt, false))
                }
                Err(e) => ok_response(req_id, tool_text_result(e.to_string(), true)),
            }
        }
        "act" => {
            let step: ActStep = match serde_json::from_value(args) {
                Ok(s) => s,
                Err(e) => {
                    return ok_response(
                        req_id,
                        tool_text_result(format!("Invalid `act` arguments: {e}"), true),
                    );
                }
            };
            match act(target, step) {
                Ok(outcome) => {
                    let txt = serde_json::to_string(&outcome).unwrap_or_else(|_| "{}".to_string());
                    ok_response(req_id, tool_text_result(txt, false))
                }
                Err(e) => ok_response(req_id, tool_text_result(e.to_string(), true)),
            }
        }
        "take_screenshot" => match target.capture_screenshot_png() {
            Some(png) if !png.is_empty() => {
                let encoded = encode_base64(&png);
                ok_response(
                    req_id,
                    json!({
                        "content": [{
                            "type": "image",
                            "data": encoded,
                            "mimeType": "image/png"
                        }],
                        "isError": false
                    }),
                )
            }
            _ => ok_response(
                req_id,
                tool_text_result(
                    "Screenshot capture is not enabled on this AgentTarget".to_string(),
                    true,
                ),
            ),
        },
        other => error_response(req_id, -32602, &format!("Unknown tool: `{other}`")),
    }
}

fn tool_text_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn ok_response(id: Value, result: Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
    .to_string()
}

fn error_response(id: Value, code: i32, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
    .to_string()
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "snapshot",
            "description": "Capture a compact semantic JSON snapshot of visible UI components, states, and allowed actions (redacts secrets and hides off_limits subtrees).",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "observe",
            "description": "Observe incremental UI changes since the last observation (first call returns full baseline; subsequent calls return only added/removed/updated deltas or unchanged:true).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "reset": { "type": "boolean", "description": "Reset baseline and return a fresh full snapshot." }
                }
            }
        },
        {
            "name": "query",
            "description": "Filter UI components by WAI-ARIA role, case-insensitive label text, or enabled state.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "role": { "type": "string", "description": "WAI-ARIA role name (e.g. button, textbox, switch, slider)." },
                    "text": { "type": "string", "description": "Case-insensitive label substring." },
                    "only_enabled": { "type": "boolean", "description": "Exclude disabled controls." }
                }
            }
        },
        {
            "name": "act",
            "description": "Perform a semantic action on a component ref with built-in guardrails (off_limits, disabled, read_only, confirm).",
            "inputSchema": {
                "type": "object",
                "required": ["ref", "action"],
                "properties": {
                    "ref": { "type": "string", "description": "Component reference ID from snapshot/query (e.g. n10)." },
                    "action": {
                        "type": "object",
                        "required": ["type"],
                        "properties": {
                            "type": { "type": "string", "enum": ["click", "focus", "increment", "decrement", "set_value", "set_text"] },
                            "value": { "type": "number" },
                            "text": { "type": "string" }
                        }
                    },
                    "confirmed": { "type": "boolean", "description": "Set true only after explicit human confirmation for confirm-guarded actions." }
                }
            }
        },
        {
            "name": "take_screenshot",
            "description": "Capture a base64-encoded PNG screenshot of the live UI for multimodal visual verification when supported by the target.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }
    ])
}
