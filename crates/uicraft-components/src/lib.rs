//! Built-in styled components for UICraft.
//!
//! Each module is a self-contained recipe that turns a headless primitive from
//! `uicraft-primitives` into a `PartSpec` styled by the live theme:
//! `[parts.<component>]` -> `[parts.<role>]` -> neutral fallback (see [`tokens`]).
//!
//! Studio renders these recipes directly. `uicraft add` copies the same source files
//! into user apps.

pub mod icons;
pub mod tokens;
pub mod validation;

pub mod accordion;
pub mod alert;
pub mod alert_dialog;
pub mod avatar;
pub mod avatar_group;
pub mod badge;
pub mod breadcrumb;
pub mod button;
pub mod button_group;
pub mod calendar;
pub mod card;
pub mod carousel;
pub mod checkbox;
pub mod code_editor;
pub mod collapsible;
pub mod color_picker;
pub mod combobox;
pub mod command;
pub mod context_menu;
pub mod copy_button;
pub mod data_grid;
pub mod date_picker;
pub mod date_range_picker;
pub mod description_list;
pub mod dialog;
pub mod dropdown;
pub mod editable;
pub mod empty_state;
pub mod field;
pub mod file_drop_zone;
pub mod hover_card;
pub mod input;
pub mod input_group;
pub mod kanban;
pub mod kbd;
pub mod listbox;
pub mod menubar;
pub mod meter;
pub mod navigation_menu;
pub mod number_input;
pub mod otp_input;
pub mod pagination;
pub mod password_input;
pub mod popover;
pub mod progress;
pub mod radio_group;
pub mod range_slider;
pub mod rating;
pub mod resizable;
pub mod scroll_area;
pub mod segmented_control;
pub mod select;
pub mod separator;
pub mod sheet;
pub mod sidebar;
pub mod skeleton;
pub mod slider;
pub mod sortable_list;
pub mod spinner;
pub mod status_bar;
pub mod stepper;
pub mod switch;
pub mod tabs;
pub mod tags_input;
pub mod textarea;
pub mod time_field;
pub mod timeline;
pub mod titlebar;
pub mod toast;
pub mod toggle;
pub mod toggle_group;
pub mod toolbar;
pub mod tooltip;
pub mod tree;
pub mod virtual_list;

/// Every recipe module shipped in this crate (snake_case file stems).
pub const COMPONENT_MODULES: &[&str] = &[
    "accordion",
    "alert",
    "alert_dialog",
    "avatar",
    "avatar_group",
    "badge",
    "breadcrumb",
    "button",
    "button_group",
    "calendar",
    "card",
    "carousel",
    "checkbox",
    "code_editor",
    "collapsible",
    "color_picker",
    "combobox",
    "command",
    "context_menu",
    "copy_button",
    "data_grid",
    "date_picker",
    "date_range_picker",
    "description_list",
    "dialog",
    "dropdown",
    "editable",
    "empty_state",
    "field",
    "file_drop_zone",
    "hover_card",
    "input",
    "input_group",
    "kanban",
    "kbd",
    "listbox",
    "menubar",
    "meter",
    "navigation_menu",
    "number_input",
    "otp_input",
    "pagination",
    "password_input",
    "popover",
    "progress",
    "radio_group",
    "range_slider",
    "rating",
    "resizable",
    "scroll_area",
    "segmented_control",
    "select",
    "separator",
    "sheet",
    "sidebar",
    "skeleton",
    "slider",
    "sortable_list",
    "spinner",
    "status_bar",
    "stepper",
    "switch",
    "tabs",
    "tags_input",
    "textarea",
    "time_field",
    "timeline",
    "titlebar",
    "toast",
    "toggle",
    "toggle_group",
    "toolbar",
    "tooltip",
    "tree",
    "virtual_list",
];

/// Source text của mọi recipe (đúng file `uicraft add` copy) + `tokens.rs`, nhúng lúc build.
///
/// Dùng cho docs/gallery: hiển thị "code mặc định" mà user sẽ nhận được, **không** drift.
pub const COMPONENT_SOURCES: &[(&str, &str)] = &[
    ("tokens", include_str!("tokens.rs")),
    ("accordion", include_str!("accordion.rs")),
    ("alert", include_str!("alert.rs")),
    ("alert_dialog", include_str!("alert_dialog.rs")),
    ("avatar", include_str!("avatar.rs")),
    ("avatar_group", include_str!("avatar_group.rs")),
    ("badge", include_str!("badge.rs")),
    ("breadcrumb", include_str!("breadcrumb.rs")),
    ("button", include_str!("button.rs")),
    ("button_group", include_str!("button_group.rs")),
    ("calendar", include_str!("calendar.rs")),
    ("card", include_str!("card.rs")),
    ("carousel", include_str!("carousel.rs")),
    ("checkbox", include_str!("checkbox.rs")),
    ("code_editor", include_str!("code_editor.rs")),
    ("collapsible", include_str!("collapsible.rs")),
    ("color_picker", include_str!("color_picker.rs")),
    ("combobox", include_str!("combobox.rs")),
    ("command", include_str!("command.rs")),
    ("context_menu", include_str!("context_menu.rs")),
    ("copy_button", include_str!("copy_button.rs")),
    ("data_grid", include_str!("data_grid.rs")),
    ("date_picker", include_str!("date_picker.rs")),
    ("date_range_picker", include_str!("date_range_picker.rs")),
    ("description_list", include_str!("description_list.rs")),
    ("dialog", include_str!("dialog.rs")),
    ("dropdown", include_str!("dropdown.rs")),
    ("editable", include_str!("editable.rs")),
    ("empty_state", include_str!("empty_state.rs")),
    ("field", include_str!("field.rs")),
    ("file_drop_zone", include_str!("file_drop_zone.rs")),
    ("hover_card", include_str!("hover_card.rs")),
    ("input", include_str!("input.rs")),
    ("input_group", include_str!("input_group.rs")),
    ("kanban", include_str!("kanban.rs")),
    ("kbd", include_str!("kbd.rs")),
    ("listbox", include_str!("listbox.rs")),
    ("menubar", include_str!("menubar.rs")),
    ("meter", include_str!("meter.rs")),
    ("navigation_menu", include_str!("navigation_menu.rs")),
    ("number_input", include_str!("number_input.rs")),
    ("otp_input", include_str!("otp_input.rs")),
    ("pagination", include_str!("pagination.rs")),
    ("password_input", include_str!("password_input.rs")),
    ("popover", include_str!("popover.rs")),
    ("progress", include_str!("progress.rs")),
    ("radio_group", include_str!("radio_group.rs")),
    ("range_slider", include_str!("range_slider.rs")),
    ("rating", include_str!("rating.rs")),
    ("resizable", include_str!("resizable.rs")),
    ("scroll_area", include_str!("scroll_area.rs")),
    ("segmented_control", include_str!("segmented_control.rs")),
    ("select", include_str!("select.rs")),
    ("separator", include_str!("separator.rs")),
    ("sheet", include_str!("sheet.rs")),
    ("sidebar", include_str!("sidebar.rs")),
    ("skeleton", include_str!("skeleton.rs")),
    ("slider", include_str!("slider.rs")),
    ("sortable_list", include_str!("sortable_list.rs")),
    ("spinner", include_str!("spinner.rs")),
    ("status_bar", include_str!("status_bar.rs")),
    ("stepper", include_str!("stepper.rs")),
    ("switch", include_str!("switch.rs")),
    ("tabs", include_str!("tabs.rs")),
    ("tags_input", include_str!("tags_input.rs")),
    ("textarea", include_str!("textarea.rs")),
    ("time_field", include_str!("time_field.rs")),
    ("timeline", include_str!("timeline.rs")),
    ("titlebar", include_str!("titlebar.rs")),
    ("toast", include_str!("toast.rs")),
    ("toggle", include_str!("toggle.rs")),
    ("toggle_group", include_str!("toggle_group.rs")),
    ("toolbar", include_str!("toolbar.rs")),
    ("tooltip", include_str!("tooltip.rs")),
    ("tree", include_str!("tree.rs")),
    ("virtual_list", include_str!("virtual_list.rs")),
];

/// Lấy source của 1 module recipe (`"button"`, `"input"`, …, `"tokens"`).
pub fn source(module: &str) -> Option<&'static str> {
    COMPONENT_SOURCES
        .iter()
        .find(|(name, _)| *name == module)
        .map(|(_, src)| *src)
}
