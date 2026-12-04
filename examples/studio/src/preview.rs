//! **Registry Gallery — 1 màn hình / 1 recipe (75 màn hình).**
//!
//! Mỗi component có màn hình riêng để dev test độc lập: render đúng *Locked Control Spec*
//! (`h=32 · font=12 · lh=16 · pad=8x8 · r=8 · icon=16 · gap=8` — mọi kích thước lấy từ
//! `[tokens]` của theme), dùng đúng recipe `uicraft-components`, và mỗi màn vẫn phải
//! `audit_semantics_tree()` sạch.

use std::rc::Rc;

use uicraft_behaviors::{NodeId, Point, Rect, Size};
use uicraft_components::{calendar::CalendarIds, tokens::GeistTokens};
use uicraft_runtime::{
    PartState, PartStateFlags, TextAlign, TextEngine, TextStyle, UnstyledTree, taffy,
};

use crate::accordion_usage;
use crate::alert_dialog_usage;
use crate::alert_usage;
use crate::avatar_group_usage;
use crate::avatar_usage;
use crate::badge_usage;
use crate::breadcrumb_usage;
use crate::button_group_usage;
use crate::button_usage::{
    self, BUTTON_DEFAULT, BUTTON_DISABLED, BUTTON_FOCUS, BUTTON_HOVER, BUTTON_PRESSED,
};
use crate::calendar_usage;
use crate::card_usage;
use crate::carousel_usage;
use crate::catalog::RegistryComponent;
use crate::checkbox_usage;
use crate::code_editor_usage;
use crate::collapsible_usage;
use crate::color_picker_usage;
use crate::combobox_usage;
use crate::command_usage;
use crate::context_menu_usage;
use crate::copy_button_usage;
use crate::data_grid_usage;
use crate::date_picker_usage;
use crate::date_range_picker_usage;
use crate::description_list_usage;
use crate::dialog_usage;
use crate::dropdown_usage;
use crate::editable_usage;
use crate::empty_state_usage;
use crate::field_usage;
use crate::file_drop_zone_usage;
use crate::hover_card_usage;
use crate::input_group_usage;
use crate::kanban_usage;
use crate::kbd_usage;
use crate::listbox_usage;
use crate::menubar_usage;
use crate::meter_usage;
use crate::navigation_menu_usage;
use crate::number_input_usage;
use crate::otp_input_usage;
use crate::pagination_usage;
use crate::password_input_usage;
use crate::popover_usage;
use crate::preview_state::{
    ACCORDION_HEADINGS, CALENDAR_WEEKDAY_IDS, COMBO_TAG_IDS, CTX_ROOT_ITEM_IDS,
    CTX_SUBMENU_ITEM_IDS, ID_ACCORDION, ID_ADLG_STATUS, ID_CALENDAR, ID_CALENDAR_HEADING,
    ID_CALENDAR_NEXT, ID_CALENDAR_PANEL, ID_CALENDAR_PREV, ID_CALENDAR_STATUS, ID_COLOR_GRP,
    ID_COLOR_LABEL, ID_COLOR_STATUS, ID_COLOR_SWATCH, ID_COMBO_LABEL, ID_COMBO_STATUS, ID_CTX_AREA,
    ID_CTX_STATUS, ID_DP_LABEL, ID_DP_STATUS, ID_DROPDOWN_STATUS, ID_DRP_LABEL, ID_DRP_STATUS,
    ID_EDITABLE_INSTRUCTIONS, ID_EDITABLE_LABEL, ID_GRID_H_SCROLL, ID_GRID_LABEL, ID_GRID_SCROLL,
    ID_GRID_STATUS, ID_HC_STATUS, ID_LISTBOX, ID_LISTBOX_LABEL, ID_LISTBOX_STATUS,
    ID_MENUBAR_STATUS, ID_NAVMENU_BODY, ID_NAVMENU_HEADING, ID_NUM_LABEL, ID_NUM_RANGE,
    ID_OTP_INSTRUCTIONS, ID_OTP_LABEL, ID_PASS_DISABLED_LABEL, ID_PASS_LABEL, ID_POP_STATUS,
    ID_RATING_LABEL, ID_RATING_READOUT, ID_RESIZABLE_GROUP, ID_RESIZABLE_LABEL,
    ID_RESIZABLE_PRIMARY, ID_RESIZABLE_SECONDARY, ID_RESIZABLE_STATUS, ID_RG, ID_RG_LABEL,
    ID_RSLIDER_DISABLED_LABEL, ID_RSLIDER_DISABLED_TRACK, ID_RSLIDER_DISABLED_VALUE,
    ID_RSLIDER_LABEL, ID_RSLIDER_TRACK, ID_RSLIDER_VALUE, ID_SCROLL_LABEL, ID_SCROLL_STATUS,
    ID_SEGMENTED_LABEL, ID_SELECT_LABEL, ID_SHEET_STATUS, ID_SLIDER_DISABLED_LABEL,
    ID_SLIDER_DISABLED_VALUE, ID_SLIDER_LABEL, ID_SLIDER_VALUE, ID_TABS, ID_TABS_CONTENT,
    ID_TABS_PANEL, ID_TEXT_AREA_DISABLED_LABEL, ID_TEXT_AREA_LABEL, ID_TIME_FIELD_LABEL,
    ID_TIME_FIELD_READOUT, ID_TOAST_STATUS, ID_TREE, ID_TREE_LABEL, ID_TREE_STATUS, ID_VLIST_LABEL,
    ID_VLIST_SCROLL, ID_VLIST_STATUS, MENUBAR_EDIT_ITEM_IDS, MENUBAR_ZOOM_ITEM_IDS, PreviewState,
    TIME_FIELD_SEGMENT_IDS,
};
use crate::progress_usage;
use crate::radio_group_usage;
use crate::range_slider_usage;
use crate::rating_usage;
use crate::resizable_usage;
use crate::scroll_area_usage;
use crate::segmented_control_usage;
use crate::select_usage;
use crate::separator_usage;
use crate::sheet_usage;
use crate::sidebar_usage;
use crate::skeleton_usage;
use crate::slider_usage;
use crate::sortable_list_usage;
use crate::spinner_usage;
use crate::status_bar_usage;
use crate::stepper_usage;
use crate::tabs_usage;
use crate::tags_input_usage;
use crate::textarea_usage;
use crate::time_field_usage;
use crate::titlebar_usage;
use crate::toast_usage;
use crate::toggle_group_usage;
use crate::toggle_usage;
use crate::toolbar_usage;
use crate::tooltip_usage;
use crate::tree_usage;
use crate::virtual_list_usage;
use crate::widgets::{place_label, place_part};

pub const ID_BADGE_PREVIEW: NodeId = gid(1);
pub const CARD_PREVIEW_IDS: [NodeId; 3] = [gid(1), gid(2), gid(3)];
pub const SEPARATOR_PREVIEW_IDS: [NodeId; 5] = [gid(52), gid(53), gid(54), gid(55), gid(56)];
pub const TIMELINE_PREVIEW_IDS: [NodeId; 5] = [gid(63), gid(64), gid(65), gid(66), gid(67)];
pub const TIMELINE_SCROLL_IDS: [NodeId; 2] = [gid(350), gid(351)];
pub const KBD_PREVIEW_IDS: [NodeId; 4] = [gid(72), gid(73), gid(74), gid(75)];
pub const DESCRIPTION_LIST_PREVIEW_IDS: [NodeId; 2] = [gid(76), gid(77)];
pub const DESCRIPTION_LIST_PREVIEW_ROWS: [[NodeId; 3]; 3] = [
    [gid(78), gid(79), gid(80)],
    [gid(81), gid(82), gid(83)],
    [gid(84), gid(85), gid(86)],
];
const INPUT_LABEL: &str = "Project name";

/// NodeId base riêng cho gallery (không đụng dải của Chrome & 51 primitives).
const GID_BASE: u64 = 9_000;
const fn gid(offset: u64) -> NodeId {
    NodeId(GID_BASE + offset)
}

fn layout_for(tokens: &GeistTokens, width: f64, height: f64) -> taffy::Style {
    taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(width as f32),
            height: taffy::Dimension::length(height as f32),
        },
        padding: taffy::Rect {
            left: taffy::LengthPercentage::length(tokens.pad_x),
            right: taffy::LengthPercentage::length(tokens.pad_x),
            top: taffy::LengthPercentage::length(tokens.pad_y),
            bottom: taffy::LengthPercentage::length(tokens.pad_y),
        },
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
pub struct ButtonPreviewWidths {
    enabled: f64,
    disabled: f64,
}

pub fn measure_button_widths(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> ButtonPreviewWidths {
    let style = uicraft_components::button::button_style(tokens);
    let pixel_scale = f64::from(scale.max(0.01));
    let mut measure = |label: &str, flags| {
        let resolved = style.resolve(&PartState::new().with_flag(flags, true));
        let text = TextStyle {
            size: resolved.font_size.unwrap_or(14.0),
            bold: resolved.font_bold.unwrap_or(false),
            family: resolved.font_family.unwrap_or_default(),
            weight: resolved.font_weight,
            italic: resolved.font_italic.unwrap_or(false),
            ..TextStyle::default()
        };
        let metrics = engine.measure_text_aligned(
            label,
            text,
            resolved.text_align.unwrap_or(TextAlign::Center),
            None,
            scale,
        );
        let width = (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale;
        (width + 2.0 * f64::from(tokens.pad_x)).ceil()
    };
    let enabled = [
        (BUTTON_DEFAULT, PartStateFlags::NONE),
        (BUTTON_HOVER, PartStateFlags::HOVER),
        (BUTTON_PRESSED, PartStateFlags::PRESSED),
        (BUTTON_FOCUS, PartStateFlags::FOCUS_VISIBLE),
    ]
    .into_iter()
    .map(|(label, flags)| measure(label, flags))
    .fold(0.0, f64::max);
    ButtonPreviewWidths {
        enabled,
        disabled: measure(BUTTON_DISABLED, PartStateFlags::DISABLED),
    }
}

fn build_buttons(
    state: &PreviewState,
    tree: &mut UnstyledTree,
    tokens: &GeistTokens,
    area: Rect,
    widths: Option<ButtonPreviewWidths>,
) {
    let height = f64::from(tokens.ctrl_height);
    let widths = widths.unwrap_or(ButtonPreviewWidths {
        enabled: 2.0 * height,
        disabled: 2.0 * height,
    });
    let gap = f64::from(tokens.gap).min(area.width);
    let fit = ((area.width - gap) / (widths.enabled + widths.disabled)).clamp(0.0, 1.0);
    let enabled_width = widths.enabled * fit;
    let disabled_width = widths.disabled * fit;
    let enabled_rect = Rect {
        x: area.x + (area.width - enabled_width - gap - disabled_width) * 0.5,
        y: area.y + (area.height - height) * 0.5,
        width: enabled_width,
        height,
    };
    let disabled_rect = Rect {
        x: enabled_rect.x + enabled_width + gap,
        width: disabled_width,
        ..enabled_rect
    };
    button_usage::mount_buttons(
        tree,
        &state.button,
        &state.disabled_button,
        enabled_rect,
        disabled_rect,
        tokens,
    );
}

/// Dựng màn hình test cho đúng 1 recipe.
#[allow(clippy::too_many_arguments)]
pub fn build(
    state: &mut PreviewState,
    component: RegistryComponent,
    tree: &mut UnstyledTree,
    tokens: &GeistTokens,
    area: Rect,
    scale_factor: f64,
    pointer_position: Option<Point>,
    button_widths: Option<ButtonPreviewWidths>,
    preview_size: Option<Size>,
) {
    if component == RegistryComponent::Button {
        build_buttons(state, tree, tokens, area, button_widths);
        return;
    }
    if component == RegistryComponent::Toggle {
        let widths = state.toggle_widths.unwrap_or_else(|| {
            toggle_usage::measure_toggle_widths(tokens, &mut TextEngine::new(), 1.0)
        });
        state.toggle_widths = Some(widths);
        toggle_usage::mount_toggles(
            tree,
            &state.toggle,
            &state.disabled_toggle,
            area,
            widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::ToggleGroup {
        let widths = state.toggle_group_widths.unwrap_or_else(|| {
            toggle_group_usage::measure_item_widths(tokens, &mut TextEngine::new(), 1.0)
        });
        state.toggle_group_widths = Some(widths);
        toggle_group_usage::mount_toggle_group(tree, &state.toggle_group, area, widths, tokens);
        return;
    }
    if component == RegistryComponent::Slider {
        let width = state.slider_width.unwrap_or_else(|| {
            slider_usage::measure_slider_width(tokens, &mut TextEngine::new(), 1.0)
        });
        state.slider_width = Some(width);
        slider_usage::mount_sliders(
            tree,
            &state.slider,
            &state.disabled_slider,
            [
                ID_SLIDER_LABEL,
                ID_SLIDER_VALUE,
                ID_SLIDER_DISABLED_LABEL,
                ID_SLIDER_DISABLED_VALUE,
            ],
            area,
            width,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::RangeSlider {
        let measurements = *state.range_slider_measurements.get_or_insert_with(|| {
            range_slider_usage::measure_range_slider(tokens, &mut TextEngine::new(), 1.0)
        });
        range_slider_usage::mount_range_sliders(
            tree,
            &state.range_slider,
            &state.disabled_range_slider,
            [ID_RSLIDER_TRACK, ID_RSLIDER_DISABLED_TRACK],
            [
                ID_RSLIDER_LABEL,
                ID_RSLIDER_VALUE,
                ID_RSLIDER_DISABLED_LABEL,
                ID_RSLIDER_DISABLED_VALUE,
            ],
            area,
            measurements,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Input {
        let height = f64::from(tokens.ctrl_height);
        let width = (area.width - 8.0).min(260.0);
        let label_height = f64::from(tokens.line_height);
        let gap = f64::from(tokens.gap);
        let label = Rect {
            x: area.x + ((area.width - width) * 0.5).max(0.0),
            y: area.y + ((area.height - label_height - gap - height) * 0.5).max(0.0),
            width,
            height: label_height,
        };
        place_label(
            tree,
            gid(9_001),
            label,
            INPUT_LABEL.into(),
            tokens.fg,
            tokens.font_size,
            false,
        );
        place_part(
            tree,
            uicraft_components::input::input_part(
                &state.text_input,
                INPUT_LABEL,
                "Enter a project name",
                false,
                layout_for(tokens, width, height),
                tokens,
            ),
            Rect {
                y: label.y + label.height + gap,
                height,
                ..label
            },
        );
        return;
    }
    if component == RegistryComponent::Textarea {
        textarea_usage::mount_text_areas(
            tree,
            textarea_usage::TextareaMount {
                enabled: &state.text_area,
                disabled: &state.disabled_text_area,
                label_ids: [ID_TEXT_AREA_LABEL, ID_TEXT_AREA_DISABLED_LABEL],
                enabled_height: state.textarea_height,
                width: state.textarea_width,
                resize: state.textarea_resize.as_ref(),
                resize_width: state.textarea_resize_width.as_ref(),
                content_height: state.textarea_content_height,
                scroll: state.textarea_scroll,
            },
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::PasswordInput {
        password_input_usage::mount_password_inputs(
            tree,
            &state.password,
            &state.disabled_password,
            [ID_PASS_LABEL, ID_PASS_DISABLED_LABEL],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::NumberInput {
        number_input_usage::mount_number_input(
            tree,
            &state.number_input,
            [ID_NUM_LABEL, ID_NUM_RANGE],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::OtpInput {
        otp_input_usage::mount_otp_input(
            tree,
            &state.otp_input,
            [ID_OTP_LABEL, ID_OTP_INSTRUCTIONS],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::TagsInput {
        tags_input_usage::mount_tags_input(
            tree,
            &state.tags_input,
            [
                crate::preview_state::ID_TAGS_LABEL,
                crate::preview_state::ID_TAGS_INSTRUCTIONS,
                crate::preview_state::ID_TAGS_STATUS,
            ],
            area,
            &state.tag_widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Field {
        field_usage::mount_email_field(tree, &state.email_field, area, tokens);
        return;
    }
    if component == RegistryComponent::Editable {
        editable_usage::mount_editable(
            tree,
            &state.editable,
            [ID_EDITABLE_LABEL, ID_EDITABLE_INSTRUCTIONS],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::SegmentedControl {
        let widths = state.segment_widths.unwrap_or_else(|| {
            segmented_control_usage::measure_segments(tokens, &mut TextEngine::new(), 1.0)
        });
        state.segment_widths = Some(widths);
        segmented_control_usage::mount_segmented_control(
            tree,
            &state.segmented,
            ID_SEGMENTED_LABEL,
            area,
            widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Rating {
        rating_usage::mount_rating(
            tree,
            &state.rating,
            [ID_RATING_LABEL, ID_RATING_READOUT],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::TimeField {
        time_field_usage::mount_time_field(
            tree,
            &state.time_field,
            TIME_FIELD_SEGMENT_IDS,
            [ID_TIME_FIELD_LABEL, ID_TIME_FIELD_READOUT],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Switch {
        let height = f64::from(tokens.ctrl_height);
        let width = (area.width - 8.0).min(260.0);
        let rect = Rect {
            x: area.x + ((area.width - width) * 0.5).max(0.0),
            y: area.y + ((area.height - height) * 0.5).max(0.0),
            width,
            height,
        };
        place_part(
            tree,
            uicraft_components::switch::switch_part(
                &state.switch,
                "Notifications",
                layout_for(tokens, width, height),
                tokens,
            ),
            rect,
        );
        return;
    }
    if component == RegistryComponent::Checkbox {
        let width = state.checkbox_width.unwrap_or_else(|| {
            checkbox_usage::measure_checkbox_width(tokens, &mut TextEngine::new(), 1.0)
        });
        state.checkbox_width = Some(width);
        checkbox_usage::mount_checkboxes(tree, &state.checkboxes, area, width, tokens);
        return;
    }
    if component == RegistryComponent::RadioGroup {
        let width = state.radio_width.unwrap_or_else(|| {
            radio_group_usage::measure_radio_width(tokens, &mut TextEngine::new(), 1.0)
        });
        state.radio_width = Some(width);
        radio_group_usage::mount_radio_group(
            tree,
            &state.radio_group,
            [ID_RG, ID_RG_LABEL],
            area,
            width,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Badge {
        let size = preview_size
            .unwrap_or_else(|| badge_usage::measure_badge(tokens, &mut TextEngine::new(), 1.0));
        badge_usage::mount_badge(tree, ID_BADGE_PREVIEW, area, size, tokens);
        return;
    }
    if component == RegistryComponent::Card {
        let size = preview_size
            .unwrap_or_else(|| card_usage::measure_card(tokens, &mut TextEngine::new(), 1.0));
        card_usage::mount_card(tree, CARD_PREVIEW_IDS, area, size, 1, tokens);
        return;
    }
    if component == RegistryComponent::Dialog {
        let size = preview_size
            .unwrap_or_else(|| dialog_usage::measure_trigger(tokens, &mut TextEngine::new(), 1.0));
        dialog_usage::mount_trigger(tree, &state.dialog_trigger, area, size, tokens);
        return;
    }
    if component == RegistryComponent::AlertDialog {
        let size = preview_size.unwrap_or_else(|| {
            alert_dialog_usage::measure_trigger(tokens, &mut TextEngine::new(), 1.0)
        });
        alert_dialog_usage::mount_trigger(
            tree,
            &state.alert_dialog_trigger,
            ID_ADLG_STATUS,
            state.alert_dialog_status,
            area,
            size,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Sheet {
        let size = preview_size
            .unwrap_or_else(|| sheet_usage::measure_trigger(tokens, &mut TextEngine::new(), 1.0));
        sheet_usage::mount_trigger(
            tree,
            &state.sheet_trigger,
            ID_SHEET_STATUS,
            state.sheet_status,
            area,
            size,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Popover {
        let size = state
            .popover_trigger_size
            .unwrap_or_else(|| popover_usage::measure_trigger(tokens, &mut TextEngine::new(), 1.0));
        state.popover_trigger_size = Some(size);
        popover_usage::mount_trigger(
            tree,
            &state.popover,
            ID_POP_STATUS,
            state.popover_alerts_paused,
            area,
            size,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Tooltip {
        let sizes = state.tooltip_trigger_sizes.unwrap_or_else(|| {
            tooltip_usage::measure_triggers(tokens, &mut TextEngine::new(), 1.0)
        });
        state.tooltip_trigger_sizes = Some(sizes);
        tooltip_usage::mount_triggers(
            tree,
            &state.tooltip_triggers,
            &state.tooltips,
            area,
            sizes,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::HoverCard {
        let size = state.hover_card_trigger_size.unwrap_or_else(|| {
            hover_card_usage::measure_trigger(tokens, &mut TextEngine::new(), 1.0)
        });
        state.hover_card_trigger_size = Some(size);
        hover_card_usage::mount_trigger(
            tree,
            &state.hover_card,
            &state.hover_card_trigger,
            ID_HC_STATUS,
            state.hover_card_following,
            area,
            size,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Tabs {
        let sizes = state
            .tab_sizes
            .unwrap_or_else(|| tabs_usage::measure_tabs(tokens, &mut TextEngine::new(), 1.0));
        tabs_usage::mount_tabs(
            tree,
            &state.tabs,
            [ID_TABS, ID_TABS_PANEL, ID_TABS_CONTENT],
            area,
            sizes,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Select {
        let size = state.select_size.get_or_insert_with(|| {
            select_usage::measure_select(&state.select, tokens, &mut TextEngine::new(), 1.0)
        });
        select_usage::mount_trigger(tree, &state.select, ID_SELECT_LABEL, area, size, tokens);
        return;
    }
    if component == RegistryComponent::Dropdown {
        let size = state.dropdown_size.unwrap_or_else(|| {
            dropdown_usage::measure_dropdown(&state.dropdown, tokens, &mut TextEngine::new(), 1.0)
        });
        state.dropdown_size = Some(size);
        dropdown_usage::mount_trigger(
            tree,
            &state.dropdown,
            ID_DROPDOWN_STATUS,
            state.dropdown_last_action,
            area,
            size,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::ContextMenu {
        let widths = state.context_menu_widths.unwrap_or_else(|| {
            context_menu_usage::measure_context_menu(
                &state.context_menu,
                tokens,
                &mut TextEngine::new(),
                1.0,
            )
        });
        state.context_menu_widths = Some(widths);
        context_menu_usage::mount_target(
            tree,
            &state.context_menu,
            ID_CTX_AREA,
            ID_CTX_STATUS,
            CTX_ROOT_ITEM_IDS[2],
            CTX_SUBMENU_ITEM_IDS[1],
            state.context_menu_last_action,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Menubar {
        let metrics = state.menubar_metrics.unwrap_or_else(|| {
            menubar_usage::measure_menubar(&state.menubar, tokens, &mut TextEngine::new(), 1.0)
        });
        state.menubar_metrics = Some(metrics);
        menubar_usage::mount_bar(
            tree,
            &state.menubar,
            ID_MENUBAR_STATUS,
            MENUBAR_EDIT_ITEM_IDS[2],
            MENUBAR_ZOOM_ITEM_IDS,
            state.menubar_last_action,
            area,
            metrics,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::NavigationMenu {
        let widths = state.nav_menu_widths.unwrap_or_else(|| {
            navigation_menu_usage::measure_triggers(
                &state.nav_menu,
                tokens,
                &mut TextEngine::new(),
                1.0,
            )
        });
        state.nav_menu_widths = Some(widths);
        navigation_menu_usage::mount_navigation_menu(
            tree,
            &state.nav_menu,
            state.nav_page,
            [ID_NAVMENU_HEADING, ID_NAVMENU_BODY],
            area,
            widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Accordion {
        accordion_usage::mount_accordion(
            tree,
            &state.accordion,
            &state.accordion_controls,
            ID_ACCORDION,
            ACCORDION_HEADINGS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Collapsible {
        collapsible_usage::mount_collapsible(
            tree,
            &state.collapsible,
            &state.collapsible_control,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Toolbar {
        let widths = state
            .toolbar_item_widths
            .unwrap_or_else(|| toolbar_usage::measure_items(tokens, &mut TextEngine::new(), 1.0));
        state.toolbar_item_widths = Some(widths);
        toolbar_usage::mount_toolbar(
            tree,
            &state.toolbar,
            [
                crate::preview_state::ID_TB,
                crate::preview_state::ID_TOOLBAR_SAMPLE,
            ],
            area,
            widths,
            state.toolbar_text_size,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Breadcrumb {
        use crate::preview_state::{
            BREADCRUMB_SEPARATORS, ID_BREADCRUMB_BODY, ID_BREADCRUMB_HEADING,
        };
        let widths = state.breadcrumb_widths.unwrap_or_else(|| {
            breadcrumb_usage::measure_items(tokens, &mut TextEngine::new(), 1.0)
        });
        state.breadcrumb_widths = Some(widths);
        breadcrumb_usage::mount_breadcrumb(
            tree,
            &state.breadcrumb,
            [ID_BREADCRUMB_HEADING, ID_BREADCRUMB_BODY],
            BREADCRUMB_SEPARATORS,
            area,
            widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Pagination {
        use crate::preview_state::{ID_PAG_STATUS, PAG_ELLIPSES, PAG_RESULTS};
        pagination_usage::mount_pagination(
            tree,
            &state.pagination,
            ID_PAG_STATUS,
            PAG_RESULTS,
            PAG_ELLIPSES,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::CopyButton {
        copy_button_usage::mount_preview(
            tree,
            &state.copy_button,
            crate::preview_state::COPY_BUTTON_PREVIEW_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::AvatarGroup {
        avatar_group_usage::mount_preview(
            tree,
            &state.avatar_group,
            crate::preview_state::AVATAR_GROUP_PREVIEW_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::InputGroup {
        input_group_usage::mount_preview(
            tree,
            &state.input_group,
            crate::preview_state::INPUT_GROUP_ADDONS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::ButtonGroup {
        button_group_usage::mount_preview(
            tree,
            &state.button_group,
            crate::preview_state::BUTTON_GROUP_PREVIEW_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::EmptyState {
        empty_state_usage::mount_preview(
            tree,
            &state.empty_state,
            crate::preview_state::EMPTY_STATE_PREVIEW_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::StatusBar {
        status_bar_usage::mount_preview(
            tree,
            &state.status_bar,
            crate::preview_state::STATUS_BAR_PREVIEW_IDS,
            crate::preview_state::STATUS_BAR_PREVIEW_SEPARATORS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Sidebar {
        use crate::preview_state::{
            ID_SIDEBAR_PREVIEW_BODY, ID_SIDEBAR_PREVIEW_NAV, ID_SIDEBAR_PREVIEW_PANEL,
        };
        sidebar_usage::mount_preview(
            tree,
            &state.sidebar_preview,
            [
                ID_SIDEBAR_PREVIEW_NAV,
                ID_SIDEBAR_PREVIEW_PANEL,
                ID_SIDEBAR_PREVIEW_BODY,
            ],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Skeleton {
        skeleton_usage::mount_preview(
            tree,
            &state.skeleton,
            crate::preview_state::SKELETON_PREVIEW_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Spinner {
        spinner_usage::mount_preview(
            tree,
            &state.spinner,
            [
                crate::preview_state::ID_SPINNER_ICON,
                crate::preview_state::ID_SPINNER_STATUS,
            ],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Titlebar {
        titlebar_usage::mount_preview(
            tree,
            &mut state.titlebar,
            crate::preview_state::TITLEBAR_FRAME_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Kbd {
        let metrics = state.kbd_metrics.get_or_insert_with(|| {
            kbd_usage::measure_preview(tokens, &mut TextEngine::new(), scale_factor as f32)
        });
        kbd_usage::mount_preview(tree, KBD_PREVIEW_IDS, area, metrics, tokens);
        return;
    }
    if component == RegistryComponent::Alert {
        alert_usage::mount_preview(
            tree,
            &state.alert,
            crate::preview_state::ALERT_MESSAGE_IDS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Timeline {
        state
            .timeline
            .mount_preview(tree, area, scale_factor as f32, tokens);
        return;
    }
    if component == RegistryComponent::Separator {
        separator_usage::mount_preview(tree, SEPARATOR_PREVIEW_IDS, area, tokens);
        return;
    }
    if component == RegistryComponent::Avatar {
        avatar_usage::mount_preview(
            tree,
            &state.avatar,
            crate::preview_state::AVATAR_CAPTIONS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Meter {
        use crate::preview_state::{ID_METER_DETAIL, ID_METER_LABEL};
        meter_usage::mount_preview(
            tree,
            &state.meter,
            [ID_METER_LABEL, ID_METER_DETAIL],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Progress {
        use crate::preview_state::{ID_PROGRESS_LABEL, ID_PROGRESS_STATUS};
        progress_usage::mount_preview(
            tree,
            &state.progress,
            [ID_PROGRESS_LABEL, ID_PROGRESS_STATUS],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::FileDropZone {
        use crate::preview_state::{ID_DROP_HINT, ID_DROP_STATUS};
        file_drop_zone_usage::mount_preview(
            tree,
            &state.drop_zone,
            &state.drop_feedback,
            [ID_DROP_HINT, ID_DROP_STATUS],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Kanban {
        kanban_usage::mount_preview(
            tree,
            &state.kanban,
            crate::preview_state::ID_KANBAN_STATUS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::SortableList {
        sortable_list_usage::mount_preview(
            tree,
            &state.sortable,
            crate::preview_state::SORTABLE_CONTROLS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Carousel {
        use crate::preview_state::{CAROUSEL_CONTENT, ID_CAROUSEL_HEADING};
        carousel_usage::mount_preview(
            tree,
            &state.carousel,
            ID_CAROUSEL_HEADING,
            CAROUSEL_CONTENT,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Stepper {
        use crate::preview_state::{ID_STEPPER_DETAIL, ID_STEPPER_STATUS};
        let widths = state
            .stepper_widths
            .clone()
            .unwrap_or_else(|| stepper_usage::measure_widths(tokens, &mut TextEngine::new(), 1.0));
        state.stepper_widths = Some(widths.clone());
        stepper_usage::mount_wizard(
            tree,
            &state.stepper,
            [&state.stepper_prev, &state.stepper_next],
            [ID_STEPPER_STATUS, ID_STEPPER_DETAIL],
            area,
            &widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Toast {
        let sizes = state
            .toast_trigger_sizes
            .unwrap_or_else(|| toast_usage::measure_triggers(tokens, &mut TextEngine::new(), 1.0));
        state.toast_trigger_sizes = Some(sizes);
        toast_usage::mount_controls(
            tree,
            &state.toast_triggers,
            &state.toasts,
            ID_TOAST_STATUS,
            &state.toast_last_event,
            area,
            sizes,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Command {
        let size = preview_size
            .unwrap_or_else(|| command_usage::measure_trigger(tokens, &mut TextEngine::new(), 1.0));
        command_usage::mount_trigger(tree, &state.command_trigger, area, size, tokens);
        return;
    }
    if component == RegistryComponent::Listbox {
        let width = state.listbox_width.unwrap_or_else(|| {
            listbox_usage::measure_width(&state.listbox, tokens, &mut TextEngine::new(), 1.0)
        });
        state.listbox_width = Some(width);
        listbox_usage::mount_listbox_preview(
            tree,
            &state.listbox,
            [ID_LISTBOX, ID_LISTBOX_LABEL, ID_LISTBOX_STATUS],
            area,
            width,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Combobox {
        let metrics = state.combobox_metrics.clone().unwrap_or_else(|| {
            combobox_usage::measure_combobox(&state.combobox, tokens, &mut TextEngine::new(), 1.0)
        });
        state.combobox_metrics = Some(metrics.clone());
        combobox_usage::mount_combobox_preview(
            tree,
            &state.combobox,
            [ID_COMBO_LABEL, ID_COMBO_STATUS],
            COMBO_TAG_IDS,
            state.combobox_tag_press.pressed(),
            area,
            &metrics,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Calendar {
        calendar_usage::mount_calendar_preview(
            tree,
            &state.calendar,
            CalendarIds {
                panel_id: ID_CALENDAR_PANEL,
                heading_id: ID_CALENDAR_HEADING,
                prev_id: ID_CALENDAR_PREV,
                next_id: ID_CALENDAR_NEXT,
                grid_id: ID_CALENDAR,
                weekday_ids: CALENDAR_WEEKDAY_IDS,
            },
            &state.calendar_controls,
            ID_CALENDAR_STATUS,
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::DatePicker {
        let width = state.date_picker_trigger_width.unwrap_or_else(|| {
            date_picker_usage::measure_trigger_width(tokens, &mut TextEngine::new(), 1.0)
        });
        state.date_picker_trigger_width = Some(width);
        date_picker_usage::mount_date_picker_preview(
            tree,
            &state.date_picker,
            [ID_DP_LABEL, ID_DP_STATUS],
            area,
            width,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::DateRangePicker {
        let widths = state.date_range_widths.unwrap_or_else(|| {
            date_range_picker_usage::measure_widths(tokens, &mut TextEngine::new(), 1.0)
        });
        state.date_range_widths = Some(widths);
        date_range_picker_usage::mount_date_range_preview(
            tree,
            &state.date_range,
            &state.date_range_preset,
            [ID_DRP_LABEL, ID_DRP_STATUS],
            area,
            widths,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::ColorPicker {
        color_picker_usage::mount_color_picker_preview(
            tree,
            &state.color_picker,
            ID_COLOR_GRP,
            ID_COLOR_SWATCH,
            [ID_COLOR_LABEL, ID_COLOR_STATUS],
            area,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::DataGrid {
        let preview_metrics = data_grid_usage::preview_metrics(area, tokens);
        state.data_grid.set_viewport(Size {
            width: preview_metrics.body_rect.width,
            height: preview_metrics.body_rect.height,
        });
        let metrics = data_grid_usage::mount_data_grid_preview(
            tree,
            &state.data_grid,
            [ID_GRID_LABEL, ID_GRID_STATUS],
            [ID_GRID_SCROLL, ID_GRID_H_SCROLL],
            state.data_grid_scrollbar_dragging,
            state.data_grid_focused,
            pointer_position.is_some_and(|point| preview_metrics.table_rect.contains(point)),
            area,
            scale_factor,
            tokens,
        );
        state.data_grid_metrics = Some(metrics);
        return;
    }
    if component == RegistryComponent::VirtualList {
        let preview_metrics = virtual_list_usage::preview_metrics(area, tokens);
        state.virtual_list.set_viewport(Size {
            width: preview_metrics.viewport_rect.width,
            height: preview_metrics.viewport_rect.height,
        });
        let btn_width = *state.virtual_list_toggle_width.get_or_insert_with(|| {
            virtual_list_usage::measure_toggle_button_width(tokens, &mut TextEngine::new(), 1.0)
        });
        let metrics = virtual_list_usage::mount_virtual_list_preview(
            tree,
            &state.virtual_list,
            &state.virtual_list_toggle_btn,
            [ID_VLIST_LABEL, ID_VLIST_STATUS],
            ID_VLIST_SCROLL,
            state.virtual_list_scrollbar_dragging,
            state.virtual_list_focused,
            btn_width,
            area,
            tokens,
        );
        state.virtual_list_metrics = Some(metrics);
        return;
    }
    if component == RegistryComponent::Tree {
        let width = state.tree_width.unwrap_or_else(|| {
            tree_usage::measure_width(&state.tree, tokens, &mut TextEngine::new(), 1.0)
        });
        state.tree_width = Some(width);
        tree_usage::mount_tree_preview(
            tree,
            &state.tree,
            [ID_TREE, ID_TREE_LABEL, ID_TREE_STATUS],
            state.tree_focused,
            state.tree_hovered,
            area,
            width,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::ScrollArea {
        let btn_width = *state.scroll_area_action_width.get_or_insert_with(|| {
            scroll_area_usage::measure_action_button_width(tokens, &mut TextEngine::new(), 1.0)
        });
        scroll_area_usage::mount_scroll_area_preview(
            tree,
            &mut state.scroll_area,
            &state.scroll_area_action_btn,
            [ID_SCROLL_LABEL, ID_SCROLL_STATUS],
            state.scroll_area_focused,
            btn_width,
            area,
            pointer_position,
            tokens,
        );
        return;
    }
    if component == RegistryComponent::Resizable {
        let btn_width = *state.resizable_toggle_width.get_or_insert_with(|| {
            resizable_usage::measure_toggle_button_width(tokens, &mut TextEngine::new(), 1.0)
        });
        let metrics = resizable_usage::mount_resizable_preview(
            tree,
            &mut state.resizable,
            &state.resizable_toggle_btn,
            [
                ID_RESIZABLE_GROUP,
                ID_RESIZABLE_PRIMARY,
                ID_RESIZABLE_SECONDARY,
                ID_RESIZABLE_LABEL,
                ID_RESIZABLE_STATUS,
            ],
            state.resizable_focused,
            btn_width,
            area,
            scale_factor,
            tokens,
        );
        state.resizable_metrics = Some(metrics);
        return;
    }
    if component == RegistryComponent::CodeEditor {
        let viewport = uicraft_components::code_editor::code_editor_viewport(area, tokens);
        state.code_editor.set_viewport(Size {
            width: viewport.width,
            height: viewport.height,
        });
        let frame = code_editor_usage::mount_editor(
            tree,
            &state.code_editor,
            Rc::clone(&state.code_editor_scene),
            area,
            tokens,
        );
        state.code_editor_frame = frame;
        state.code_editor_viewport = viewport;
        return;
    }
    debug_assert_eq!(component, RegistryComponent::DescriptionList);
    description_list_usage::mount_preview(
        tree,
        DESCRIPTION_LIST_PREVIEW_IDS,
        DESCRIPTION_LIST_PREVIEW_ROWS,
        area,
        tokens,
    );
}
