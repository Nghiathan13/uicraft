//! Tests for `uicraft-agent::observe` (incremental snapshot diff, live announcements,
//! guardrails preservation, token savings, MCP stateful `observe`, and CLI dispatcher).

use std::io::Cursor;

use serde_json::Value;
use uicraft_agent::cli::dispatch_cli_args_with_observer;
use uicraft_agent::mcp::{McpSession, serve_reader_writer};
use uicraft_agent::{AgentObserver, AgentTarget, SnapshotDelta};
use uicraft_behaviors::{LiveRegion, NodeId, Role, SemanticAction, SemanticsNode, SemanticsTree};

struct MockApp {
    tree: SemanticsTree,
}

impl MockApp {
    fn new(extra_buttons: usize) -> Self {
        let mut tree = SemanticsTree::new(NodeId(0));
        tree.focused = Some(NodeId(1));

        let mut children = vec![NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
        for i in 0..extra_buttons {
            children.push(NodeId(100 + i as u64));
        }

        tree.nodes.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Observe App").with_children(children),
        );
        tree.nodes.push(
            SemanticsNode::new(NodeId(1), Role::TextInput, "Query").with_text_value("initial"),
        );
        tree.nodes.push(
            SemanticsNode::new(NodeId(2), Role::TextInput, "API Key")
                .with_text_value("sk-live-secret")
                .with_secret(),
        );
        tree.nodes
            .push(SemanticsNode::new(NodeId(3), Role::Button, "Admin Danger").with_off_limits());
        tree.nodes.push(
            SemanticsNode::new(NodeId(4), Role::Status, "Idle").with_live(LiveRegion::Polite),
        );
        for i in 0..extra_buttons {
            tree.nodes.push(SemanticsNode::new(
                NodeId(100 + i as u64),
                Role::Button,
                format!("Action #{i}"),
            ));
        }

        Self { tree }
    }

    fn set_query(&mut self, value: &str) {
        if let Some(n) = self.tree.nodes.iter_mut().find(|n| n.id == NodeId(1)) {
            n.text_value = Some(value.to_string());
        }
    }

    fn set_status(&mut self, msg: &str) {
        if let Some(n) = self.tree.nodes.iter_mut().find(|n| n.id == NodeId(4)) {
            n.label = msg.to_string().into();
        }
    }

    fn mount_clear_button(&mut self) {
        if let Some(root) = self.tree.nodes.iter_mut().find(|n| n.id == NodeId(0)) {
            root.children.push(NodeId(50));
        }
        self.tree
            .nodes
            .push(SemanticsNode::new(NodeId(50), Role::Button, "Clear"));
    }

    fn unmount_clear_button(&mut self) {
        if let Some(root) = self.tree.nodes.iter_mut().find(|n| n.id == NodeId(0)) {
            root.children.retain(|&id| id != NodeId(50));
        }
        self.tree.nodes.retain(|n| n.id != NodeId(50));
    }
}

impl AgentTarget for MockApp {
    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.clone())
    }

    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        if target == NodeId(1)
            && let SemanticAction::SetText(text) = action
        {
            self.set_query(&text);
        }
    }
}

#[test]
fn observer_emits_baseline_unchanged_minimal_delta_live_and_preserves_guardrails() {
    let mut app = MockApp::new(40);
    let mut obs = AgentObserver::new();

    // 1. First observe returns full baseline (redacting secret & hiding off_limits).
    let d1 = obs.observe(&app).expect("d1");
    assert_eq!(d1.seq, 1);
    let full = d1.full.as_ref().expect("first observe must return full");
    assert!(!full.components.iter().any(|c| c.label == "Admin Danger"));
    let secret = full
        .components
        .iter()
        .find(|c| c.label == "API Key")
        .expect("secret node");
    assert_eq!(secret.value.as_deref(), Some("[redacted]"));
    let full_bytes = d1.to_json_compact().len();

    // 2. Unchanged observe emits tiny unchanged payload.
    let d2 = obs.observe(&app).expect("d2");
    assert_eq!(d2.seq, 2);
    assert!(d2.is_unchanged());
    assert!(d2.full.is_none());
    assert!(d2.to_json_compact().len() < 40);

    // 3. Edit 1 input + update live status -> massive token savings vs full snapshot.
    app.set_query("uicraft");
    app.set_status("Saved 1 item");
    let d3 = obs.observe(&app).expect("d3");
    assert_eq!(d3.seq, 3);
    assert!(!d3.is_unchanged());
    assert_eq!(d3.updated.len(), 2);
    assert_eq!(d3.live_announcements, vec!["Saved 1 item"]);
    let delta_bytes = d3.to_json_compact().len();
    assert!(
        delta_bytes * 5 < full_bytes,
        "Expected >80% savings: delta={delta_bytes}B vs full={full_bytes}B"
    );

    // 4. Mount & unmount a dynamic button -> tracked via `added` and `removed`.
    app.mount_clear_button();
    let d4 = obs.observe(&app).expect("d4");
    assert_eq!(d4.added.len(), 1);
    assert_eq!(d4.added[0].label, "Clear");
    assert!(d4.removed.is_empty());

    app.unmount_clear_button();
    let d5 = obs.observe(&app).expect("d5");
    assert!(d5.added.is_empty());
    assert_eq!(d5.removed, vec!["n50"]);

    // 5. Reset returns fresh full baseline.
    obs.reset();
    let d6 = obs.observe(&app).expect("d6");
    assert!(d6.full.is_some());
}

#[test]
fn mcp_session_and_cli_support_stateful_observe() {
    let mut app = MockApp::new(2);
    let mut session = McpSession::new();

    // tools/list includes `observe`
    let list_reply = session
        .handle_json_rpc_line(
            &mut app,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        )
        .expect("list");
    let list_json: Value = serde_json::from_str(&list_reply).unwrap();
    let tools = list_json["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "observe"));

    // Stream multiple calls via serve_reader_writer (baseline -> unchanged -> act -> delta)
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"observe","arguments":{}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"observe","arguments":{}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"act","arguments":{"ref":"n1","action":{"type":"set_text","text":"hello"}}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"observe","arguments":{}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"observe","arguments":{"reset":true}}}"#,
        "\n",
    );
    let mut out = Vec::new();
    serve_reader_writer(&mut app, Cursor::new(input.as_bytes()), &mut out).expect("serve");
    let lines: Vec<String> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(lines.len(), 5);

    let parse_delta = |line: &str| -> SnapshotDelta {
        let v: Value = serde_json::from_str(line).unwrap();
        let text = v["result"]["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap()
    };

    assert!(parse_delta(&lines[0]).full.is_some());
    assert!(parse_delta(&lines[1]).is_unchanged());
    let delta_after_act = parse_delta(&lines[3]);
    assert_eq!(delta_after_act.updated.len(), 1);
    assert_eq!(delta_after_act.updated[0].value, Some(Some("hello".into())));
    assert!(parse_delta(&lines[4]).full.is_some());

    // CLI dispatcher with observer
    let mut cli_obs = AgentObserver::new();
    let c1 = dispatch_cli_args_with_observer(&mut app, Some(&mut cli_obs), &["observe"])
        .expect("cli observe 1");
    let d1: SnapshotDelta = serde_json::from_str(&c1).unwrap();
    assert!(d1.full.is_some());

    let c2 = dispatch_cli_args_with_observer(&mut app, Some(&mut cli_obs), &["observe"])
        .expect("cli observe 2");
    let d2: SnapshotDelta = serde_json::from_str(&c2).unwrap();
    assert!(d2.is_unchanged());
}
