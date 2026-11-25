# Making Your UICraft App Agent-Ready (`uicraft-agent`)

Every UICraft app emits a single `SemanticsTree` that feeds both OS Screen Readers (`AccessKit`) and AI Agents (`uicraft-agent`).

## 1. Implement `AgentTarget` (5 Lines)
```rust
use uicraft::prelude::*;

struct MyAgentApp(TestHarness<MyApp>);

impl AgentTarget for MyAgentApp {
    fn semantics(&self) -> Option<SemanticsTree> {
        self.0.semantics()
    }
    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        self.0.semantic_action(target, action);
    }
}
```

## 2. Prefer Incremental `observe` Over Repeated Full `snapshot`
```rust
let mut obs = AgentObserver::new();
let d1 = obs.observe(&agent_app)?; // First call: returns `full: Some(AgentSnapshot)`
let d2 = obs.observe(&agent_app)?; // Idle frame: `{"seq":2,"unchanged":true}` (< 40 bytes!)

let _ = act(&mut agent_app, ActStep {
    ref_id: "n12".into(),
    action: AgentAction::SetText { text: "hello".into() },
    confirmed: false,
})?;

let d3 = obs.observe(&agent_app)?; // Only changed component fields + `live_announcements` (>80% smaller)
```

## 3. Always Apply Safety Guardrails on Sensitive Controls
Attach directly on `SemanticsNode` — enforced across `snapshot`, `observe`, `query`, `act`, MCP, and CLI:
- **Secrets (API keys, tokens, passwords):** `.with_secret()` → value is always `"[redacted]"`.
- **Off-limits (billing, admin, destructive subtrees):** `.with_off_limits()` → entire subtree hidden from snapshots/deltas and blocked from `act`.
- **Confirm-guarded (delete, transfer, deploy):** `.with_confirm("Delete workspace?")` → `act` returns `ActOutcome::NeedsConfirmation` until caller passes `confirmed: true`.
- **Disabled / Read-only:** `.with_disabled(true)` / `.with_read_only(true)` → mutating actions rejected automatically.

## 4. Expose Over MCP (`stdio`) or CLI in 1 Line
- **MCP JSON-RPC 2.0 (`snapshot`, `observe`, `query`, `act`):**
  ```rust
  uicraft::agent::mcp::serve_stdio(&mut my_agent_app)?;
  ```
- **CLI Dispatcher (stateful `observe` + `snapshot`/`query`/`act`):**
  ```rust
  let mut obs = AgentObserver::new();
  let json = uicraft::agent::cli::dispatch_cli_args_with_observer(
      &mut my_agent_app, Some(&mut obs), &["observe"]
  )?;
  ```
