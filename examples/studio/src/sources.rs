//! Source, usage, and theme views for the Studio code panel.

use crate::catalog::RegistryComponent;

const BUTTON_USAGE: &str = include_str!("usage/button.rs");
const TOGGLE_USAGE: &str = include_str!("usage/toggle.rs");
const TOGGLE_GROUP_USAGE: &str = include_str!("usage/toggle_group.rs");
const SLIDER_USAGE: &str = include_str!("usage/slider.rs");
const RANGE_SLIDER_USAGE: &str = include_str!("usage/range_slider.rs");
const CHECKBOX_USAGE: &str = include_str!("usage/checkbox.rs");
const RADIO_GROUP_USAGE: &str = include_str!("usage/radio_group.rs");
const BADGE_USAGE: &str = include_str!("usage/badge.rs");
const CARD_USAGE: &str = include_str!("usage/card.rs");
const DIALOG_USAGE: &str = include_str!("usage/dialog.rs");
const ALERT_DIALOG_USAGE: &str = include_str!("usage/alert_dialog.rs");
const ALERT_USAGE: &str = include_str!("usage/alert.rs");
const SHEET_USAGE: &str = include_str!("usage/sheet.rs");
const POPOVER_USAGE: &str = include_str!("usage/popover.rs");
const TOOLTIP_USAGE: &str = include_str!("usage/tooltip.rs");
const HOVER_CARD_USAGE: &str = include_str!("usage/hover_card.rs");
const TABS_USAGE: &str = include_str!("usage/tabs.rs");
const TEXTAREA_USAGE: &str = include_str!("usage/textarea.rs");
const PASSWORD_INPUT_USAGE: &str = include_str!("usage/password_input.rs");
const NUMBER_INPUT_USAGE: &str = include_str!("usage/number_input.rs");
const OTP_INPUT_USAGE: &str = include_str!("usage/otp_input.rs");
const TAGS_INPUT_USAGE: &str = include_str!("usage/tags_input.rs");
const FIELD_USAGE: &str = include_str!("usage/field.rs");
const EDITABLE_USAGE: &str = include_str!("usage/editable.rs");
const SEGMENTED_USAGE: &str = include_str!("usage/segmented_control.rs");
const RATING_USAGE: &str = include_str!("usage/rating.rs");
const TIME_FIELD_USAGE: &str = include_str!("usage/time_field.rs");
const SELECT_USAGE: &str = include_str!("usage/select.rs");
const DROPDOWN_USAGE: &str = include_str!("usage/dropdown.rs");
const CONTEXT_MENU_USAGE: &str = include_str!("usage/context_menu.rs");
const MENUBAR_USAGE: &str = include_str!("usage/menubar.rs");
const NAVIGATION_MENU_USAGE: &str = include_str!("usage/navigation_menu.rs");
const ACCORDION_USAGE: &str = include_str!("usage/accordion.rs");
const COLLAPSIBLE_USAGE: &str = include_str!("usage/collapsible.rs");
const TOOLBAR_USAGE: &str = include_str!("usage/toolbar.rs");
const BREADCRUMB_USAGE: &str = include_str!("usage/breadcrumb.rs");
const PAGINATION_USAGE: &str = include_str!("usage/pagination.rs");
const STEPPER_USAGE: &str = include_str!("usage/stepper.rs");
const CAROUSEL_USAGE: &str = include_str!("usage/carousel.rs");
const SORTABLE_LIST_USAGE: &str = include_str!("usage/sortable_list.rs");
const KANBAN_USAGE: &str = include_str!("usage/kanban.rs");
const FILE_DROP_ZONE_USAGE: &str = include_str!("usage/file_drop_zone.rs");
const PROGRESS_USAGE: &str = include_str!("usage/progress.rs");
const METER_USAGE: &str = include_str!("usage/meter.rs");
const AVATAR_USAGE: &str = include_str!("usage/avatar.rs");
const SEPARATOR_USAGE: &str = include_str!("usage/separator.rs");
const TIMELINE_USAGE: &str = include_str!("usage/timeline.rs");
const KBD_USAGE: &str = include_str!("usage/kbd.rs");
const TITLEBAR_USAGE: &str = include_str!("usage/titlebar.rs");
const SPINNER_USAGE: &str = include_str!("usage/spinner.rs");
const SKELETON_USAGE: &str = include_str!("usage/skeleton.rs");
const SIDEBAR_USAGE: &str = include_str!("usage/sidebar.rs");
const STATUS_BAR_USAGE: &str = include_str!("usage/status_bar.rs");
const EMPTY_STATE_USAGE: &str = include_str!("usage/empty_state.rs");
const BUTTON_GROUP_USAGE: &str = include_str!("usage/button_group.rs");
const INPUT_GROUP_USAGE: &str = include_str!("usage/input_group.rs");
const AVATAR_GROUP_USAGE: &str = include_str!("usage/avatar_group.rs");
const COPY_BUTTON_USAGE: &str = include_str!("usage/copy_button.rs");
const DESCRIPTION_LIST_USAGE: &str = include_str!("usage/description_list.rs");
const TOAST_USAGE: &str = include_str!("usage/toast.rs");
const LISTBOX_USAGE: &str = include_str!("usage/listbox.rs");
const COMBOBOX_USAGE: &str = include_str!("usage/combobox.rs");
const CALENDAR_USAGE: &str = include_str!("usage/calendar.rs");
const DATE_PICKER_USAGE: &str = include_str!("usage/date_picker.rs");
const DATE_RANGE_PICKER_USAGE: &str = include_str!("usage/date_range_picker.rs");
const COLOR_PICKER_USAGE: &str = include_str!("usage/color_picker.rs");
const DATA_GRID_USAGE: &str = include_str!("usage/data_grid.rs");
const VIRTUAL_LIST_USAGE: &str = include_str!("usage/virtual_list.rs");
const TREE_USAGE: &str = include_str!("usage/tree.rs");
const SCROLL_AREA_USAGE: &str = include_str!("usage/scroll_area.rs");
const RESIZABLE_USAGE: &str = include_str!("usage/resizable.rs");
const COMMAND_USAGE: &str = include_str!("usage/command.rs");
const CODE_EDITOR_USAGE: &str = include_str!("usage/code_editor.rs");

/// Show the recipe for the part mounted in the preview.
pub fn recipe(component: RegistryComponent) -> &'static str {
    let source = uicraft_components::source(component.module()).unwrap_or("// missing source");
    if component != RegistryComponent::Button {
        return source;
    }

    let body = if source.starts_with("//!") {
        let header_len = source
            .split_inclusive('\n')
            .take_while(|line| line.starts_with("//!"))
            .map(str::len)
            .sum();
        source[header_len..].trim_start_matches(['\r', '\n'])
    } else {
        source
    };
    let regular = body
        .split_once("\npub fn icon_button_part(")
        .map_or(body, |(regular, _)| regular);
    // Stop after button_part, before the doc comment for the icon helper.
    regular
        .rfind("\n}")
        .map_or(regular, |end| &regular[..end + 2])
}

/// Show a usage example when available, otherwise show the recipe's public API.
pub fn usage(component: RegistryComponent) -> String {
    match component {
        RegistryComponent::Button => return BUTTON_USAGE.to_owned(),
        RegistryComponent::Toggle => return TOGGLE_USAGE.to_owned(),
        RegistryComponent::ToggleGroup => return TOGGLE_GROUP_USAGE.to_owned(),
        RegistryComponent::Slider => return SLIDER_USAGE.to_owned(),
        RegistryComponent::RangeSlider => return RANGE_SLIDER_USAGE.to_owned(),
        RegistryComponent::Checkbox => return CHECKBOX_USAGE.to_owned(),
        RegistryComponent::RadioGroup => return RADIO_GROUP_USAGE.to_owned(),
        RegistryComponent::Badge => return BADGE_USAGE.to_owned(),
        RegistryComponent::Card => return CARD_USAGE.to_owned(),
        RegistryComponent::Dialog => return DIALOG_USAGE.to_owned(),
        RegistryComponent::AlertDialog => return ALERT_DIALOG_USAGE.to_owned(),
        RegistryComponent::Alert => return ALERT_USAGE.to_owned(),
        RegistryComponent::Sheet => return SHEET_USAGE.to_owned(),
        RegistryComponent::Popover => return POPOVER_USAGE.to_owned(),
        RegistryComponent::Tooltip => return TOOLTIP_USAGE.to_owned(),
        RegistryComponent::HoverCard => return HOVER_CARD_USAGE.to_owned(),
        RegistryComponent::Tabs => return TABS_USAGE.to_owned(),
        RegistryComponent::Textarea => return TEXTAREA_USAGE.to_owned(),
        RegistryComponent::PasswordInput => return PASSWORD_INPUT_USAGE.to_owned(),
        RegistryComponent::NumberInput => return NUMBER_INPUT_USAGE.to_owned(),
        RegistryComponent::OtpInput => return OTP_INPUT_USAGE.to_owned(),
        RegistryComponent::TagsInput => return TAGS_INPUT_USAGE.to_owned(),
        RegistryComponent::Field => return FIELD_USAGE.to_owned(),
        RegistryComponent::Editable => return EDITABLE_USAGE.to_owned(),
        RegistryComponent::SegmentedControl => return SEGMENTED_USAGE.to_owned(),
        RegistryComponent::Rating => return RATING_USAGE.to_owned(),
        RegistryComponent::TimeField => return TIME_FIELD_USAGE.to_owned(),
        RegistryComponent::Select => return SELECT_USAGE.to_owned(),
        RegistryComponent::Dropdown => return DROPDOWN_USAGE.to_owned(),
        RegistryComponent::ContextMenu => return CONTEXT_MENU_USAGE.to_owned(),
        RegistryComponent::Menubar => return MENUBAR_USAGE.to_owned(),
        RegistryComponent::NavigationMenu => return NAVIGATION_MENU_USAGE.to_owned(),
        RegistryComponent::Accordion => return ACCORDION_USAGE.to_owned(),
        RegistryComponent::Collapsible => return COLLAPSIBLE_USAGE.to_owned(),
        RegistryComponent::Toolbar => return TOOLBAR_USAGE.to_owned(),
        RegistryComponent::Breadcrumb => return BREADCRUMB_USAGE.to_owned(),
        RegistryComponent::Pagination => return PAGINATION_USAGE.to_owned(),
        RegistryComponent::Stepper => return STEPPER_USAGE.to_owned(),
        RegistryComponent::Carousel => return CAROUSEL_USAGE.to_owned(),
        RegistryComponent::SortableList => return SORTABLE_LIST_USAGE.to_owned(),
        RegistryComponent::Kanban => return KANBAN_USAGE.to_owned(),
        RegistryComponent::FileDropZone => return FILE_DROP_ZONE_USAGE.to_owned(),
        RegistryComponent::Progress => return PROGRESS_USAGE.to_owned(),
        RegistryComponent::Meter => return METER_USAGE.to_owned(),
        RegistryComponent::Avatar => return AVATAR_USAGE.to_owned(),
        RegistryComponent::Separator => return SEPARATOR_USAGE.to_owned(),
        RegistryComponent::Timeline => return TIMELINE_USAGE.to_owned(),
        RegistryComponent::Kbd => return KBD_USAGE.to_owned(),
        RegistryComponent::Titlebar => return TITLEBAR_USAGE.to_owned(),
        RegistryComponent::Spinner => return SPINNER_USAGE.to_owned(),
        RegistryComponent::Skeleton => return SKELETON_USAGE.to_owned(),
        RegistryComponent::Sidebar => return SIDEBAR_USAGE.to_owned(),
        RegistryComponent::StatusBar => return STATUS_BAR_USAGE.to_owned(),
        RegistryComponent::EmptyState => return EMPTY_STATE_USAGE.to_owned(),
        RegistryComponent::ButtonGroup => return BUTTON_GROUP_USAGE.to_owned(),
        RegistryComponent::InputGroup => return INPUT_GROUP_USAGE.to_owned(),
        RegistryComponent::AvatarGroup => return AVATAR_GROUP_USAGE.to_owned(),
        RegistryComponent::CopyButton => return COPY_BUTTON_USAGE.to_owned(),
        RegistryComponent::DescriptionList => return DESCRIPTION_LIST_USAGE.to_owned(),
        RegistryComponent::Toast => return TOAST_USAGE.to_owned(),
        RegistryComponent::Listbox => return LISTBOX_USAGE.to_owned(),
        RegistryComponent::Combobox => return COMBOBOX_USAGE.to_owned(),
        RegistryComponent::Calendar => return CALENDAR_USAGE.to_owned(),
        RegistryComponent::DatePicker => return DATE_PICKER_USAGE.to_owned(),
        RegistryComponent::DateRangePicker => return DATE_RANGE_PICKER_USAGE.to_owned(),
        RegistryComponent::ColorPicker => return COLOR_PICKER_USAGE.to_owned(),
        RegistryComponent::DataGrid => return DATA_GRID_USAGE.to_owned(),
        RegistryComponent::VirtualList => return VIRTUAL_LIST_USAGE.to_owned(),
        RegistryComponent::Tree => return TREE_USAGE.to_owned(),
        RegistryComponent::ScrollArea => return SCROLL_AREA_USAGE.to_owned(),
        RegistryComponent::Resizable => return RESIZABLE_USAGE.to_owned(),
        RegistryComponent::Command => return COMMAND_USAGE.to_owned(),
        RegistryComponent::CodeEditor => return CODE_EDITOR_USAGE.to_owned(),
        _ => {}
    }
    let mut out = format!(
        "// Install: uicraft add {}\n// Public API in src/ui/{}.rs\n\n",
        component.name(),
        component.module(),
    );
    let mut in_signature = false;
    for line in recipe(component).lines() {
        if line.starts_with("pub fn ") {
            in_signature = true;
        }
        if in_signature {
            let (signature, begins_body) = match line.split_once(" {") {
                Some((signature, _)) => (signature, true),
                None => (line, line.trim() == "{"),
            };
            if signature.trim() != "{" {
                out.push_str("// ");
                out.push_str(signature);
                out.push('\n');
            }
            if begins_body {
                out.push('\n');
                in_signature = false;
            }
        }
    }
    let ctx = component.context_roles();
    if !ctx.is_empty() {
        out.push_str("// Required accessibility context:\n");
        let chain: Vec<String> = ctx.iter().map(|role| format!("{role:?}")).collect();
        out.push_str(&format!("//   {}\n", chain.join(" -> ")));
    }
    out
}

/// Keep the loaded TOML's component and role tables, followed by their shared tokens.
pub fn theme(component: RegistryComponent, source: Option<&str>) -> String {
    let Some(sheet) = source else {
        return "# Theme source is unavailable.\n".to_owned();
    };
    let component_table = format!("parts.{}", component.module());
    let role_table = format!("parts.{}", component.role());
    let mut parts = String::new();
    let mut tokens = String::new();
    let mut destination: Option<&mut String> = None;
    let mut name = None;
    let mut seen_table = false;
    for line in sheet.lines() {
        if let Some((header, _)) = line
            .trim()
            .strip_prefix('[')
            .and_then(|s| s.split_once(']'))
        {
            seen_table = true;
            let header = header.trim();
            destination = if header == "tokens" {
                Some(&mut tokens)
            } else if matches_table(header, &component_table)
                || matches_table(header, &role_table)
                || (matches!(
                    component,
                    RegistryComponent::TagsInput
                        | RegistryComponent::Editable
                        | RegistryComponent::Combobox
                        | RegistryComponent::DatePicker
                        | RegistryComponent::DateRangePicker
                        | RegistryComponent::Progress
                        | RegistryComponent::Alert
                        | RegistryComponent::Spinner
                        | RegistryComponent::Skeleton
                        | RegistryComponent::StatusBar
                        | RegistryComponent::EmptyState
                ) && matches_table(header, "parts.button"))
                || (matches!(
                    component,
                    RegistryComponent::NavigationMenu
                        | RegistryComponent::Combobox
                        | RegistryComponent::DatePicker
                        | RegistryComponent::DateRangePicker
                ) && matches_table(header, "parts.dialog"))
                || (matches!(
                    component,
                    RegistryComponent::Listbox
                        | RegistryComponent::Calendar
                        | RegistryComponent::DatePicker
                        | RegistryComponent::DateRangePicker
                        | RegistryComponent::ColorPicker
                        | RegistryComponent::DataGrid
                        | RegistryComponent::VirtualList
                        | RegistryComponent::Tree
                        | RegistryComponent::ScrollArea
                        | RegistryComponent::Resizable
                        | RegistryComponent::SortableList
                ) && matches_table(header, "parts.card"))
                || (matches!(
                    component,
                    RegistryComponent::Accordion | RegistryComponent::Collapsible
                ) && ["parts.card", "parts.checkbox", "parts.switch"]
                    .iter()
                    .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::Carousel
                    && [
                        "parts.card",
                        "parts.carousel_stage",
                        "parts.carousel_nav",
                        "parts.carousel_dot",
                    ]
                    .iter()
                    .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::SortableList
                    && ["parts.sortable_list_container", "parts.sortable_list_move"]
                        .iter()
                        .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::Kanban
                    && ["parts.kanban_card", "parts.kanban_move", "parts.button"]
                        .iter()
                        .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::FileDropZone
                    && ["parts.file_drop_zone_button", "parts.button"]
                        .iter()
                        .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::Titlebar
                    && ["parts.button", "parts.titlebar_drag"]
                        .iter()
                        .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::Skeleton
                    && ["parts.card", "parts.avatar"]
                        .iter()
                        .any(|part| matches_table(header, part)))
                || (component == RegistryComponent::Sidebar
                    && ["parts.button", "parts.card"]
                        .iter()
                        .any(|part| matches_table(header, part)))
            {
                Some(&mut parts)
            } else {
                None
            };
        } else if !seen_table
            && line
                .split_once('=')
                .is_some_and(|(key, _)| key.trim() == "name")
        {
            name = Some(line);
        }
        if let Some(output) = &mut destination {
            output.push_str(line);
            output.push('\n');
        }
    }

    let mut out = String::new();
    if let Some(name) = name {
        out.push_str(name);
        out.push_str("\n\n");
    }
    if !parts.is_empty() {
        out.push_str(parts.trim_end());
        out.push_str("\n\n");
    }
    out.push_str(tokens.trim_end());
    out.push('\n');
    out
}

fn matches_table(header: &str, table: &str) -> bool {
    header
        .strip_prefix(table)
        .is_some_and(|child| child.is_empty() || child.starts_with('.'))
}

#[cfg(test)]
mod tests {
    use crate::{button_usage, toggle_usage};
    use uicraft::prelude::*;
    use uicraft_components::tokens::GeistTokens;

    #[test]
    fn toggle_usage_mounts_and_toggles_on_space_release_and_enter() {
        let mut tree = UnstyledTree::default();
        let tokens = GeistTokens::default();
        let [mut toggle, mut disabled] = toggle_usage::create_toggles(NodeId(1), NodeId(2));
        let widths = toggle_usage::measure_toggle_widths(&tokens, &mut TextEngine::new(), 1.0);
        let area = Rect {
            width: 320.0,
            height: 80.0,
            ..Rect::default()
        };
        tree.begin_frame(Default::default(), None);
        toggle_usage::mount_toggles(&mut tree, &toggle, &disabled, area, widths, &tokens);
        tree.compute_layout(Size {
            width: 320.0,
            height: 80.0,
        });
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        assert_eq!(
            semantics.find(NodeId(1)).unwrap().label.as_ref(),
            toggle_usage::TOGGLE_LABEL
        );
        assert_eq!(
            semantics.find(NodeId(1)).unwrap().pressed,
            Some(CheckedState::Unchecked)
        );
        assert!(semantics.find(NodeId(2)).unwrap().disabled);

        toggle_usage::handle_event(
            &mut toggle,
            &mut disabled,
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Focus,
            },
        );
        toggle_usage::handle_event(
            &mut toggle,
            &mut disabled,
            &InputEvent::KeyDown {
                key: Key::Space,
                repeat: false,
                modifiers: Modifiers::default(),
            },
        );
        assert!(toggle.is_pressed());
        assert!(!toggle.is_toggled());
        let effects = toggle_usage::handle_event(
            &mut toggle,
            &mut disabled,
            &InputEvent::KeyUp { key: Key::Space },
        );
        assert!(effects.contains(&Effect::CheckedChanged {
            target: NodeId(1),
            state: CheckedState::Checked,
        }));
        assert!(toggle.is_toggled());
    }

    #[test]
    fn button_usage_mounts_the_preview_buttons() {
        let mut tree = UnstyledTree::default();
        let [mut button, mut disabled] = button_usage::create_buttons(NodeId(1), NodeId(2));
        let id = button.id();
        tree.begin_frame(Default::default(), None);
        let bounds = Rect {
            width: 88.0,
            height: 32.0,
            ..Rect::default()
        };
        button_usage::mount_buttons(
            &mut tree,
            &button,
            &disabled,
            bounds,
            Rect { x: 96.0, ..bounds },
            &GeistTokens::default(),
        );
        tree.compute_layout(Size {
            width: 240.0,
            height: 100.0,
        });
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        assert_eq!(semantics.find(id).unwrap().label.as_ref(), "Default");
        let disabled_node = semantics.find(disabled.id()).unwrap();
        assert_eq!(disabled_node.label.as_ref(), "Disabled");
        assert!(disabled_node.disabled);
        button.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(id),
        });
        let effects = button.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(id),
        });
        assert!(effects.contains(&Effect::Activated(id)));
        assert!(
            disabled
                .handle_event(&InputEvent::SemanticAction {
                    target: disabled.id(),
                    action: SemanticAction::Click,
                })
                .is_empty()
        );
    }

    #[test]
    fn button_recipe_shows_the_regular_builder_without_the_module_header() {
        let recipe = super::recipe(crate::catalog::RegistryComponent::Button);
        assert!(recipe.starts_with("use uicraft::prelude::*;"));
        assert!(recipe.contains("pub fn button_style("));
        assert!(recipe.contains("pub fn button_part("));
        assert!(!recipe.contains("pub fn icon_button_part("));
    }
}
