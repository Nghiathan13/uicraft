//! Cầu nối Accessibility (`uicraft-behaviors::SemanticsTree` <-> `AccessKit`) chuẩn **WAI-ARIA 1.2**.
//! Dịch hai chiều không mất mát thông tin:
//! - Chiều đi: `SemanticsTree` -> `accesskit::TreeUpdate` đẩy lên OS (Orca / VoiceOver / Narrator).
//! - Chiều về: `accesskit::ActionRequest` -> `InputEvent::SemanticAction` gửi vào `App`.

use accesskit::{
    Action as AkAction, ActionData, ActionRequest, Invalid as AkInvalid, Live as AkLive,
    Node as AkNode, NodeId as AkNodeId, Orientation as AkOrientation, Rect as AkRect,
    Role as AkRole, SortDirection as AkSortDirection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use uicraft_behaviors::{
    CheckedState, ColumnSortDirection, InputEvent, InvalidState, LiveRegion, NodeId, Orientation,
    Role, SemanticAction, SemanticsNode, SemanticsTree,
};

fn to_ak_id(id: NodeId) -> AkNodeId {
    AkNodeId(id.0)
}

fn to_ak_ids(ids: &[NodeId]) -> Vec<AkNodeId> {
    ids.iter().copied().map(to_ak_id).collect()
}

fn to_ak_toggled(state: CheckedState) -> Toggled {
    match state {
        CheckedState::Unchecked => Toggled::False,
        CheckedState::Checked => Toggled::True,
        CheckedState::Indeterminate => Toggled::Mixed,
    }
}

fn to_ak_role(role: Role) -> AkRole {
    match role {
        Role::Window => AkRole::Window,
        Role::Group => AkRole::Group,
        Role::Region => AkRole::Region,
        Role::Navigation => AkRole::Navigation,
        Role::Toolbar => AkRole::Toolbar,
        Role::Heading => AkRole::Heading,
        Role::Link => AkRole::Link,
        Role::Button => AkRole::Button,
        Role::CheckBox => AkRole::CheckBox,
        Role::Switch => AkRole::Switch,
        Role::RadioGroup => AkRole::RadioGroup,
        Role::Radio => AkRole::RadioButton,
        Role::TabList => AkRole::TabList,
        Role::Tab => AkRole::Tab,
        Role::TabPanel => AkRole::TabPanel,
        Role::Listbox => AkRole::ListBox,
        Role::ListboxOption => AkRole::ListBoxOption,
        Role::MenuBar => AkRole::MenuBar,
        Role::Menu => AkRole::Menu,
        Role::MenuItem => AkRole::MenuItem,
        Role::Tree => AkRole::Tree,
        Role::TreeItem => AkRole::TreeItem,
        Role::Grid => AkRole::Grid,
        Role::GridRow => AkRole::Row,
        Role::GridCell => AkRole::GridCell,
        Role::ColumnHeader => AkRole::ColumnHeader,
        Role::RowHeader => AkRole::RowHeader,
        Role::ComboBox => AkRole::ComboBox,
        Role::SearchBox => AkRole::SearchInput,
        Role::SpinButton => AkRole::SpinButton,
        Role::Splitter => AkRole::Splitter,
        Role::Slider => AkRole::Slider,
        Role::ProgressIndicator => AkRole::ProgressIndicator,
        Role::Meter => AkRole::Meter,
        Role::TextInput => AkRole::TextInput,
        Role::MultilineTextInput => AkRole::MultilineTextInput,
        Role::PasswordInput => AkRole::PasswordInput,
        Role::ScrollBar => AkRole::ScrollBar,
        Role::Tooltip => AkRole::Tooltip,
        Role::Dialog => AkRole::Dialog,
        Role::AlertDialog => AkRole::AlertDialog,
        Role::Alert => AkRole::Alert,
        Role::Status => AkRole::Status,
        Role::Label => AkRole::Label,
    }
}

fn build_ak_node(node: &SemanticsNode, scale: f64) -> AkNode {
    let mut ak = AkNode::new(to_ak_role(node.role));

    if !node.label.is_empty() {
        ak.set_label(node.label.as_ref());
    }

    if node.bounds.width > 0.0 && node.bounds.height > 0.0 {
        ak.set_bounds(AkRect {
            x0: node.bounds.x * scale,
            y0: node.bounds.y * scale,
            x1: (node.bounds.x + node.bounds.width) * scale,
            y1: (node.bounds.y + node.bounds.height) * scale,
        });
    }

    if !node.children.is_empty() {
        ak.set_children(to_ak_ids(&node.children));
    }

    // === 1. Widget States & Properties ===
    if node.disabled {
        ak.set_disabled();
    }

    // AccessKit dùng chung `Toggled` cho cả `aria-checked` và `aria-pressed`.
    if let Some(toggled) = node.checked.or(node.pressed) {
        ak.set_toggled(to_ak_toggled(toggled));
    }

    if let Some(selected) = node.selected {
        ak.set_selected(selected);
    }

    if let Some(expanded) = node.expanded {
        ak.set_expanded(expanded);
    }

    if let Some(value) = node.value {
        ak.set_numeric_value(value);
    }

    // AccessKit dùng `set_value` cho cả `aria-valuetext` (range widgets) và chuỗi text control.
    if let Some(text) = node.value_text.as_ref().or(node.text_value.as_ref()) {
        ak.set_value(text.clone());
    }

    if let Some(range) = node.range {
        ak.set_min_numeric_value(range.min);
        ak.set_max_numeric_value(range.max);
        ak.set_numeric_value_step(range.step);
    }

    if node.modal {
        ak.set_modal();
    }

    if let Some(orientation) = node.orientation {
        ak.set_orientation(match orientation {
            Orientation::Horizontal => AkOrientation::Horizontal,
            Orientation::Vertical => AkOrientation::Vertical,
        });
    }

    if node.multiselectable {
        ak.set_multiselectable();
    }

    if let Some(invalid) = node.invalid {
        ak.set_invalid(match invalid {
            InvalidState::True => AkInvalid::True,
            InvalidState::Grammar => AkInvalid::Grammar,
            InvalidState::Spelling => AkInvalid::Spelling,
        });
    }

    if let Some(direction) = node.sort_direction {
        let (native, description) = match direction {
            ColumnSortDirection::Ascending => (AkSortDirection::Ascending, "Sorted ascending"),
            ColumnSortDirection::Descending => (AkSortDirection::Descending, "Sorted descending"),
        };
        ak.set_sort_direction(native);
        ak.set_description(description);
    }

    if node.required {
        ak.set_required();
    }

    if node.read_only {
        ak.set_read_only();
    }

    if let Some(placeholder) = &node.placeholder {
        ak.set_placeholder(placeholder.clone());
    }

    // Chú ý chuẩn Core-AAM / AccessKit: `aria-level` là 1-based, còn `AccessKit::set_level` là 0-based!
    if let Some(level) = node.level
        && level > 0
    {
        ak.set_level(level - 1);
    }

    // === 2. Live Region Attributes ===
    if node.live != LiveRegion::Off {
        ak.set_live(match node.live {
            LiveRegion::Off => AkLive::Off,
            LiveRegion::Polite => AkLive::Polite,
            LiveRegion::Assertive => AkLive::Assertive,
        });
    }
    if node.live_atomic {
        ak.set_live_atomic();
    }

    // === 3. Relationship Attributes ===
    if !node.labelled_by.is_empty() {
        ak.set_labelled_by(to_ak_ids(&node.labelled_by));
    }
    if !node.described_by.is_empty() {
        ak.set_described_by(to_ak_ids(&node.described_by));
    }
    if !node.controls.is_empty() {
        ak.set_controls(to_ak_ids(&node.controls));
    }
    if let Some(active) = node.active_descendant {
        ak.set_active_descendant(to_ak_id(active));
    }
    if let Some(err) = node.error_message {
        ak.set_error_message(to_ak_id(err));
    }
    // Chú ý: `aria-posinset` là 1-based, còn `AccessKit::set_position_in_set` là 0-based!
    if let Some(pos) = node.pos_in_set
        && pos > 0
    {
        ak.set_position_in_set(pos - 1);
    }
    if let Some(size) = node.set_size {
        ak.set_size_of_set(size);
    }

    // === 4. Actions OS có thể gọi ngược lại vào phần tử ===
    if !node.disabled {
        match node.role {
            Role::ColumnHeader | Role::RowHeader if !node.children.is_empty() => {}
            Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::Switch
            | Role::Radio
            | Role::Tab
            | Role::ListboxOption
            | Role::MenuItem
            | Role::TreeItem
            | Role::GridCell
            | Role::ColumnHeader
            | Role::RowHeader
            | Role::ComboBox => {
                ak.add_action(AkAction::Focus);
                ak.add_action(AkAction::Click);
            }
            Role::Slider | Role::SpinButton | Role::Splitter | Role::ScrollBar => {
                ak.add_action(AkAction::Focus);
                ak.add_action(AkAction::Increment);
                ak.add_action(AkAction::Decrement);
                ak.add_action(AkAction::SetValue);
            }
            Role::TextInput | Role::MultilineTextInput | Role::PasswordInput | Role::SearchBox => {
                ak.add_action(AkAction::Focus);
                if !node.read_only {
                    ak.add_action(AkAction::SetValue);
                }
            }
            _ => {}
        }
    }

    ak
}

/// Chuyển toàn bộ [`SemanticsTree`] (Logical pixels) sang [`accesskit::TreeUpdate`] (Physical pixels).
pub fn to_tree_update(tree: &SemanticsTree, scale: f64) -> TreeUpdate {
    let nodes = tree
        .nodes
        .iter()
        .map(|node| (to_ak_id(node.id), build_ak_node(node, scale)))
        .collect();

    let focus = tree
        .focused
        .filter(|id| tree.find(*id).is_some())
        .unwrap_or(tree.root);

    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(to_ak_id(tree.root))),
        tree_id: TreeId::ROOT,
        focus: to_ak_id(focus),
    }
}

/// Chuyển cây tối giản mặc định khi app chưa override [`crate::App::semantics`].
pub fn fallback_window_tree(title: &str) -> TreeUpdate {
    let root_id = AkNodeId(0);
    let mut root = AkNode::new(AkRole::Window);
    root.set_label(title.to_string());
    TreeUpdate {
        nodes: vec![(root_id, root)],
        tree: Some(TreeInfo::new(root_id)),
        tree_id: TreeId::ROOT,
        focus: root_id,
    }
}

/// Dịch lệnh từ Screen Reader / OS (`accesskit::ActionRequest`) thành `InputEvent::SemanticAction`.
pub fn from_action_request(req: ActionRequest) -> Option<InputEvent> {
    let target = NodeId(req.target_node.0);
    let action = match req.action {
        AkAction::Click => SemanticAction::Click,
        AkAction::Focus => SemanticAction::Focus,
        AkAction::Increment => SemanticAction::Increment,
        AkAction::Decrement => SemanticAction::Decrement,
        AkAction::SetValue => match req.data {
            Some(ActionData::NumericValue(v)) => SemanticAction::SetValue(v),
            Some(ActionData::Value(text)) => SemanticAction::SetText(text.into_string()),
            _ => return None,
        },
        _ => return None,
    };

    Some(InputEvent::SemanticAction { target, action })
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Rect;

    #[test]
    fn converts_semantics_tree_with_hidpi_scaling_and_focus_fallback() {
        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(999))); // node không tồn tại -> fallback về root
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Demo")
                .with_children([NodeId(1), NodeId(2)]),
        );
        tree.push(
            SemanticsNode::new(NodeId(1), Role::Slider, "Volume")
                .with_bounds(Rect {
                    x: 10.0,
                    y: 20.0,
                    width: 100.0,
                    height: 30.0,
                })
                .with_numeric(65.0, 0.0, 100.0, 5.0)
                .with_value_text("65%")
                .with_orientation(Orientation::Horizontal),
        );
        tree.push(
            SemanticsNode::new(NodeId(2), Role::Button, "Env")
                .with_expanded(true)
                .with_disabled(true),
        );

        let update = to_tree_update(&tree, 2.0);
        assert_eq!(update.focus, AkNodeId(0)); // fallback về root
        assert_eq!(update.nodes.len(), 3);

        let (_, slider_node) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == AkNodeId(1))
            .unwrap();
        assert_eq!(slider_node.role(), AkRole::Slider);
        assert_eq!(slider_node.label(), Some("Volume"));
        assert_eq!(slider_node.numeric_value(), Some(65.0));
        assert_eq!(slider_node.value(), Some("65%"));
        assert_eq!(slider_node.orientation(), Some(AkOrientation::Horizontal));
        assert_eq!(slider_node.min_numeric_value(), Some(0.0));
        assert_eq!(slider_node.max_numeric_value(), Some(100.0));
        assert_eq!(slider_node.numeric_value_step(), Some(5.0));
        assert_eq!(
            slider_node.bounds(),
            Some(AkRect {
                x0: 20.0,
                y0: 40.0,
                x1: 220.0,
                y1: 100.0,
            })
        );
        assert!(slider_node.supports_action(AkAction::Increment));
        assert!(slider_node.supports_action(AkAction::SetValue));

        let (_, btn_node) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == AkNodeId(2))
            .unwrap();
        assert_eq!(btn_node.is_expanded(), Some(true));
        assert!(btn_node.is_disabled());
        // Node disabled không được phép khai báo action Click.
        assert!(!btn_node.supports_action(AkAction::Click));
    }

    #[test]
    fn converts_action_requests_from_os() {
        let click = from_action_request(ActionRequest {
            action: AkAction::Click,
            target_tree: TreeId::ROOT,
            target_node: AkNodeId(5),
            data: None,
        });
        assert!(matches!(
            click,
            Some(InputEvent::SemanticAction {
                target: NodeId(5),
                action: SemanticAction::Click
            })
        ));

        let set_val = from_action_request(ActionRequest {
            action: AkAction::SetValue,
            target_tree: TreeId::ROOT,
            target_node: AkNodeId(7),
            data: Some(ActionData::NumericValue(42.0)),
        });
        assert!(matches!(
            set_val,
            Some(InputEvent::SemanticAction {
                target: NodeId(7),
                action: SemanticAction::SetValue(v)
            }) if (v - 42.0).abs() < f64::EPSILON
        ));

        // SetValue thiếu NumericValue -> trả None an toàn.
        let invalid = from_action_request(ActionRequest {
            action: AkAction::SetValue,
            target_tree: TreeId::ROOT,
            target_node: AkNodeId(7),
            data: None,
        });
        assert!(invalid.is_none());
    }
}
