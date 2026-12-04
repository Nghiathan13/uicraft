//! Cầu nối Accessibility (`uicraft-behaviors::SemanticsTree` <-> `AccessKit`) chuẩn **WAI-ARIA 1.2**.
//! Dịch hai chiều không mất mát thông tin:
//! - Chiều đi: `SemanticsTree` -> `accesskit::TreeUpdate` đẩy lên OS (Orca / VoiceOver / Narrator).
//! - Chiều về: `accesskit::ActionRequest` -> `InputEvent::SemanticAction` gửi vào `App`.

use accesskit::{
    Action as AkAction, ActionData, ActionRequest, AriaCurrent, HasPopup, Invalid as AkInvalid,
    Live as AkLive, Node as AkNode, NodeId as AkNodeId, Orientation as AkOrientation,
    Rect as AkRect, Role as AkRole, SortDirection as AkSortDirection, Toggled, TreeId, TreeInfo,
    TreeUpdate,
};
use uicraft_behaviors::{
    CheckedState, ColumnSortDirection, InputEvent, InvalidState, LiveRegion, NodeId, Orientation,
    PopupKind, Role, SemanticAction, SemanticsNode, SemanticsTree,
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
        Role::MenuItemCheckBox => AkRole::MenuItemCheckBox,
        Role::MenuItemRadio => AkRole::MenuItemRadio,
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
        Role::Splitter | Role::Separator => AkRole::Splitter,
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
        Role::Image => AkRole::Image,
        Role::List => AkRole::List,
        Role::ListItem => AkRole::ListItem,
        Role::DescriptionList => AkRole::DescriptionList,
        Role::Term => AkRole::Term,
        Role::Definition => AkRole::Definition,
    }
}

fn build_ak_node(node: &SemanticsNode, scale: f64) -> AkNode {
    let editable_combobox = node.role == Role::ComboBox && node.text_value.is_some();
    let role = if editable_combobox {
        AkRole::EditableComboBox
    } else {
        to_ak_role(node.role)
    };
    let mut ak = AkNode::new(role);

    if !node.label.is_empty() {
        if node.role == Role::Label {
            // AccessKit exposes static label text through its value property.
            ak.set_value(node.label.as_ref());
        } else {
            ak.set_label(node.label.as_ref());
        }
    }

    if let Some(description) = &node.role_description {
        ak.set_role_description(description.as_ref());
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

    if node.current_page {
        ak.set_aria_current(AriaCurrent::Page);
        // VoiceOver and AT-SPI adapters do not expose aria_current.
        #[cfg(not(target_os = "windows"))]
        ak.set_description("Current page");
    } else if node.current_step {
        ak.set_aria_current(AriaCurrent::Step);
        // VoiceOver and AT-SPI adapters do not expose aria_current.
        #[cfg(not(target_os = "windows"))]
        ak.set_description("Current step");
    } else if node.current_date {
        ak.set_aria_current(AriaCurrent::Date);
        #[cfg(not(target_os = "windows"))]
        ak.set_description("Today");
    }
    if let Some(description) = &node.description {
        ak.set_description(description.as_ref());
    }

    if let Some(expanded) = node.expanded {
        ak.set_expanded(expanded);
    }
    if let Some(kind) = node.has_popup {
        ak.set_has_popup(match kind {
            PopupKind::Menu => HasPopup::Menu,
            PopupKind::Listbox => HasPopup::Listbox,
            PopupKind::Tree => HasPopup::Tree,
            PopupKind::Grid => HasPopup::Grid,
            PopupKind::Dialog => HasPopup::Dialog,
        });
    }

    if let Some(value) = node.value {
        ak.set_numeric_value(value);
    }

    // AccessKit dùng `set_value` cho cả `aria-valuetext` (range widgets) và chuỗi text control.
    if let Some(text) = node.value_text.as_ref().or(node.text_value.as_ref()) {
        if node.role == Role::PasswordInput {
            // AccessKit assumes repeated characters are already masked.
            ak.set_value("•".repeat(text.chars().count()));
        } else {
            ak.set_value(text.clone());
        }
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
    if node.busy {
        ak.set_busy();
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
    if let Some(index) = node.column_index.and_then(|index| index.checked_sub(1)) {
        ak.set_column_index(index);
    }

    // === 4. Actions OS có thể gọi ngược lại vào phần tử ===
    if (node.disabled && node.focusable_when_disabled) || (!node.disabled && node.focusable) {
        ak.add_action(AkAction::Focus);
    }
    if !node.disabled {
        match node.role {
            Role::ComboBox if editable_combobox => {
                ak.add_action(AkAction::Focus);
                if !node.read_only {
                    ak.add_action(AkAction::SetValue);
                }
            }
            Role::ColumnHeader | Role::RowHeader => {
                if node.focusable && node.children.is_empty() {
                    ak.add_action(AkAction::Click);
                }
            }
            Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::Switch
            | Role::Radio
            | Role::Tab
            | Role::ListboxOption
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::TreeItem
            | Role::GridCell
            | Role::ComboBox => {
                ak.add_action(AkAction::Focus);
                ak.add_action(AkAction::Click);
            }
            Role::Slider | Role::SpinButton | Role::Splitter | Role::ScrollBar => {
                ak.add_action(AkAction::Focus);
                if !node.read_only {
                    ak.add_action(AkAction::Increment);
                    ak.add_action(AkAction::Decrement);
                    ak.add_action(AkAction::SetValue);
                }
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
    use uicraft_behaviors::{Rect, audit_semantics_tree};

    #[test]
    fn busy_region_maps_to_native_accessibility() {
        let region = SemanticsNode::new(NodeId(1), Role::Region, "Model details");
        assert!(!build_ak_node(&region, 1.0).is_busy());
        let region = region.with_busy(true);
        assert!(build_ak_node(&region, 1.0).is_busy());
        assert!(!build_ak_node(&region.with_busy(false), 1.0).is_busy());
    }

    #[test]
    fn static_separator_has_orientation_and_no_actions() {
        let node = SemanticsNode::new(NodeId(1), Role::Separator, "")
            .with_orientation(Orientation::Vertical);
        let native = build_ak_node(&node, 1.0);
        assert_eq!(native.role(), AkRole::Splitter);
        assert_eq!(native.orientation(), Some(AkOrientation::Vertical));
        assert!(native.numeric_value().is_none());
        assert!(!native.supports_action(AkAction::Focus));
        assert!(!native.supports_action(AkAction::SetValue));
    }

    #[test]
    fn read_only_spinbutton_exposes_focus_and_value_without_edit_actions() {
        let spin = SemanticsNode::new(NodeId(1), Role::SpinButton, "Hour")
            .with_numeric(9.0, 0.0, 23.0, 1.0);
        let editable = build_ak_node(&spin, 1.0);
        let read_only = build_ak_node(&spin.with_read_only(true), 1.0);
        assert_eq!(read_only.numeric_value(), Some(9.0));
        assert!(read_only.supports_action(AkAction::Focus));
        for action in [AkAction::Increment, AkAction::Decrement, AkAction::SetValue] {
            assert!(editable.supports_action(action));
            assert!(!read_only.supports_action(action));
        }
    }

    #[test]
    fn editable_combobox_exposes_text_editing_to_accesskit() {
        let trigger = SemanticsNode::new(NodeId(1), Role::ComboBox, "Choose a date")
            .with_value_text("2026-12-04");
        let native_trigger = build_ak_node(&trigger, 1.0);
        assert_eq!(native_trigger.role(), AkRole::ComboBox);
        assert!(native_trigger.supports_action(AkAction::Click));
        assert!(!native_trigger.supports_action(AkAction::SetValue));

        let input = SemanticsNode::new(NodeId(2), Role::ComboBox, "Search commands")
            .with_text_value("open");
        let native_input = build_ak_node(&input, 1.0);
        assert_eq!(native_input.role(), AkRole::EditableComboBox);
        assert_eq!(native_input.value(), Some("open"));
        assert!(native_input.supports_action(AkAction::Focus));
        assert!(native_input.supports_action(AkAction::SetValue));
        assert!(
            !build_ak_node(&input.with_read_only(true), 1.0).supports_action(AkAction::SetValue)
        );
    }

    #[test]
    fn role_description_maps_to_accesskit_independently_of_the_label() {
        let region = SemanticsNode::new(NodeId(1), Role::Region, "Release highlights");
        let native = build_ak_node(&region.clone().with_role_description("carousel"), 1.0);
        assert_eq!(native.role(), AkRole::Region);
        assert_eq!(native.label(), Some("Release highlights"));
        assert_eq!(native.role_description(), Some("carousel"));
        assert_eq!(
            build_ak_node(&region.with_role_description(" "), 1.0).role_description(),
            None
        );
    }

    #[test]
    fn explicitly_focusable_tab_panel_exposes_focus_without_click() {
        let panel = SemanticsNode::new(NodeId(1), Role::TabPanel, "Rendering");
        assert!(!build_ak_node(&panel, 1.0).supports_action(AkAction::Focus));
        let native = build_ak_node(&panel.with_focusable(true), 1.0);
        assert!(native.supports_action(AkAction::Focus));
        assert!(!native.supports_action(AkAction::Click));
    }

    #[test]
    fn current_page_maps_to_accesskit_without_toggle_or_selection_state() {
        let node = SemanticsNode::new(NodeId(1), Role::Button, "Page 3").with_current_page(true);
        let native = build_ak_node(&node, 1.0);
        assert_eq!(native.label(), Some("Page 3"));
        assert_eq!(native.aria_current(), Some(AriaCurrent::Page));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(native.description(), Some("Current page"));
        assert!(native.is_selected().is_none());
        assert!(native.toggled().is_none());
        assert!(native.supports_action(AkAction::Focus));
        assert!(native.supports_action(AkAction::Click));
        assert!(
            build_ak_node(&node.with_current_page(false), 1.0)
                .aria_current()
                .is_none()
        );
    }

    #[test]
    fn current_step_maps_to_accesskit_without_toggle_or_selection_state() {
        let node = SemanticsNode::new(NodeId(1), Role::Button, "Workspace").with_current_step(true);
        let native = build_ak_node(&node, 1.0);
        assert_eq!(native.label(), Some("Workspace"));
        assert_eq!(native.aria_current(), Some(AriaCurrent::Step));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(native.description(), Some("Current step"));
        assert!(native.is_selected().is_none());
        assert!(native.toggled().is_none());
        assert!(native.supports_action(AkAction::Focus));
        assert!(native.supports_action(AkAction::Click));
        assert!(
            build_ak_node(&node.with_current_step(false), 1.0)
                .aria_current()
                .is_none()
        );
    }

    #[test]
    fn static_grid_headers_expose_no_actions_but_sortable_headers_do() {
        let header = SemanticsNode::new(NodeId(1), Role::ColumnHeader, "Monday");
        let native = build_ak_node(&header, 1.0);
        assert!(!native.supports_action(AkAction::Focus));
        assert!(!native.supports_action(AkAction::Click));

        let sortable = build_ak_node(&header.with_focusable(true), 1.0);
        assert!(sortable.supports_action(AkAction::Focus));
        assert!(sortable.supports_action(AkAction::Click));
    }

    #[test]
    fn calendar_date_exposes_today_and_its_column_independently_of_selection() {
        let day = SemanticsNode::new(NodeId(1), Role::GridCell, "Wednesday, November 25, 2026")
            .with_current_date(true)
            .with_column_index(4)
            .with_selected(false);
        let native = build_ak_node(&day, 1.0);
        assert_eq!(native.aria_current(), Some(AriaCurrent::Date));
        assert_eq!(native.column_index(), Some(3));
        assert_eq!(native.is_selected(), Some(false));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(native.description(), Some("Today"));
    }

    #[test]
    fn menu_button_exposes_popup_type_when_collapsed() {
        let trigger = SemanticsNode::new(NodeId(1), Role::Button, "Actions")
            .with_has_popup(PopupKind::Menu)
            .with_expanded(false);
        let native = build_ak_node(&trigger, 1.0);
        assert_eq!(native.has_popup(), Some(HasPopup::Menu));
        assert_eq!(native.is_expanded(), Some(false));
    }

    #[test]
    fn focusable_disabled_button_exposes_focus_without_click() {
        let [root, locked, disabled] = [NodeId(0), NodeId(1), NodeId(2)];
        let mut tree = SemanticsTree::new(root).with_focus(Some(locked));
        tree.push(
            SemanticsNode::new(root, Role::Window, "Accordion").with_children([locked, disabled]),
        );
        tree.push(
            SemanticsNode::new(locked, Role::Button, "Expanded section")
                .with_disabled(true)
                .with_focusable_when_disabled(true)
                .with_expanded(true),
        );
        tree.push(SemanticsNode::new(disabled, Role::Button, "Unavailable").with_disabled(true));
        assert!(audit_semantics_tree(&tree).is_empty());
        let update = to_tree_update(&tree, 1.0);
        assert_eq!(update.focus, AkNodeId(locked.0));
        for (id, node) in update
            .nodes
            .iter()
            .filter(|(id, _)| *id != AkNodeId(root.0))
        {
            assert!(node.is_disabled());
            assert_eq!(
                node.supports_action(AkAction::Focus),
                *id == AkNodeId(locked.0)
            );
            assert!(!node.supports_action(AkAction::Click));
        }
    }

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
