//! Contract Tests: Overlays, Geometry & Semantics (`Disclosure`, `LayerStack`, `PopupPlacement`, `SemanticsTree`).

mod common;

use common::{assert_has_effect, assert_no_effects, assert_semantics_strict};
use uicraft_behaviors::{
    Disclosure, Effect, LayerStack, NodeId, PopupAlign, PopupOptions, PopupSide, Rect, Role,
    SemanticsNode, SemanticsTree, Size, compute_popup_position,
};

#[test]
fn disclosure_and_layer_stack_contracts() {
    let mut d = Disclosure::new(NodeId(10), false);
    assert_no_effects(&d.close());
    assert_has_effect(
        &d.toggle(),
        &Effect::OpenChanged {
            target: NodeId(10),
            open: true,
        },
    );
    assert_no_effects(&d.open());
    assert_has_effect(
        &d.toggle(),
        &Effect::OpenChanged {
            target: NodeId(10),
            open: false,
        },
    );

    // LayerStack: đẩy lại phần tử đã có sẽ đưa nó lên đỉnh trên cùng (không bị trùng).
    let mut stack = LayerStack::new();
    assert!(stack.is_empty());
    stack.push(NodeId(1));
    stack.push(NodeId(2));
    stack.push(NodeId(1)); // đưa 1 lên trên 2
    assert!(stack.is_top(NodeId(1)));
    stack.remove(NodeId(1));
    assert!(stack.is_top(NodeId(2)));
    stack.remove(NodeId(2));
    assert!(stack.is_empty());
}

#[test]
fn popup_placement_all_flip_and_clamp_corners() {
    let viewport = Size {
        width: 800.0,
        height: 600.0,
    };
    let popup = Size {
        width: 200.0,
        height: 180.0,
    };

    // 1. Góc trên-trái sát mép -> ưu tiên Top nhưng không đủ chỗ -> lật xuống Bottom & clamp trái.
    let tl = compute_popup_position(
        Rect {
            x: 0.0,
            y: 10.0,
            width: 80.0,
            height: 30.0,
        },
        popup,
        viewport,
        PopupOptions {
            preferred_side: PopupSide::Top,
            align: PopupAlign::Start,
            offset: 6.0,
            viewport_padding: 12.0,
            ..PopupOptions::default()
        },
    );
    assert_eq!(tl.side, PopupSide::Bottom);
    assert_eq!(tl.rect.x, 12.0);
    assert_eq!(tl.rect.y, 46.0);
    assert_eq!(tl.arrow_offset, Some(28.0)); // anchor center = 40, rect.x = 12 -> 28

    // 2. Góc dưới-phải -> ưu tiên Bottom nhưng tràn -> lật lên Top & Align::End bám mép phải.
    let br = compute_popup_position(
        Rect {
            x: 680.0,
            y: 540.0,
            width: 100.0,
            height: 40.0,
        },
        popup,
        viewport,
        PopupOptions {
            preferred_side: PopupSide::Bottom,
            align: PopupAlign::End,
            offset: 6.0,
            viewport_padding: 12.0,
            ..PopupOptions::default()
        },
    );
    assert_eq!(br.side, PopupSide::Top);
    assert_eq!(br.rect.x, 580.0); // 680 + 100 - 200
    assert_eq!(br.rect.y, 354.0); // 540 - 6 - 180
    assert_eq!(br.arrow_offset, Some(150.0)); // anchor center = 730, rect.x = 580 -> 150
}

#[test]
fn semantics_tree_validates_dangling_children_and_marks() {
    let mut good = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(1)));
    good.push(SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([NodeId(1)]));
    good.push(
        SemanticsNode::new(NodeId(1), Role::PasswordInput, "API Key")
            .with_text_value("sk-live-123")
            .with_secret()
            .with_off_limits(),
    );
    assert_semantics_strict(&good);

    let key_node = good.find(NodeId(1)).unwrap();
    assert!(key_node.agent.secret);
    assert!(key_node.agent.off_limits);

    // Cây có child trỏ vào NodeId không tồn tại -> is_valid() phải trả false!
    let mut bad = SemanticsTree::new(NodeId(0));
    bad.push(SemanticsNode::new(NodeId(0), Role::Window, "Broken").with_children([NodeId(999)]));
    assert!(!bad.is_valid());
}
