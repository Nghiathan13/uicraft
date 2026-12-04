//! Bộ kiểm định WAI-ARIA 1.2 <-> AccessKit (`uicraft-runtime::a11y`):
//! Đảm bảo 100% Role, thuộc tính Widget, Live Region, Relationship dịch lossless sang AccessKit,
//! và mọi `ActionRequest` từ Screen Reader dịch chính xác ngược về `InputEvent::SemanticAction`.

use accesskit::{
    Action as AkAction, ActionData, ActionRequest, Invalid as AkInvalid, Live as AkLive,
    NodeId as AkNodeId, Orientation as AkOrientation, Role as AkRole,
    SortDirection as AkSortDirection, Toggled, TreeId,
};
use uicraft_behaviors::{
    CheckedState, ColumnSortDirection, InputEvent, InvalidState, LiveRegion, NodeId, Orientation,
    Rect, Role, SemanticAction, SemanticsNode, SemanticsTree,
};
use uicraft_runtime::a11y::{from_action_request, to_tree_update};

#[test]
fn password_text_is_masked_before_reaching_the_native_adapter() {
    let id = NodeId(1);
    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Password form").with_children([id]));
    tree.push(
        SemanticsNode::new(id, Role::PasswordInput, "Password")
            .with_text_value("ééé")
            .with_secret(),
    );
    assert!(tree.audit().is_empty());

    let update = to_tree_update(&tree, 1.0);
    let (_, password) = update
        .nodes
        .iter()
        .find(|(node, _)| *node == AkNodeId(1))
        .unwrap();
    assert_eq!(password.role(), AkRole::PasswordInput);
    assert_eq!(password.value(), Some("•••"));
    assert!(password.supports_action(AkAction::SetValue));
}

#[test]
fn maps_all_aria_1_2_attributes_and_relationships_losslessly_to_accesskit() {
    let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(10)));
    tree.push(
        SemanticsNode::new(NodeId(0), Role::Window, "ARIA Conformance").with_children([
            NodeId(1),
            NodeId(2),
            NodeId(3),
            NodeId(10),
            NodeId(11),
            NodeId(20),
            NodeId(30),
            NodeId(40),
            NodeId(50),
            NodeId(60),
        ]),
    );
    tree.push(SemanticsNode::new(NodeId(1), Role::Label, "Email Address"));
    tree.push(SemanticsNode::new(
        NodeId(2),
        Role::Tooltip,
        "Dùng email công việc",
    ));
    tree.push(
        SemanticsNode::new(NodeId(3), Role::Alert, "Email sai định dạng")
            .with_live(LiveRegion::Assertive)
            .with_live_atomic(true),
    );
    tree.push(
        SemanticsNode::new(NodeId(10), Role::TextInput, "")
            .with_labelled_by([NodeId(1)])
            .with_described_by([NodeId(2)])
            .with_error_message(NodeId(3))
            .with_invalid(InvalidState::Spelling)
            .with_required(true)
            .with_placeholder("name@company.com")
            .with_text_value("abc"),
    );
    // Read-only textbox không được quảng bá SetValue action!
    tree.push(
        SemanticsNode::new(NodeId(11), Role::TextInput, "Readonly ID")
            .with_read_only(true)
            .with_text_value("USR-001"),
    );
    // Toggle button dùng aria-pressed (mixed) -> AccessKit Toggled::Mixed
    tree.push(
        SemanticsNode::new(NodeId(20), Role::Button, "Bold")
            .with_pressed(CheckedState::Indeterminate),
    );
    // Listbox ảo hóa: set_size=50, pos_in_set=10 (1-based) -> AccessKit position_in_set=9 (0-based)!
    tree.push(
        SemanticsNode::new(NodeId(30), Role::Listbox, "Virtual Items")
            .with_multiselectable(true)
            .with_orientation(Orientation::Vertical)
            .with_set_size(50)
            .with_active_descendant(NodeId(31))
            .with_controls([NodeId(40)])
            .with_children([NodeId(31)]),
    );
    tree.push(
        SemanticsNode::new(NodeId(31), Role::ListboxOption, "Item 10")
            .with_pos_in_set(10)
            .with_selected(true),
    );
    // Heading level 2 (1-based) -> AccessKit level=1 (0-based)!
    tree.push(SemanticsNode::new(NodeId(40), Role::Heading, "Details").with_level(2));
    // Status live polite
    tree.push(SemanticsNode::new(NodeId(50), Role::Status, "Đã lưu").with_live(LiveRegion::Polite));
    tree.push(SemanticsNode::new(NodeId(60), Role::Grid, "Models").with_children([NodeId(61)]));
    tree.push(SemanticsNode::new(NodeId(61), Role::GridRow, "Header").with_children([NodeId(62)]));
    tree.push(
        SemanticsNode::new(NodeId(62), Role::ColumnHeader, "Model")
            .with_sort_direction(ColumnSortDirection::Descending)
            .with_children([NodeId(63)]),
    );
    tree.push(SemanticsNode::new(NodeId(63), Role::Button, "Model"));

    assert!(
        tree.audit().is_empty(),
        "Cây mẫu phải đạt chuẩn 100%: {:?}",
        tree.audit()
    );

    let update = to_tree_update(&tree, 1.5);
    assert_eq!(update.focus, AkNodeId(10));

    let find_ak = |id: u64| {
        update
            .nodes
            .iter()
            .find(|(nid, _)| *nid == AkNodeId(id))
            .map(|(_, n)| n)
            .expect("Phải tìm thấy AccessKit node")
    };

    let input = find_ak(10);
    assert_eq!(input.role(), AkRole::TextInput);
    assert_eq!(input.labelled_by(), &[AkNodeId(1)]);
    assert_eq!(input.described_by(), &[AkNodeId(2)]);
    assert_eq!(input.error_message(), Some(AkNodeId(3)));
    assert_eq!(input.invalid(), Some(AkInvalid::Spelling));
    assert!(input.is_required());
    assert_eq!(input.placeholder(), Some("name@company.com"));
    assert_eq!(input.value(), Some("abc"));
    assert!(input.supports_action(AkAction::SetValue));

    let label = find_ak(1);
    assert_eq!(label.role(), AkRole::Label);
    assert_eq!(label.value(), Some("Email Address"));
    assert_eq!(label.label(), None);
    assert!(label.live().is_none());
    assert!(!label.supports_action(AkAction::Focus));
    assert!(!label.supports_action(AkAction::Click));

    let ro = find_ak(11);
    assert!(ro.is_read_only());
    assert!(ro.supports_action(AkAction::Focus));
    assert!(!ro.supports_action(AkAction::SetValue));

    let toggle = find_ak(20);
    assert_eq!(toggle.toggled(), Some(Toggled::Mixed));

    let lb = find_ak(30);
    assert!(lb.is_multiselectable());
    assert_eq!(lb.orientation(), Some(AkOrientation::Vertical));
    assert_eq!(lb.size_of_set(), Some(50));
    assert_eq!(lb.active_descendant(), Some(AkNodeId(31)));
    assert_eq!(lb.controls(), &[AkNodeId(40)]);

    let opt = find_ak(31);
    assert_eq!(opt.position_in_set(), Some(9)); // 10 (1-based) -> 9 (0-based)
    assert_eq!(opt.is_selected(), Some(true));

    let heading = find_ak(40);
    assert_eq!(heading.role(), AkRole::Heading);
    assert_eq!(heading.level(), Some(1)); // 2 (1-based) -> 1 (0-based)

    let alert = find_ak(3);
    assert_eq!(alert.live(), Some(AkLive::Assertive));
    assert!(alert.is_live_atomic());

    let status = find_ak(50);
    assert_eq!(status.role(), AkRole::Status);
    assert_eq!(status.live(), Some(AkLive::Polite));

    let header = find_ak(62);
    assert_eq!(header.sort_direction(), Some(AkSortDirection::Descending));
    assert_eq!(header.description(), Some("Sorted descending"));
    assert!(!header.supports_action(AkAction::Click));
    assert!(find_ak(63).supports_action(AkAction::Click));
}

#[test]
fn maps_every_role_variant_and_blocks_disabled_actions() {
    let roles = [
        (Role::Window, AkRole::Window),
        (Role::Group, AkRole::Group),
        (Role::Region, AkRole::Region),
        (Role::Navigation, AkRole::Navigation),
        (Role::Toolbar, AkRole::Toolbar),
        (Role::Heading, AkRole::Heading),
        (Role::Link, AkRole::Link),
        (Role::Button, AkRole::Button),
        (Role::CheckBox, AkRole::CheckBox),
        (Role::Switch, AkRole::Switch),
        (Role::RadioGroup, AkRole::RadioGroup),
        (Role::Radio, AkRole::RadioButton),
        (Role::TabList, AkRole::TabList),
        (Role::Tab, AkRole::Tab),
        (Role::TabPanel, AkRole::TabPanel),
        (Role::Listbox, AkRole::ListBox),
        (Role::ListboxOption, AkRole::ListBoxOption),
        (Role::MenuBar, AkRole::MenuBar),
        (Role::Menu, AkRole::Menu),
        (Role::MenuItem, AkRole::MenuItem),
        (Role::MenuItemCheckBox, AkRole::MenuItemCheckBox),
        (Role::MenuItemRadio, AkRole::MenuItemRadio),
        (Role::Tree, AkRole::Tree),
        (Role::TreeItem, AkRole::TreeItem),
        (Role::Grid, AkRole::Grid),
        (Role::GridRow, AkRole::Row),
        (Role::GridCell, AkRole::GridCell),
        (Role::ColumnHeader, AkRole::ColumnHeader),
        (Role::RowHeader, AkRole::RowHeader),
        (Role::ComboBox, AkRole::ComboBox),
        (Role::SearchBox, AkRole::SearchInput),
        (Role::SpinButton, AkRole::SpinButton),
        (Role::Splitter, AkRole::Splitter),
        (Role::Slider, AkRole::Slider),
        (Role::ProgressIndicator, AkRole::ProgressIndicator),
        (Role::Meter, AkRole::Meter),
        (Role::TextInput, AkRole::TextInput),
        (Role::MultilineTextInput, AkRole::MultilineTextInput),
        (Role::PasswordInput, AkRole::PasswordInput),
        (Role::ScrollBar, AkRole::ScrollBar),
        (Role::Tooltip, AkRole::Tooltip),
        (Role::Dialog, AkRole::Dialog),
        (Role::AlertDialog, AkRole::AlertDialog),
        (Role::Alert, AkRole::Alert),
        (Role::Status, AkRole::Status),
        (Role::Label, AkRole::Label),
        (Role::Image, AkRole::Image),
        (Role::List, AkRole::List),
        (Role::ListItem, AkRole::ListItem),
        (Role::DescriptionList, AkRole::DescriptionList),
        (Role::Term, AkRole::Term),
        (Role::Definition, AkRole::Definition),
    ];

    let mut tree = SemanticsTree::new(NodeId(0));
    let child_ids: Vec<NodeId> = (1..=roles.len() as u64).map(NodeId).collect();
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "All Roles").with_children(child_ids));
    for (idx, &(role, _)) in roles.iter().enumerate() {
        tree.push(
            SemanticsNode::new(NodeId(idx as u64 + 1), role, format!("Node {idx}"))
                .with_bounds(Rect {
                    x: 1.0,
                    y: 2.0,
                    width: 10.0,
                    height: 10.0,
                })
                .with_disabled(true),
        );
    }

    let update = to_tree_update(&tree, 1.0);
    for (idx, &(_, expected_ak_role)) in roles.iter().enumerate() {
        let nid = AkNodeId(idx as u64 + 1);
        let (_, ak_node) = update.nodes.iter().find(|(id, _)| *id == nid).unwrap();
        assert_eq!(ak_node.role(), expected_ak_role);
        assert!(ak_node.is_disabled());
        assert!(!ak_node.supports_action(AkAction::Click));
        assert!(!ak_node.supports_action(AkAction::SetValue));
        assert!(!ak_node.supports_action(AkAction::Increment));
    }
}

#[test]
fn round_trips_all_supported_os_action_requests() {
    let cases = [
        (AkAction::Click, None, Some(SemanticAction::Click)),
        (AkAction::Focus, None, Some(SemanticAction::Focus)),
        (AkAction::Increment, None, Some(SemanticAction::Increment)),
        (AkAction::Decrement, None, Some(SemanticAction::Decrement)),
        (
            AkAction::SetValue,
            Some(ActionData::NumericValue(75.5)),
            Some(SemanticAction::SetValue(75.5)),
        ),
        (
            AkAction::SetValue,
            Some(ActionData::Value("Xin chào".into())),
            Some(SemanticAction::SetText("Xin chào".into())),
        ),
        (AkAction::Collapse, None, None),
    ];

    for (ak_action, data, expected) in cases {
        let res = from_action_request(ActionRequest {
            action: ak_action,
            target_tree: TreeId::ROOT,
            target_node: AkNodeId(42),
            data,
        });
        match expected {
            Some(exp) => assert!(matches!(
                res,
                Some(InputEvent::SemanticAction {
                    target: NodeId(42),
                    action
                }) if action == exp
            )),
            None => assert!(res.is_none()),
        }
    }
}
