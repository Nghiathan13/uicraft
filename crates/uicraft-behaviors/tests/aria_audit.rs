//! Bộ kiểm định đầy đủ mọi quy tắc WAI-ARIA 1.2 & W3C ACT Rules trong `audit_semantics_tree`.

use uicraft_behaviors::{
    AriaViolationKind, CheckedState, InvalidState, LiveRegion, NodeId, NumericRange, Orientation,
    Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
};

fn base_window(children: impl IntoIterator<Item = NodeId>) -> SemanticsNode {
    SemanticsNode::new(NodeId(0), Role::Window, "App").with_children(children)
}

#[test]
fn grid_cells_and_column_headers_require_a_row() {
    let [root, grid, row, header, day] = [NodeId(0), NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
    let assemble = |with_row| {
        let mut tree = SemanticsTree::new(root);
        tree.push(base_window([grid]));
        let node = SemanticsNode::new(grid, Role::Grid, "Calendar");
        if with_row {
            tree.push(node.with_children([row]));
            tree.push(SemanticsNode::new(row, Role::GridRow, "").with_children([header, day]));
        } else {
            tree.push(node.with_children([header, day]));
        }
        tree.push(SemanticsNode::new(header, Role::ColumnHeader, "Monday"));
        tree.push(SemanticsNode::new(
            day,
            Role::GridCell,
            "Monday, November 23",
        ));
        tree
    };
    let flat = assemble(false).audit();
    for id in [header, day] {
        assert!(flat.iter().any(|violation| {
            violation.node == id
                && matches!(
                    violation.kind,
                    AriaViolationKind::InvalidRequiredContext { .. }
                )
        }));
    }
    assert!(assemble(true).audit().is_empty());
}

#[test]
fn valid_complete_aria_1_2_tree_has_zero_violations() {
    let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(11)));
    tree.push(base_window([
        NodeId(1),
        NodeId(2),
        NodeId(10),
        NodeId(20),
        NodeId(30),
        NodeId(40),
        NodeId(50),
        NodeId(60),
        NodeId(70),
    ]));

    // Heading level 1 (1-based)
    tree.push(SemanticsNode::new(NodeId(1), Role::Heading, "Dashboard").with_level(1));

    // Input invalid có error_message hợp lệ + labelled_by thay cho label trực tiếp
    tree.push(SemanticsNode::new(NodeId(2), Role::Label, "Email"));
    tree.push(
        SemanticsNode::new(NodeId(10), Role::TextInput, "")
            .with_labelled_by([NodeId(2)])
            .with_required(true)
            .with_invalid(InvalidState::True)
            .with_error_message(NodeId(70)),
    );

    // TabList -> Tab (selected + controls TabPanel) + TabPanel (labelled_by Tab)
    tree.push(
        SemanticsNode::new(NodeId(20), Role::TabList, "Sections")
            .with_orientation(Orientation::Horizontal)
            .with_children([NodeId(11), NodeId(12)]),
    );
    tree.push(
        SemanticsNode::new(NodeId(11), Role::Tab, "Overview")
            .with_selected(true)
            .with_controls([NodeId(30)]),
    );
    tree.push(SemanticsNode::new(NodeId(12), Role::Tab, "Settings").with_selected(false));
    tree.push(
        SemanticsNode::new(NodeId(30), Role::TabPanel, "Overview Panel")
            .with_labelled_by([NodeId(11)]),
    );

    // RadioGroup -> Group -> Radio (lồng Group hợp lệ theo ARIA 1.2)
    tree.push(SemanticsNode::new(NodeId(40), Role::RadioGroup, "Plan").with_children([NodeId(41)]));
    tree.push(
        SemanticsNode::new(NodeId(41), Role::Group, "Paid Plans").with_children([NodeId(42)]),
    );
    tree.push(
        SemanticsNode::new(NodeId(42), Role::Radio, "Pro").with_checked(CheckedState::Checked),
    );

    // Listbox ảo hóa có set_size + pos_in_set (1-based) + active_descendant hợp lệ
    tree.push(
        SemanticsNode::new(NodeId(50), Role::Listbox, "Users")
            .with_set_size(100)
            .with_active_descendant(NodeId(51))
            .with_children([NodeId(51)]),
    );
    tree.push(
        SemanticsNode::new(NodeId(51), Role::ListboxOption, "Alice")
            .with_pos_in_set(15)
            .with_selected(true),
    );

    // Tree -> TreeItem (level 1) -> TreeItem (level 2)
    tree.push(SemanticsNode::new(NodeId(60), Role::Tree, "Files").with_children([NodeId(61)]));
    tree.push(
        SemanticsNode::new(NodeId(61), Role::TreeItem, "src")
            .with_level(1)
            .with_expanded(true)
            .with_children([NodeId(62)]),
    );
    tree.push(SemanticsNode::new(NodeId(62), Role::TreeItem, "main.rs").with_level(2));

    // Live Region thông báo lỗi
    tree.push(
        SemanticsNode::new(NodeId(70), Role::Alert, "Email không hợp lệ")
            .with_live(LiveRegion::Assertive)
            .with_live_atomic(true),
    );

    let violations = audit_semantics_tree(&tree);
    assert!(
        violations.is_empty(),
        "Không được có vi phạm: {violations:?}"
    );
}

#[test]
fn detects_structural_and_focus_violations() {
    // 1. Missing root
    let empty = SemanticsTree::new(NodeId(0));
    assert_eq!(empty.audit()[0].kind, AriaViolationKind::MissingRoot);

    // 2. Duplicate ID, Dangling child, Orphan node, Focused disabled node
    let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(2)));
    tree.push(base_window([NodeId(1), NodeId(2), NodeId(999)]));
    tree.push(SemanticsNode::new(NodeId(1), Role::Button, "OK"));
    tree.push(SemanticsNode::new(NodeId(1), Role::Button, "OK dup"));
    tree.push(SemanticsNode::new(NodeId(2), Role::Button, "Disabled").with_disabled(true));
    tree.push(SemanticsNode::new(NodeId(3), Role::Button, "Orphan"));

    let kinds: Vec<_> = tree.audit().into_iter().map(|v| v.kind).collect();
    assert!(kinds.contains(&AriaViolationKind::DuplicateNodeId));
    assert!(kinds.contains(&AriaViolationKind::DanglingChild(NodeId(999))));
    assert!(kinds.contains(&AriaViolationKind::OrphanNode));
    assert!(kinds.contains(&AriaViolationKind::FocusedDisabledNode));

    // 3. Invalid focus + Cycle/multiple parents
    let mut cycle = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(404)));
    cycle.push(base_window([NodeId(1), NodeId(2)]));
    cycle.push(SemanticsNode::new(NodeId(1), Role::Group, "A").with_children([NodeId(3)]));
    cycle.push(SemanticsNode::new(NodeId(2), Role::Group, "B").with_children([NodeId(3)]));
    cycle.push(SemanticsNode::new(NodeId(3), Role::Button, "Shared"));
    let c_kinds: Vec<_> = cycle.audit().into_iter().map(|v| v.kind).collect();
    assert!(c_kinds.contains(&AriaViolationKind::InvalidFocus));
    assert!(c_kinds.contains(&AriaViolationKind::MultipleParentsOrCycle));
}

#[test]
fn detects_missing_accessible_names_and_required_states() {
    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(base_window([
        NodeId(1),
        NodeId(2),
        NodeId(3),
        NodeId(4),
        NodeId(5),
        NodeId(6),
        NodeId(7),
        NodeId(8),
        NodeId(9),
    ]));
    // Button rỗng tên -> MissingAccessibleName
    tree.push(SemanticsNode::new(NodeId(1), Role::Button, "   "));
    // CheckBox thiếu checked
    tree.push(SemanticsNode::new(NodeId(2), Role::CheckBox, "Agree"));
    // Switch thiếu checked
    tree.push(SemanticsNode::new(NodeId(3), Role::Switch, "Dark"));
    // ComboBox thiếu expanded
    tree.push(SemanticsNode::new(NodeId(4), Role::ComboBox, "Country"));
    // Slider thiếu value & range
    tree.push(SemanticsNode::new(NodeId(5), Role::Slider, "Volume"));
    // Heading thiếu level
    tree.push(SemanticsNode::new(NodeId(6), Role::Heading, "Title"));
    // Heading level = 7 (ngoài 1..=6)
    tree.push(SemanticsNode::new(NodeId(7), Role::Heading, "Bad").with_level(7));
    // Slider có min > max
    let mut bad_slider = SemanticsNode::new(NodeId(8), Role::Slider, "Broken");
    bad_slider.value = Some(f64::NAN);
    bad_slider.range = Some(NumericRange {
        min: 100.0,
        max: 10.0,
        step: -1.0,
    });
    tree.push(bad_slider);
    tree.push(SemanticsNode::new(NodeId(9), Role::ProgressIndicator, ""));

    let v = tree.audit();
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(1) && x.kind == AriaViolationKind::MissingAccessibleName)
    );
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(9) && x.kind == AriaViolationKind::MissingAccessibleName)
    );
    assert!(v.iter().any(
        |x| x.node == NodeId(2) && x.kind == AriaViolationKind::MissingRequiredState("checked")
    ));
    assert!(v.iter().any(
        |x| x.node == NodeId(3) && x.kind == AriaViolationKind::MissingRequiredState("checked")
    ));
    assert!(
        v.iter().any(|x| x.node == NodeId(4)
            && x.kind == AriaViolationKind::MissingRequiredState("expanded"))
    );
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(5)
                && x.kind == AriaViolationKind::MissingRequiredState("value"))
    );
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(5)
                && x.kind == AriaViolationKind::MissingRequiredState("range"))
    );
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(6)
                && x.kind == AriaViolationKind::MissingRequiredState("level"))
    );
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(7) && x.kind == AriaViolationKind::InvalidLevel(7))
    );
    assert!(
        v.iter()
            .any(|x| x.node == NodeId(8) && x.kind == AriaViolationKind::InvalidRange)
    );
}

#[test]
fn detects_required_context_and_relationship_violations() {
    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(base_window([
        NodeId(1),
        NodeId(2),
        NodeId(3),
        NodeId(4),
        NodeId(5),
        NodeId(6),
        NodeId(7),
        NodeId(8),
    ]));
    // Tab nằm trực tiếp trong Window (sai! phải nằm trong TabList)
    tree.push(SemanticsNode::new(NodeId(1), Role::Tab, "Stray Tab").with_selected(false));
    // ListboxOption ngoài Listbox + pos_in_set = 0 (phải >= 1)
    tree.push(SemanticsNode::new(NodeId(2), Role::ListboxOption, "Stray Opt").with_pos_in_set(0));
    // MenuItem ngoài Menu/MenuBar
    tree.push(SemanticsNode::new(NodeId(3), Role::MenuItem, "Stray Item"));
    // TreeItem ngoài Tree
    tree.push(SemanticsNode::new(
        NodeId(4),
        Role::TreeItem,
        "Stray TreeItem",
    ));
    // GridCell ngoài GridRow
    tree.push(SemanticsNode::new(NodeId(5), Role::GridCell, "Stray Cell"));
    // Radio ngoài RadioGroup
    tree.push(
        SemanticsNode::new(NodeId(6), Role::Radio, "Stray Radio")
            .with_checked(CheckedState::Unchecked),
    );
    // Input có error_message nhưng thiếu invalid + trỏ dangling controls/described_by
    tree.push(
        SemanticsNode::new(NodeId(7), Role::TextInput, "Name")
            .with_error_message(NodeId(8))
            .with_controls([NodeId(777)])
            .with_described_by([NodeId(888)])
            .with_active_descendant(NodeId(8)),
    );
    // NodeId(8) disabled -> active_descendant trỏ vào đây phải bị bắt lỗi!
    tree.push(SemanticsNode::new(NodeId(8), Role::Label, "Err").with_disabled(true));

    let v = tree.audit();
    for bad_ctx_id in [
        NodeId(1),
        NodeId(2),
        NodeId(3),
        NodeId(4),
        NodeId(5),
        NodeId(6),
    ] {
        assert!(
            v.iter().any(|x| x.node == bad_ctx_id
                && matches!(x.kind, AriaViolationKind::InvalidRequiredContext { .. })),
            "Phải bắt lỗi sai Required Context cho {bad_ctx_id:?}"
        );
    }
    assert!(v.iter().any(|x| x.node == NodeId(2)
        && matches!(x.kind, AriaViolationKind::InvalidSetPosition { pos: 0, .. })));
    assert!(v.iter().any(|x| x.node == NodeId(7)
        && x.kind == AriaViolationKind::ErrorMessageWithoutInvalid));
    assert!(v.iter().any(|x| x.node == NodeId(7)
        && x.kind
            == AriaViolationKind::DanglingRelation {
                relation: "controls",
                target: NodeId(777)
            }));
    assert!(v.iter().any(|x| x.node == NodeId(7)
        && x.kind
            == AriaViolationKind::DanglingRelation {
                relation: "described_by",
                target: NodeId(888)
            }));
    assert!(
        v.iter().any(|x| x.node == NodeId(7)
            && x.kind == AriaViolationKind::DisabledActiveDescendant(NodeId(8)))
    );
}
