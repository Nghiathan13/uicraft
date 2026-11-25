//! Bộ kiểm định `uicraft-agent`: Snapshot WAI-ARIA 1.2, Query, Act và toàn bộ Guardrails
//! (`secret`, `off_limits` đệ quy, `confirm`, `disabled`, `read_only`).

use uicraft_agent::{
    ActOutcome, ActStep, AgentAction, AgentError, AgentQuery, AgentTarget, act, format_ref,
    parse_ref, query, snapshot,
};
use uicraft_behaviors::{
    CheckedState, InvalidState, LiveRegion, NodeId, Role, SemanticAction, SemanticsNode,
    SemanticsTree,
};

struct MockApp {
    tree: SemanticsTree,
    actions: Vec<(NodeId, SemanticAction)>,
}

impl AgentTarget for MockApp {
    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.clone())
    }

    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        self.actions.push((target, action.clone()));
        if let Some(node) = self.tree.nodes.iter_mut().find(|n| n.id == target) {
            match action {
                SemanticAction::SetText(t) => node.text_value = Some(t),
                SemanticAction::SetValue(v) => {
                    node.value = Some(v);
                    node.value_text = Some(format!("{v:.0}%"));
                }
                _ => {}
            }
        }
    }
}

fn rich_app() -> MockApp {
    let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(21)));
    tree.push(
        SemanticsNode::new(NodeId(0), Role::Window, "Billing").with_children([
            NodeId(1),
            NodeId(2),
            NodeId(3),
            NodeId(4),
            NodeId(5),
            NodeId(20),
            NodeId(30),
        ]),
    );
    tree.push(
        SemanticsNode::new(NodeId(1), Role::TextInput, "Email")
            .with_required(true)
            .with_invalid(InvalidState::True)
            .with_text_value("bad@"),
    );
    tree.push(
        SemanticsNode::new(NodeId(2), Role::TextInput, "Invoice Code")
            .with_read_only(true)
            .with_text_value("INV-999"),
    );
    tree.push(
        SemanticsNode::new(NodeId(3), Role::Button, "Bold").with_pressed(CheckedState::Checked),
    );
    tree.push(
        SemanticsNode::new(NodeId(4), Role::Slider, "Budget")
            .with_numeric(40.0, 0.0, 100.0, 5.0)
            .with_value_text("40%"),
    );
    tree.push(
        SemanticsNode::new(NodeId(5), Role::Status, "Đã đồng bộ").with_live(LiveRegion::Polite),
    );
    // Nhóm off_limits chứa node con đang focus -> cả nhóm & focus đều phải bị ẩn!
    tree.push(
        SemanticsNode::new(NodeId(20), Role::Group, "Admin Panel")
            .with_off_limits()
            .with_children([NodeId(21)]),
    );
    tree.push(SemanticsNode::new(
        NodeId(21),
        Role::Button,
        "Wipe Database",
    ));
    // Node xác nhận nguy hiểm
    tree.push(
        SemanticsNode::new(NodeId(30), Role::Button, "Charge Card")
            .with_confirm("Thanh toán $99 ngay lập tức"),
    );

    MockApp {
        tree,
        actions: Vec::new(),
    }
}

#[test]
fn snapshot_exposes_aria_1_2_metadata_and_hides_off_limits_subtree() {
    let app = rich_app();
    assert_eq!(parse_ref(&format_ref(NodeId(42))), Some(NodeId(42)));
    assert_eq!(parse_ref("bad"), None);

    let snap = snapshot(&app).unwrap();
    // NodeId(21) là con của NodeId(20) off_limits -> bị ẩn cả khỏi components lẫn focused!
    assert!(snap.focused.is_none());
    assert!(snap.components.iter().all(|c| c.ref_id != "n21"));

    let email = snap.components.iter().find(|c| c.ref_id == "n1").unwrap();
    assert!(email.required);
    assert_eq!(email.invalid.as_deref(), Some("true"));

    let readonly = snap.components.iter().find(|c| c.ref_id == "n2").unwrap();
    assert!(readonly.read_only);
    assert_eq!(readonly.actions, vec!["focus"]);

    let bold = snap.components.iter().find(|c| c.ref_id == "n3").unwrap();
    assert_eq!(bold.pressed.as_deref(), Some("true"));

    let budget = snap.components.iter().find(|c| c.ref_id == "n4").unwrap();
    assert_eq!(budget.value.as_deref(), Some("40%"));

    let status = snap.components.iter().find(|c| c.ref_id == "n5").unwrap();
    assert_eq!(status.live.as_deref(), Some("polite"));
}

#[test]
fn act_blocks_off_limits_descendant_readonly_and_enforces_confirm() {
    let mut app = rich_app();

    // Con của vùng off_limits vẫn bị chặn tuyệt đối!
    assert_eq!(
        act(
            &mut app,
            ActStep {
                ref_id: "n21".into(),
                action: AgentAction::Click,
                confirmed: true,
            }
        ),
        Err(AgentError::OffLimits("n21".into()))
    );

    // Textbox read_only từ chối SetText nhưng cho phép Focus.
    assert!(matches!(
        act(
            &mut app,
            ActStep {
                ref_id: "n2".into(),
                action: AgentAction::SetText {
                    text: "HACK".into()
                },
                confirmed: false,
            }
        ),
        Err(AgentError::UnsupportedAction { .. })
    ));
    assert!(matches!(
        act(
            &mut app,
            ActStep {
                ref_id: "n2".into(),
                action: AgentAction::Focus,
                confirmed: false,
            }
        ),
        Ok(ActOutcome::Applied { .. })
    ));

    // Guardrail `confirm` cho phép `Focus` không cần confirm, nhưng chặn `Click` nếu confirmed=false.
    assert!(matches!(
        act(
            &mut app,
            ActStep {
                ref_id: "n30".into(),
                action: AgentAction::Focus,
                confirmed: false,
            }
        ),
        Ok(ActOutcome::Applied { .. })
    ));
    assert!(matches!(
        act(
            &mut app,
            ActStep {
                ref_id: "n30".into(),
                action: AgentAction::Click,
                confirmed: false,
            }
        ),
        Ok(ActOutcome::NeedsConfirmation { .. })
    ));

    // Query tìm nút Charge Card (không phân biệt hoa/thường).
    let found = query(
        &app,
        &AgentQuery {
            role: Some(Role::Button),
            text: Some("charge".into()),
            only_enabled: true,
        },
    )
    .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].ref_id, "n30");
}
