//! Embedded offline Geist component & theme registry (0 runtime dependencies).

/// Descriptor for a copy-paste styled component recipe in `registry/components/`.
#[derive(Debug, Clone, Copy)]
pub struct ComponentRecipe {
    /// CLI name (kebab-case), e.g. `"code-editor"`.
    pub name: &'static str,
    /// Rust module / file stem (snake_case), e.g. `"code_editor"`.
    pub module: &'static str,
    /// Underlying headless primitive(s) wrapped.
    pub primitive: &'static str,
    /// Short human-readable summary.
    pub summary: &'static str,
    /// Full Rust source file copied into `src/ui/<module>.rs`.
    pub source: &'static str,
}

/// Descriptor for a live hot-reloadable TOML theme preset in `registry/themes/`.
#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub name: &'static str,
    pub summary: &'static str,
    pub toml: &'static str,
}

pub const TOKENS_SOURCE: &str = include_str!("../../../registry/tokens.rs");
pub const SKILL_MD_SOURCE: &str = include_str!("../../../docs/SKILL.md");

pub const THEMES: &[ThemePreset] = &[
    ThemePreset {
        name: "geist-dark",
        summary: "Vercel-inspired monochrome dark theme (#09090b canvas, crisp hairline borders)",
        toml: include_str!("../../../registry/themes/geist_dark.toml"),
    },
    ThemePreset {
        name: "geist-light",
        summary: "Vercel-inspired crisp monochrome light theme (#ffffff canvas)",
        toml: include_str!("../../../registry/themes/geist_light.toml"),
    },
    ThemePreset {
        name: "high-contrast",
        summary: "WCAG 2.2 AAA high-contrast dark theme (>= 7:1 contrast)",
        toml: include_str!("../../../registry/themes/high_contrast.toml"),
    },
];

pub const COMPONENTS: &[ComponentRecipe] = &[
    ComponentRecipe {
        name: "button",
        module: "button",
        primitive: "Button",
        summary: "Neutral button (h=32, font=12, r=8, icon=16, gap=8) + Default/Hover/Pressed/Focus/Disabled",
        source: include_str!("../../../registry/components/button.rs"),
    },
    ComponentRecipe {
        name: "input",
        module: "input",
        primitive: "TextInput",
        summary: "Text input (h=32, font=12, r=8) with focus ring, placeholder, IME & invalid state",
        source: include_str!("../../../registry/components/input.rs"),
    },
    ComponentRecipe {
        name: "switch",
        module: "switch",
        primitive: "Switch",
        summary: "Accessible toggle switch (h=32, font=12) with CHECKED, HOVER, PRESSED & FOCUS_VISIBLE",
        source: include_str!("../../../registry/components/switch.rs"),
    },
    ComponentRecipe {
        name: "badge",
        module: "badge",
        primitive: "PartSpec",
        summary: "Neutral compact pill badge (font=12, r=999) — override .style(...) freely",
        source: include_str!("../../../registry/components/badge.rs"),
    },
    ComponentRecipe {
        name: "card",
        module: "card",
        primitive: "PartSpec",
        summary: "Hairline bordered Geist surface container",
        source: include_str!("../../../registry/components/card.rs"),
    },
    ComponentRecipe {
        name: "dialog",
        module: "dialog",
        primitive: "Dialog",
        summary: "Centered modal overlay with backdrop + FocusTrap Cancel/Confirm buttons",
        source: include_str!("../../../registry/components/dialog.rs"),
    },
    ComponentRecipe {
        name: "tabs",
        module: "tabs",
        primitive: "Tabs",
        summary: "Segmented tab bar triggers with SELECTED & FOCUS_VISIBLE states",
        source: include_str!("../../../registry/components/tabs.rs"),
    },
    ComponentRecipe {
        name: "select",
        module: "select",
        primitive: "Select",
        summary: "Select trigger and floating menu option styles",
        source: include_str!("../../../registry/components/select.rs"),
    },
    ComponentRecipe {
        name: "command",
        module: "command",
        primitive: "CommandPalette",
        summary: "Cmd+K spotlight search overlay and highlighted row styles",
        source: include_str!("../../../registry/components/command.rs"),
    },
    ComponentRecipe {
        name: "code-editor",
        module: "code_editor",
        primitive: "CodeEditor",
        summary: "Virtualized Rope CodeEditor with RustSyntaxHighlighter & Geist palette",
        source: include_str!("../../../registry/components/code_editor.rs"),
    },
    ComponentRecipe {
        name: "checkbox",
        module: "checkbox",
        primitive: "Checkbox",
        summary: "Tri-state accessible checkbox (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/checkbox.rs"),
    },
    ComponentRecipe {
        name: "radio-group",
        module: "radio_group",
        primitive: "RadioGroup",
        summary: "Accessible radio group items (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/radio_group.rs"),
    },
    ComponentRecipe {
        name: "toggle",
        module: "toggle",
        primitive: "ToggleButton",
        summary: "Two-state pressed toggle button (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/toggle.rs"),
    },
    ComponentRecipe {
        name: "toggle-group",
        module: "toggle_group",
        primitive: "ToggleGroup",
        summary: "Single/multi-select toggle button group (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/toggle_group.rs"),
    },
    ComponentRecipe {
        name: "slider",
        module: "slider",
        primitive: "Slider",
        summary: "Continuous/stepped slider track + 16px thumb (h=32)",
        source: include_str!("../../../registry/components/slider.rs"),
    },
    ComponentRecipe {
        name: "range-slider",
        module: "range_slider",
        primitive: "RangeSlider",
        summary: "Dual-thumb range slider track + 16px thumbs (h=32)",
        source: include_str!("../../../registry/components/range_slider.rs"),
    },
    ComponentRecipe {
        name: "textarea",
        module: "textarea",
        primitive: "TextArea",
        summary: "Multiline text editor (font=12, lh=16, r=8) with focus & invalid states",
        source: include_str!("../../../registry/components/textarea.rs"),
    },
    ComponentRecipe {
        name: "password-input",
        module: "password_input",
        primitive: "PasswordInput",
        summary: "Masked password input (h=32, font=12, r=8) with automatic secret guardrail",
        source: include_str!("../../../registry/components/password_input.rs"),
    },
    ComponentRecipe {
        name: "number-input",
        module: "number_input",
        primitive: "NumberInput",
        summary: "Numeric spinbutton + 32x32 step controls (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/number_input.rs"),
    },
    ComponentRecipe {
        name: "otp-input",
        module: "otp_input",
        primitive: "OtpInput",
        summary: "32x32 square OTP/PIN verification slots (font=12, r=8)",
        source: include_str!("../../../registry/components/otp_input.rs"),
    },
    ComponentRecipe {
        name: "tags-input",
        module: "tags_input",
        primitive: "TagsInput",
        summary: "Multi-tag chip pills + inline input (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/tags_input.rs"),
    },
    ComponentRecipe {
        name: "field",
        module: "field",
        primitive: "Field",
        summary: "Form field label, helper description & ARIA alert error slot (font=12)",
        source: include_str!("../../../registry/components/field.rs"),
    },
    ComponentRecipe {
        name: "editable",
        module: "editable",
        primitive: "Editable",
        summary: "Click-to-edit inline text field (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/editable.rs"),
    },
    ComponentRecipe {
        name: "segmented-control",
        module: "segmented_control",
        primitive: "SegmentedControl",
        summary: "Segmented radio switch bar (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/segmented_control.rs"),
    },
    ComponentRecipe {
        name: "rating",
        module: "rating",
        primitive: "RatingGroup",
        summary: "Keyboard & pointer star rating control (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/rating.rs"),
    },
    ComponentRecipe {
        name: "time-field",
        module: "time_field",
        primitive: "TimeField",
        summary: "Segmented HH:MM:SS time input control (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/time_field.rs"),
    },
    ComponentRecipe {
        name: "alert-dialog",
        module: "alert_dialog",
        primitive: "AlertDialog",
        summary: "Explicit confirmation modal overlay (h=32 buttons, r=12 panel)",
        source: include_str!("../../../registry/components/alert_dialog.rs"),
    },
    ComponentRecipe {
        name: "sheet",
        module: "sheet",
        primitive: "Sheet",
        summary: "Spring-animated edge drawer panel with backdrop & swipe-to-dismiss",
        source: include_str!("../../../registry/components/sheet.rs"),
    },
    ComponentRecipe {
        name: "popover",
        module: "popover",
        primitive: "Popover",
        summary: "Auto-flip anchored floating popover surface (r=12, font=12)",
        source: include_str!("../../../registry/components/popover.rs"),
    },
    ComponentRecipe {
        name: "tooltip",
        module: "tooltip",
        primitive: "Tooltip",
        summary: "Compact anchored hover/focus hint (font=12, r=8)",
        source: include_str!("../../../registry/components/tooltip.rs"),
    },
    ComponentRecipe {
        name: "hover-card",
        module: "hover_card",
        primitive: "HoverCard",
        summary: "SafePolygon-protected rich hover preview surface (r=12)",
        source: include_str!("../../../registry/components/hover_card.rs"),
    },
    ComponentRecipe {
        name: "dropdown",
        module: "dropdown",
        primitive: "Dropdown",
        summary: "Dropdown menu trigger & selectable menu rows (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/dropdown.rs"),
    },
    ComponentRecipe {
        name: "context-menu",
        module: "context_menu",
        primitive: "ContextMenu",
        summary: "Right-click popup menu item styling (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/context_menu.rs"),
    },
    ComponentRecipe {
        name: "menubar",
        module: "menubar",
        primitive: "MenuBar",
        summary: "Desktop horizontal menu bar triggers (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/menubar.rs"),
    },
    ComponentRecipe {
        name: "navigation-menu",
        module: "navigation_menu",
        primitive: "NavigationMenu",
        summary: "Horizontal mega-menu triggers with SafePolygon support (h=32)",
        source: include_str!("../../../registry/components/navigation_menu.rs"),
    },
    ComponentRecipe {
        name: "accordion",
        module: "accordion",
        primitive: "Accordion",
        summary: "Expandable accordion section triggers (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/accordion.rs"),
    },
    ComponentRecipe {
        name: "collapsible",
        module: "collapsible",
        primitive: "Collapsible",
        summary: "Standalone disclosure toggle trigger (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/collapsible.rs"),
    },
    ComponentRecipe {
        name: "toolbar",
        module: "toolbar",
        primitive: "Toolbar",
        summary: "Roving-focus horizontal toolbar actions (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/toolbar.rs"),
    },
    ComponentRecipe {
        name: "breadcrumb",
        module: "breadcrumb",
        primitive: "Breadcrumb",
        summary: "Hierarchical breadcrumb path links (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/breadcrumb.rs"),
    },
    ComponentRecipe {
        name: "pagination",
        module: "pagination",
        primitive: "Pagination",
        summary: "32x32 page navigation buttons with ellipsis support (font=12, r=8)",
        source: include_str!("../../../registry/components/pagination.rs"),
    },
    ComponentRecipe {
        name: "stepper",
        module: "stepper",
        primitive: "Stepper",
        summary: "Multi-step linear/free wizard indicator items (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/stepper.rs"),
    },
    ComponentRecipe {
        name: "toast",
        module: "toast",
        primitive: "ToastQueue",
        summary: "Bottom-right stacked toast notifications with ARIA live region",
        source: include_str!("../../../registry/components/toast.rs"),
    },
    ComponentRecipe {
        name: "listbox",
        module: "listbox",
        primitive: "Listbox",
        summary: "Selectable list rows with typeahead & focus ring (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/listbox.rs"),
    },
    ComponentRecipe {
        name: "combobox",
        module: "combobox",
        primitive: "Combobox",
        summary: "Searchable input + selectable dropdown options (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/combobox.rs"),
    },
    ComponentRecipe {
        name: "calendar",
        module: "calendar",
        primitive: "Calendar",
        summary: "32x32 2D keyboard/pointer calendar day cells (font=12, r=8)",
        source: include_str!("../../../registry/components/calendar.rs"),
    },
    ComponentRecipe {
        name: "date-picker",
        module: "date_picker",
        primitive: "DatePicker",
        summary: "DatePicker trigger button + formatted value (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/date_picker.rs"),
    },
    ComponentRecipe {
        name: "date-range-picker",
        module: "date_range_picker",
        primitive: "DateRangePicker",
        summary: "Date range picker trigger + start-to-end label (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/date_range_picker.rs"),
    },
    ComponentRecipe {
        name: "color-picker",
        module: "color_picker",
        primitive: "ColorPicker",
        summary: "Live RGB/HEX swatch control (h=32, icon=16, gap=8, font=12)",
        source: include_str!("../../../registry/components/color_picker.rs"),
    },
    ComponentRecipe {
        name: "data-grid",
        module: "data_grid",
        primitive: "DataGrid",
        summary: "Sortable column headers & virtualized grid cells (h=32, font=12)",
        source: include_str!("../../../registry/components/data_grid.rs"),
    },
    ComponentRecipe {
        name: "virtual-list",
        module: "virtual_list",
        primitive: "VirtualList",
        summary: "O(log N) Fenwick variable-height virtualized list rows (font=12, r=8)",
        source: include_str!("../../../registry/components/virtual_list.rs"),
    },
    ComponentRecipe {
        name: "tree",
        module: "tree",
        primitive: "Tree",
        summary: "Expandable hierarchy tree rows with depth indentation (h=32, font=12)",
        source: include_str!("../../../registry/components/tree.rs"),
    },
    ComponentRecipe {
        name: "scroll-area",
        module: "scroll_area",
        primitive: "ScrollArea",
        summary: "Slim neutral scrollbar thumb wired to ScrollArea",
        source: include_str!("../../../registry/components/scroll_area.rs"),
    },
    ComponentRecipe {
        name: "resizable",
        module: "resizable",
        primitive: "Resizable",
        summary: "Hairline split-pane drag handle with hover/pressed/focus states",
        source: include_str!("../../../registry/components/resizable.rs"),
    },
    ComponentRecipe {
        name: "carousel",
        module: "carousel",
        primitive: "Carousel",
        summary: "32x32 prev/next slide controls & pill indicator dots",
        source: include_str!("../../../registry/components/carousel.rs"),
    },
    ComponentRecipe {
        name: "sortable-list",
        module: "sortable_list",
        primitive: "SortableList",
        summary: "Keyboard & pointer reorderable list rows (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/sortable_list.rs"),
    },
    ComponentRecipe {
        name: "kanban",
        module: "kanban",
        primitive: "KanbanBoard",
        summary: "Multi-column Kanban surfaces & draggable cards (r=12 / r=8)",
        source: include_str!("../../../registry/components/kanban.rs"),
    },
    ComponentRecipe {
        name: "file-drop-zone",
        module: "file_drop_zone",
        primitive: "FileDropZone",
        summary: "OS drag-and-drop file upload region with drag-over highlight (r=12)",
        source: include_str!("../../../registry/components/file_drop_zone.rs"),
    },
    ComponentRecipe {
        name: "progress",
        module: "progress",
        primitive: "Progress",
        summary: "Neutral hairline progress bar track & fill (r=4)",
        source: include_str!("../../../registry/components/progress.rs"),
    },
    ComponentRecipe {
        name: "meter",
        module: "meter",
        primitive: "Meter",
        summary: "Neutral hairline meter gauge track & fill (r=4)",
        source: include_str!("../../../registry/components/meter.rs"),
    },
    ComponentRecipe {
        name: "avatar",
        module: "avatar",
        primitive: "Avatar",
        summary: "32x32 circular initials/image avatar (font=12, r=999)",
        source: include_str!("../../../registry/components/avatar.rs"),
    },
    ComponentRecipe {
        name: "separator",
        module: "separator",
        primitive: "Separator",
        summary: "1px horizontal or vertical hairline divider",
        source: include_str!("../../../registry/components/separator.rs"),
    },
    ComponentRecipe {
        name: "timeline",
        module: "timeline",
        primitive: "Timeline",
        summary: "Ordered activity & milestone rows (h=32, font=12, r=8)",
        source: include_str!("../../../registry/components/timeline.rs"),
    },
    ComponentRecipe {
        name: "alert",
        module: "alert",
        primitive: "PartSpec",
        summary: "Neutral inline notice/alert banner with ARIA live region (font=12, r=8)",
        source: include_str!("../../../registry/components/alert.rs"),
    },
    ComponentRecipe {
        name: "kbd",
        module: "kbd",
        primitive: "PartSpec",
        summary: "Compact keyboard shortcut keycap pill (h=20, font=11, r=6)",
        source: include_str!("../../../registry/components/kbd.rs"),
    },
    ComponentRecipe {
        name: "titlebar",
        module: "titlebar",
        primitive: "WindowConfig",
        summary: "Frameless desktop custom titlebar with optional BackdropBlur glass & 32x32 window buttons",
        source: include_str!("../../../registry/components/titlebar.rs"),
    },
];

pub fn find_component(query: &str) -> Option<&'static ComponentRecipe> {
    let normalized = query.trim().to_ascii_lowercase().replace('_', "-");
    COMPONENTS
        .iter()
        .find(|c| c.name == normalized || c.module == query.trim().to_ascii_lowercase())
}

pub fn find_theme(query: &str) -> Option<&'static ThemePreset> {
    let normalized = query.trim().to_ascii_lowercase().replace('_', "-");
    THEMES.iter().find(|t| t.name == normalized)
}
