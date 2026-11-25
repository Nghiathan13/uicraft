# `uicraft-agent`

> **AI-Native UI Bridge (`snapshot`, `query`, `act` + Guardrails)**  
> Thuần Rust · Không cần chụp màn hình hay click tọa độ · Tiết kiệm **66.4–66.9%** tokens so với Raw Semantics Tree

`uicraft-agent` biến `SemanticsTree` từ [`uicraft-behaviors`](../uicraft-behaviors/README.md) thành giao diện tương tác JSON siêu gọn và an toàn cho AI Agent (như Pi Agent, CLI tool, MCP server hoặc test tự động). Crate này **không phụ thuộc** `winit`, `wgpu`, `tiny-skia` hay bất kỳ renderer nào.

---

## 3 Công cụ cốt lõi

| Tool | Chức năng |
| :--- | :--- |
| **`snapshot(&target)`** | Chụp trạng thái toàn bộ các component có thể tương tác/đọc thành JSON thu gọn (`ref`, `role`, `label`, trạng thái & `actions`), ẩn tự động các node `off_limits` và che giá trị `secret`. |
| **`query(&target, &filter)`** | Lọc nhanh component theo `Role`, chuỗi `text` (không phân biệt hoa/thường) và `only_enabled`. |
| **`act(&mut target, step)`** | Thực thi hành động (`Click`, `Focus`, `Increment`, `Decrement`, `SetValue`, `SetText`) trực tiếp qua `ref_id`, trả về `AgentSnapshot` mới nhất sau thao tác. |

---

## Guardrails bảo mật tích hợp sẵn

Gắn trực tiếp trên `SemanticsNode` (`AgentMark`):

1. **`secret` (`.with_secret()`):** Luôn che dữ liệu nhạy cảm (`"••••••••"` trong `snapshot`, áp dụng tự động trên `PasswordInput`).
2. **`off_limits` (`.with_off_limits()`):** Ẩn hoàn toàn node **và toàn bộ cây con** khỏi `snapshot`/`query`, đồng thời chặn `act()` bằng `AgentError::OffLimits`.
3. **`confirm` (`.with_confirm("lý do")`):** Chặn các thao tác phá hủy/nhạy cảm (trả `ActOutcome::NeedsConfirmation { ref_id, reason }`) cho đến khi phía gọi xác nhận tường minh `confirmed: true`.
4. **`disabled` & `read_only`:** Từ chối thao tác không hợp lệ bằng `AgentError::Disabled` / `AgentError::UnsupportedAction`.

---

## Ví dụ sử dụng nhanh

```rust
use uicraft_agent::{ActOutcome, ActStep, AgentAction, AgentQuery, AgentTarget, act, query, snapshot};
use uicraft_behaviors::{NodeId, Role, SemanticAction, SemanticsTree};

fn run_agent_step<T: AgentTarget>(app: &mut T) {
    // 1. Chụp snapshot siêu gọn (JSON)
    let snap = snapshot(app).expect("app phải xuất SemanticsTree");
    println!("{}", snap.to_json_compact());

    // 2. Tìm nút có nhãn chứa "Confirm"
    let buttons = query(
        app,
        &AgentQuery {
            role: Some(Role::Button),
            text: Some("confirm".into()),
            only_enabled: true,
        },
    )
    .unwrap();

    // 3. Thực thi hành động có kiểm tra Guardrail
    if let Some(btn) = buttons.first() {
        match act(
            app,
            ActStep {
                ref_id: btn.ref_id.clone(),
                action: AgentAction::Click,
                confirmed: false,
            },
        )
        .unwrap()
        {
            ActOutcome::Applied { snapshot } => {
                println!("Đã bấm thành công! Số component mới: {}", snapshot.components.len());
            }
            ActOutcome::NeedsConfirmation { reason, .. } => {
                println!("Cần con người xác nhận: {reason}");
            }
        }
    }
}
```

---

## MCP Bridge & CLI Dispatcher (0 dependency mới)

Ngoài gọi trực tiếp in-process, `uicraft-agent` tích hợp sẵn 2 cầu nối siêu gọn để AI bên ngoài điều khiển app Native:

- **MCP JSON-RPC 2.0 (`uicraft_agent::mcp`)** — tương đương WebMCP cho Desktop Native (cắm vào Claude Desktop, Cursor, Antigravity, VS Code):
  ```rust
  uicraft_agent::mcp::serve_stdio(&mut my_agent_target)?;
  ```
- **CLI Dispatcher (`uicraft_agent::cli`)** — tối ưu token cho **Pi Agent (`bash`)** & CI scripts:
  ```rust
  let json = uicraft_agent::cli::dispatch_cli_args(&mut my_agent_target, &["snapshot"])?;
  let json = uicraft_agent::cli::dispatch_cli_args(&mut my_agent_target, &["act", "n2", "click", "--confirm"])?;
  ```

---

## Kiểm thử & Benchmark

```bash
cargo test -p uicraft-agent
```

Xem báo cáo định lượng đầy đủ (độ trễ **8.1–341.5 µs**, tiết kiệm **66.4–66.9%** bytes/tokens và kết quả **Live E2E Test 100% Task Success với Pi Agent 1.6.0**) tại [`docs/benchmarks-agent.md`](../../docs/benchmarks-agent.md).
