//! Contract Tests: Collections & Scroll (`SelectionModel`, `Typeahead`, `TreeCollection`, `TreeChecked`, `ScrollModel`).

mod common;

use common::{assert_has_effect, assert_no_effects};
use uicraft_behaviors::{
    CheckedState, Effect, NodeId, Rect, ScrollModel, SelectionMode, SelectionModel, Size, TimerId,
    Timestamp, TreeChecked, TreeCollection, TreeNodeData, Typeahead, TypeaheadItem,
    virtual_visible_range,
};

#[test]
fn selection_model_idempotency_and_edge_cases() {
    let mut single = SelectionModel::new(SelectionMode::Single, false);
    assert_eq!(single.first_selected(), None);

    let e1 = single.select(NodeId(1));
    assert_has_effect(&e1, &Effect::SelectionChanged(vec![NodeId(1)]));
    // Chọn lại cùng phần tử -> không phát Effect dư thừa.
    assert_no_effects(&single.select(NodeId(1)));

    // Single mode + select_range chỉ chọn đúng target.
    let items = [NodeId(1), NodeId(2), NodeId(3)];
    single.select_range(&items, NodeId(3));
    assert_eq!(single.selected(), &[NodeId(3)]);

    // Multiple mode: select_range khi target không nằm trong items -> no-op.
    let mut multi = SelectionModel::new(SelectionMode::Multiple, true).with_initial([NodeId(1)]);
    assert_no_effects(&multi.select_range(&items, NodeId(99)));
}

#[test]
fn typeahead_exact_timeout_boundary_and_unicode_case_folding() {
    let items = vec![
        TypeaheadItem {
            id: NodeId(1),
            label: "Alpha".into(),
            disabled: false,
        },
        TypeaheadItem {
            id: NodeId(2),
            label: "Beta".into(),
            disabled: false,
        },
        TypeaheadItem {
            id: NodeId(3),
            label: "Beryllium".into(),
            disabled: false,
        },
    ];
    let mut ta = Typeahead::new(TimerId(1), 500);

    // t=100: gõ 'B' -> khớp Beta.
    let r1 = ta.handle_char("B", Timestamp(100), &items, None);
    assert_eq!(r1.matched, Some(NodeId(2)));

    // t=599 (elapsed = 499 < 500ms): vẫn nối tiếp buffer -> "be", rồi gõ "r" ở t=800 -> "ber" = Beryllium!
    let r2 = ta.handle_char("e", Timestamp(599), &items, r1.matched);
    assert_eq!(ta.query(), "be");
    let r3 = ta.handle_char("r", Timestamp(800), &items, r2.matched);
    assert_eq!(r3.matched, Some(NodeId(3)));
    assert_eq!(ta.query(), "ber");

    // t=1300 (elapsed = 500 >= 500ms): đúng mốc timeout -> tự reset buffer, 'a' khớp Alpha!
    let r4 = ta.handle_char("a", Timestamp(1300), &items, r3.matched);
    assert_eq!(r4.matched, Some(NodeId(1)));
    assert_eq!(ta.query(), "a");

    // Bỏ qua ký tự điều khiển (\n, \t).
    let ctrl = ta.handle_char("\n", Timestamp(1350), &items, r4.matched);
    assert!(ctrl.matched.is_none());
    assert_no_effects(&ctrl.effects);
}

#[test]
fn tree_deep_hierarchy_and_tri_state_with_disabled_child() {
    let mut tree = TreeCollection::new(
        vec![
            TreeNodeData {
                id: NodeId(1),
                label: "root".into(),
                parent: None,
                disabled: false,
            },
            TreeNodeData {
                id: NodeId(2),
                label: "sub".into(),
                parent: Some(NodeId(1)),
                disabled: false,
            },
            TreeNodeData {
                id: NodeId(3),
                label: "leaf_ok".into(),
                parent: Some(NodeId(2)),
                disabled: false,
            },
            TreeNodeData {
                id: NodeId(4),
                label: "leaf_locked".into(),
                parent: Some(NodeId(2)),
                disabled: true, // disabled -> bỏ qua khi tính cascade check!
            },
        ],
        [NodeId(1)],
    );

    // Mở 'sub' -> 4 hàng với depth 0, 1, 2, 2.
    let exp = tree.expand(NodeId(2));
    assert_has_effect(
        &exp,
        &Effect::OpenChanged {
            target: NodeId(2),
            open: true,
        },
    );
    assert_no_effects(&tree.expand(NodeId(2))); // idempotent!
    let rows = tree.visible_rows();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2].depth, 2);

    // Chỉ có 1 lá enabled (NodeId 3) -> tick NodeId 3 thì cả 'sub' lẫn 'root' đều thành Checked!
    let mut checked = TreeChecked::default();
    checked.toggle(&tree, NodeId(3));
    assert_eq!(checked.state_of(&tree, NodeId(2)), CheckedState::Checked);
    assert_eq!(checked.state_of(&tree, NodeId(1)), CheckedState::Checked);

    // Cố toggle node disabled -> no-op.
    assert_no_effects(&checked.toggle(&tree, NodeId(4)));
}

#[test]
fn scroll_model_four_directions_and_virtual_range_edges() {
    let mut scroll = ScrollModel::new(
        NodeId(1),
        Size {
            width: 200.0,
            height: 200.0,
        },
        Size {
            width: 500.0,
            height: 600.0,
        },
    );

    // Cuộn vượt biên âm -> clamp 0; gọi lại -> idempotent.
    assert_no_effects(&scroll.scroll_by(-50.0, -50.0));

    // scroll_into_view cả X lẫn Y.
    scroll.scroll_into_view(Rect {
        x: 350.0,
        y: 450.0,
        width: 50.0,
        height: 50.0,
    });
    assert_eq!(scroll.offset_x(), 200.0);
    assert_eq!(scroll.offset_y(), 300.0);

    // Nếu nội dung nhỏ hơn viewport -> vertical_thumb trả None!
    scroll.set_sizes(
        Size {
            width: 500.0,
            height: 600.0,
        },
        Size {
            width: 300.0,
            height: 400.0,
        },
    );
    assert_eq!(scroll.vertical_thumb(600.0, 24.0), None);
    assert_eq!(scroll.offset_y(), 0.0);

    // Virtualization edge cases: rỗng & đáy danh sách.
    assert_eq!(virtual_visible_range(0, 40.0, 0.0, 400.0, 2), 0..0);
    let bottom = virtual_visible_range(100, 40.0, 3800.0, 400.0, 3);
    assert_eq!(bottom.end, 100);
    assert!(bottom.start < 100);
}
