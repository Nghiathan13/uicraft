//! Trạng thái tương tác thật cho **toàn bộ 51 Primitives + Animation + Agent Guardrails** trong `examples/studio`.
//! Không có mockup giả: mỗi demo sở hữu instance primitive thật từ `uicraft-primitives` & `uicraft-behaviors`!

use uicraft_behaviors::{
    CheckedState, ContainerId, Easing, FocusItem, HsvColor, InputEvent, NodeId, Orientation,
    PlatformProfile, Rect, SelectionMode, SemanticAction, Size, SkipDelayGroup, Spring,
    SpringConfig, TimerId, Timestamp, TreeNodeData, Tween,
};
use uicraft_primitives::{
    Accordion, AccordionMode, AccordionSection, AlertDialog, Breadcrumb, BreadcrumbItem, Button,
    Calendar, CalendarDate, CalendarSelectionMode, Carousel, Checkbox, CodeEditor, Collapsible,
    ColorPicker, Combobox, ComboboxItem, CommandItem, CommandPalette, ContextMenu, DataGrid,
    DataGridColumn, DatePicker, DateRangePicker, Dialog, Dropdown, DropdownItem, Editable,
    FileDropZone, HourCycle, HoverCard, KanbanBoard, KanbanCard, KanbanColumn, Listbox,
    ListboxItem, MenuBar, MenuBarEntry, MenuItem, Meter, NavMenuItem, NavigationMenu, NumberInput,
    OtpInput, Pagination, PasswordInput, Popover, Progress, RadioGroup, RangeSlider, RatingGroup,
    Resizable, ScrollArea, Select, SelectOption, Sheet, SheetSide, Slider, SortableItem,
    SortableList, StepItem, Stepper, Switch, Tabs, TabsActivationMode, TagsInput, TextArea,
    TextInput, TimeField, TimeValue, ToastQueue, ToggleButton, ToggleGroup, ToggleGroupItem,
    Toolbar, Tooltip, Tree,
};
use uicraft_runtime::{Color, ImageData, Style, StyleSheet};

// ============================================================================
// Phân bổ dải NodeId sạch (không bao giờ trùng giữa Chrome & 51 Primitives)
// ============================================================================
pub const ID_ROOT: NodeId = NodeId(0);
pub const ID_STAGE_BG: NodeId = NodeId(5);

// Group 1: Focus & Press (1000..1199)
pub const ID_BTN_PRIMARY: NodeId = NodeId(1001);
pub const ID_TOGGLE_BTN: NodeId = NodeId(1002);
pub const ID_TOGGLE_GRP: NodeId = NodeId(1010);
pub const ID_TB: NodeId = NodeId(1020);
pub const ID_TABS: NodeId = NodeId(1030);
pub const ID_RG: NodeId = NodeId(1040);
pub const ID_CHECKBOX: NodeId = NodeId(1050);
pub const ID_SWITCH: NodeId = NodeId(1051);
pub const ID_BREADCRUMB: NodeId = NodeId(1060);
pub const ID_STEPPER: NodeId = NodeId(1070);
pub const ID_STEP_PREV: NodeId = NodeId(1078);
pub const ID_STEP_NEXT: NodeId = NodeId(1079);
pub const ID_CAROUSEL: NodeId = NodeId(1080);

// Group 2: Selection & Typeahead (2000..2199)
pub const ID_LISTBOX: NodeId = NodeId(2000);
pub const ID_SELECT_TRIG: NodeId = NodeId(2010);
pub const ID_SELECT_POP: NodeId = NodeId(2011);
pub const ID_COMBO_INPUT: NodeId = NodeId(2020);
pub const ID_COMBO_LIST: NodeId = NodeId(2021);
pub const ID_DROPDOWN_TRIG: NodeId = NodeId(2030);
pub const ID_DROPDOWN_MENU: NodeId = NodeId(2031);
pub const ID_CMD_OPEN_BTN: NodeId = NodeId(2040);
pub const ID_CMD_PALETTE: NodeId = NodeId(2041);
pub const ID_CMD_BACKDROP: NodeId = NodeId(2042);
pub const ID_CMD_INPUT: NodeId = NodeId(2043);

// Group 3: Overlays & FocusTrap (3000..3199)
pub const ID_DLG_OPEN: NodeId = NodeId(3001);
pub const ID_DLG: NodeId = NodeId(3002);
pub const ID_DLG_BACKDROP: NodeId = NodeId(3003);
pub const ID_DLG_CANCEL: NodeId = NodeId(3004);
pub const ID_DLG_CONFIRM: NodeId = NodeId(3005);

pub const ID_ADLG_OPEN: NodeId = NodeId(3011);
pub const ID_ADLG: NodeId = NodeId(3012);
pub const ID_ADLG_CANCEL: NodeId = NodeId(3013);
pub const ID_ADLG_CONFIRM: NodeId = NodeId(3014);

pub const ID_SHEET_OPEN: NodeId = NodeId(3021);
pub const ID_SHEET: NodeId = NodeId(3022);
pub const ID_SHEET_CLOSE: NodeId = NodeId(3024);

pub const ID_POP_TRIG: NodeId = NodeId(3031);
pub const ID_POP_CONTENT: NodeId = NodeId(3032);
pub const ID_POP_ACTION: NodeId = NodeId(3033);

pub const ID_ACCORDION: NodeId = NodeId(3040);
pub const ID_COLLAPSE_TRIG: NodeId = NodeId(3050);
pub const ID_COLLAPSE_BODY: NodeId = NodeId(3051);

// Group 4: Hover & SafePolygon (4000..4199)
pub const ID_TIP1_TRIG: NodeId = NodeId(4001);
pub const ID_TIP1_BODY: NodeId = NodeId(4002);
pub const ID_TIP2_TRIG: NodeId = NodeId(4003);
pub const ID_TIP2_BODY: NodeId = NodeId(4004);
pub const ID_HC_TRIG: NodeId = NodeId(4010);
pub const ID_HC_CARD: NodeId = NodeId(4011);
pub const ID_NAVMENU: NodeId = NodeId(4020);
pub const ID_NAVMENU_VP: NodeId = NodeId(4021);
pub const ID_MENUBAR: NodeId = NodeId(4030);
pub const ID_CTX_AREA: NodeId = NodeId(4050);
pub const ID_CTX_MENU: NodeId = NodeId(4051);

// Group 5: Inputs & Text (5000..5199)
pub const ID_TEXT_INPUT: NodeId = NodeId(5001);
pub const ID_TEXT_AREA: NodeId = NodeId(5002);
pub const ID_PASS_INPUT: NodeId = NodeId(5010);
pub const ID_PASS_REVEAL: NodeId = NodeId(5011);
pub const ID_EDITABLE: NodeId = NodeId(5020);
pub const ID_TAGS_GROUP: NodeId = NodeId(5030);
pub const ID_TAGS_INPUT: NodeId = NodeId(5031);
pub const ID_OTP_GROUP: NodeId = NodeId(5040);
pub const ID_CODE_EDITOR: NodeId = NodeId(5050);
pub const ID_CODE_ADD_CURSOR: NodeId = NodeId(5051);
pub const ID_CODE_INSERT_MUT: NodeId = NodeId(5052);
pub const ID_CODE_UNDO: NodeId = NodeId(5053);
pub const ID_CODE_JUMP_50K: NodeId = NodeId(5054);

// Group 6: Drag, Spin & Color (6000..6199)
pub const ID_SLIDER: NodeId = NodeId(6001);
pub const ID_RSLIDER_LO: NodeId = NodeId(6002);
pub const ID_RSLIDER_HI: NodeId = NodeId(6003);
pub const ID_NUM_INPUT: NodeId = NodeId(6010);
pub const ID_NUM_DEC: NodeId = NodeId(6011);
pub const ID_NUM_INC: NodeId = NodeId(6012);
pub const ID_TIME_FIELD: NodeId = NodeId(6020);
pub const ID_RATING: NodeId = NodeId(6030);
pub const ID_RESIZABLE: NodeId = NodeId(6040);
pub const ID_COLOR_GRP: NodeId = NodeId(6050);
pub const ID_COLOR_AREA: NodeId = NodeId(6051);
pub const ID_COLOR_HUE: NodeId = NodeId(6052);
pub const ID_COLOR_ALPHA: NodeId = NodeId(6053);

// Group 7: Grid & Calendar (7000..7199)
pub const ID_CALENDAR: NodeId = NodeId(7000);
pub const ID_DP_TRIG: NodeId = NodeId(7010);
pub const ID_DP_POP: NodeId = NodeId(7011);
pub const ID_DP_CAL: NodeId = NodeId(7012);
pub const ID_DRP_TRIG: NodeId = NodeId(7020);
pub const ID_DRP_POP: NodeId = NodeId(7021);
pub const ID_GRID: NodeId = NodeId(7100);
pub const ID_GRID_SCROLL: NodeId = NodeId(7101);

// Group 8: DnD & Files (8000..8199)
pub const ID_SORTABLE: NodeId = NodeId(8000);
pub const ID_KANBAN: NodeId = NodeId(8020);
pub const ID_KANBAN_MOVE_BTN: NodeId = NodeId(8035);
pub const ID_DROP_ZONE: NodeId = NodeId(8040);
pub const ID_DROP_TRIG: NodeId = NodeId(8041);
pub const ID_DROP_SIM_GOOD: NodeId = NodeId(8042);
pub const ID_DROP_SIM_BAD: NodeId = NodeId(8043);

// Group 9: Scroll, Tree, Animation & Agent (9000..9199)
pub const ID_SCROLL_VIEW: NodeId = NodeId(9001);
pub const ID_SCROLL_BAR: NodeId = NodeId(9002);
pub const ID_TREE: NodeId = NodeId(9010);
pub const ID_PAGINATION: NodeId = NodeId(9020);
pub const ID_PAG_PREV: NodeId = NodeId(9021);
pub const ID_PAG_NEXT: NodeId = NodeId(9022);
pub const ID_PROGRESS: NodeId = NodeId(9030);
pub const ID_PROGRESS_STEP: NodeId = NodeId(9031);
pub const ID_METER: NodeId = NodeId(9032);
pub const ID_TOAST_ADD: NodeId = NodeId(9040);
pub const ID_ANIM_TRIGGER: NodeId = NodeId(9050);
pub const ID_ANIM_SPRING_TOGGLE: NodeId = NodeId(9051);
pub const ID_GUARD_SECRET: NodeId = NodeId(9060);
pub const ID_GUARD_CONFIRM: NodeId = NodeId(9061);
pub const ID_GUARD_OFFLIMITS: NodeId = NodeId(9062);

// Timers
pub const TIMER_HOT_RELOAD: TimerId = TimerId(1);
pub const TIMER_CAROUSEL: TimerId = TimerId(10);
pub const TIMER_LISTBOX: TimerId = TimerId(11);
pub const TIMER_SELECT: TimerId = TimerId(12);
pub const TIMER_DROPDOWN: TimerId = TimerId(13);
pub const TIMER_CMD: TimerId = TimerId(14);
pub const TIMER_TIP1: TimerId = TimerId(15);
pub const TIMER_TIP2: TimerId = TimerId(16);
pub const TIMER_HC: TimerId = TimerId(17);
pub const TIMER_NAV: TimerId = TimerId(18);
pub const TIMER_TREE: TimerId = TimerId(19);
pub const TIMER_ANIM: TimerId = TimerId(20);

/// Palette lấy trực tiếp từ `StyleSheet` của user (0 màu cứng trong lõi!).
#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub surface: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub fg: Color,
    pub fg_muted: Color,
    pub accent: Color,
    pub success: Color,
    pub ring: Color,
    pub btn_style: Style,
    pub switch_style: Style,
    pub input_style: Style,
    pub card_style: Style,
    pub dialog_style: Style,
}

impl ThemePalette {
    pub fn from_sheet(sheet: &StyleSheet) -> Self {
        Self {
            surface: sheet
                .color("surface")
                .unwrap_or(Color::from_rgb8(17, 24, 39)),
            surface_hover: sheet
                .color("surface_hover")
                .unwrap_or(Color::from_rgb8(31, 41, 55)),
            border: sheet
                .color("border")
                .unwrap_or(Color::from_rgb8(51, 65, 85)),
            fg: sheet.color("fg").unwrap_or(Color::from_rgb8(248, 250, 252)),
            fg_muted: sheet
                .color("fg_muted")
                .unwrap_or(Color::from_rgb8(148, 163, 184)),
            accent: sheet
                .color("accent")
                .unwrap_or(Color::from_rgb8(59, 130, 246)),
            success: sheet
                .color("success")
                .unwrap_or(Color::from_rgb8(16, 185, 129)),
            ring: sheet
                .color("ring")
                .unwrap_or(Color::from_rgb8(56, 189, 248)),
            btn_style: sheet.style("button"),
            switch_style: sheet.style("switch"),
            input_style: sheet.style("input"),
            card_style: sheet.style("card"),
            dialog_style: sheet.style("dialog"),
        }
    }
}

pub struct DemoStage {
    pub avatar: ImageData,
    pub sparkle: ImageData,

    // Group 1
    pub button: Button,
    pub button_clicks: usize,
    pub toggle_btn: ToggleButton,
    pub toggle_group: ToggleGroup,
    pub toolbar: Toolbar,
    pub toolbar_last: &'static str,
    pub tabs: Tabs,
    pub radio_group: RadioGroup,
    pub checkbox: Checkbox,
    pub switch: Switch,
    pub breadcrumb: Breadcrumb,
    pub breadcrumb_current: String,
    pub stepper: Stepper,
    pub carousel: Carousel,

    // Group 2
    pub listbox: Listbox,
    pub select: Select,
    pub combobox: Combobox,
    pub dropdown: Dropdown,
    pub dropdown_last: String,
    pub command: CommandPalette,
    pub command_last: String,

    // Group 3
    pub dialog: Dialog,
    pub dialog_status: String,
    pub alert_dialog: AlertDialog,
    pub alert_status: String,
    pub sheet: Sheet,
    pub popover: Popover,
    pub accordion: Accordion,
    pub collapsible: Collapsible,

    // Group 4
    pub skip_delay: SkipDelayGroup,
    pub tooltip1: Tooltip,
    pub tooltip2: Tooltip,
    pub hover_card: HoverCard,
    pub nav_menu: NavigationMenu,
    pub menu_bar: MenuBar,
    pub context_menu: ContextMenu,
    pub menu_last: String,

    // Group 5
    pub text_input: TextInput,
    pub text_area: TextArea,
    pub code_editor: CodeEditor,
    pub password: PasswordInput,
    pub editable: Editable,
    pub tags_input: TagsInput,
    pub otp_input: OtpInput,

    // Group 6
    pub slider: Slider,
    pub range_slider: RangeSlider,
    pub number_input: NumberInput,
    pub time_field: TimeField,
    pub rating: RatingGroup,
    pub resizable: Resizable,
    pub color_picker: ColorPicker,

    // Group 7
    pub calendar: Calendar,
    pub date_picker: DatePicker,
    pub date_range: DateRangePicker,
    pub data_grid: DataGrid,

    // Group 8
    pub sortable: SortableList,
    pub kanban: KanbanBoard,
    pub drop_zone: FileDropZone,

    // Group 9
    pub scroll_area: ScrollArea,
    pub tree: Tree,
    pub pagination: Pagination,
    pub progress: Progress,
    pub meter: Meter,
    pub toasts: ToastQueue,
    pub next_toast_id: u64,
    pub tween: Tween,
    pub spring: Spring,
    pub spring_open: bool,
    pub guard_secret: PasswordInput,
    pub guard_confirm_clicks: usize,

    // Cached interactive rects for geometry-dependent behaviors (drag/hover/safe-polygon)
    pub slider_rect: Rect,
    pub rslider_rect: Rect,
    pub rating_rect: Rect,
    pub color_area_rect: Rect,
    pub color_hue_rect: Rect,
    pub color_alpha_rect: Rect,
    pub hc_trig_rect: Rect,
    pub hc_card_rect: Rect,
    pub nav_vp_rect: Rect,
    pub ctx_zone_rect: Rect,
    pub grid_rect: Rect,
    pub sheet_rect: Rect,
    pub last_now: Timestamp,
}

impl DemoStage {
    pub fn new() -> Self {
        let platform = if cfg!(target_os = "macos") {
            PlatformProfile::MacOs
        } else {
            PlatformProfile::WindowsLinux
        };

        let avatar = make_avatar_image();
        let sparkle = make_sparkle_icon();

        let toggle_group = ToggleGroup::new(
            ID_TOGGLE_GRP,
            [
                ToggleGroupItem {
                    id: NodeId(1011),
                    label: "Bold".into(),
                    disabled: false,
                },
                ToggleGroupItem {
                    id: NodeId(1012),
                    label: "Italic".into(),
                    disabled: false,
                },
                ToggleGroupItem {
                    id: NodeId(1013),
                    label: "Underline".into(),
                    disabled: false,
                },
            ],
            SelectionMode::Multiple,
            Orientation::Horizontal,
        );

        let toolbar = Toolbar::horizontal([NodeId(1021), NodeId(1022), NodeId(1023), NodeId(1024)]);
        let tabs = Tabs::horizontal(
            [NodeId(1031), NodeId(1032), NodeId(1033)],
            TabsActivationMode::Automatic,
        );
        let radio_group = RadioGroup::new(
            vec![
                FocusItem::enabled(NodeId(1041)),
                FocusItem::enabled(NodeId(1042)),
                FocusItem::disabled(NodeId(1043)),
            ],
            Orientation::Vertical,
            Some(NodeId(1041)),
        );
        let breadcrumb = Breadcrumb::new(
            ID_BREADCRUMB,
            [
                BreadcrumbItem {
                    id: NodeId(1061),
                    label: "Workspace".into(),
                    disabled: false,
                },
                BreadcrumbItem {
                    id: NodeId(1062),
                    label: "Crates".into(),
                    disabled: false,
                },
                BreadcrumbItem {
                    id: NodeId(1063),
                    label: "uicraft-primitives".into(),
                    disabled: false,
                },
            ],
        );
        let stepper = Stepper::new(
            ID_STEPPER,
            vec![
                StepItem::new(NodeId(1071), "1. Chọn Behavior"),
                StepItem::new(NodeId(1072), "2. Lắp Primitive"),
                StepItem::new(NodeId(1073), "3. Sáng tạo UI"),
            ],
            Orientation::Horizontal,
        )
        .with_linear(true);
        let carousel = Carousel::new(
            ID_CAROUSEL,
            NodeId(1081),
            NodeId(1082),
            NodeId(1083),
            NodeId(1084),
            vec![NodeId(1085), NodeId(1086), NodeId(1087)],
        )
        .with_loop(true)
        .with_autoplay(TIMER_CAROUSEL, 3500);

        let listbox = Listbox::new(
            [
                ListboxItem {
                    id: NodeId(2001),
                    label: "Rust Native GPU".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(2002),
                    label: "Taffy Flexbox/Grid".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(2003),
                    label: "AccessKit Screen Reader".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(2004),
                    label: "WAI-ARIA 1.2 Linter".into(),
                    disabled: false,
                },
            ],
            SelectionMode::Multiple,
            TIMER_LISTBOX,
        );

        let select = Select::new(
            ID_SELECT_TRIG,
            ID_SELECT_POP,
            [
                SelectOption {
                    id: NodeId(2012),
                    value: "gpu".into(),
                    label: "GPU wgpu 30 (RADV/Metal/DX12)".into(),
                    disabled: false,
                },
                SelectOption {
                    id: NodeId(2013),
                    value: "cpu".into(),
                    label: "CPU tiny-skia (Partial Damage)".into(),
                    disabled: false,
                },
                SelectOption {
                    id: NodeId(2014),
                    value: "auto".into(),
                    label: "Auto (GPU + CPU Fallback)".into(),
                    disabled: false,
                },
            ],
            Some(NodeId(2014)),
            TIMER_SELECT,
        );

        let combobox = Combobox::new_multi(
            ID_COMBO_INPUT,
            ID_COMBO_LIST,
            vec![
                ComboboxItem {
                    id: NodeId(2022),
                    label: "RovingFocus".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(2023),
                    label: "SafePolygon".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(2024),
                    label: "FocusVisible".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(2025),
                    label: "CrossContainerDnd".into(),
                    disabled: false,
                },
            ],
        );

        let dropdown = Dropdown::new(
            ID_DROPDOWN_TRIG,
            ID_DROPDOWN_MENU,
            [
                DropdownItem {
                    id: NodeId(2032),
                    label: "Export JSON Snapshot".into(),
                    disabled: false,
                },
                DropdownItem {
                    id: NodeId(2033),
                    label: "Run WAI-ARIA Audit".into(),
                    disabled: false,
                },
                DropdownItem {
                    id: NodeId(2034),
                    label: "Switch Theme (Hot-Reload)".into(),
                    disabled: false,
                },
            ],
            TIMER_DROPDOWN,
        );

        let command = CommandPalette::new(
            ID_CMD_PALETTE,
            ID_CMD_BACKDROP,
            vec![
                CommandItem {
                    id: NodeId(2044),
                    label: "Theme: Minimal Dark (JSON)".into(),
                    keywords: vec!["dark".into(), "json".into()],
                    group: Some("Theme".into()),
                    disabled: false,
                },
                CommandItem {
                    id: NodeId(2045),
                    label: "Theme: Light Editorial (TOML)".into(),
                    keywords: vec!["light".into(), "toml".into()],
                    group: Some("Theme".into()),
                    disabled: false,
                },
                CommandItem {
                    id: NodeId(2046),
                    label: "Theme: High Contrast AAA".into(),
                    keywords: vec!["aaa".into(), "wcag".into()],
                    group: Some("Theme".into()),
                    disabled: false,
                },
            ],
            platform,
            TIMER_CMD,
        );

        let accordion = Accordion::new(
            vec![
                AccordionSection {
                    trigger_id: NodeId(3041),
                    content_id: NodeId(3042),
                    disabled: false,
                },
                AccordionSection {
                    trigger_id: NodeId(3043),
                    content_id: NodeId(3044),
                    disabled: false,
                },
            ],
            AccordionMode::Single { collapsible: true },
            &[NodeId(3041)],
        );

        let nav_menu = NavigationMenu::new(
            ID_NAVMENU,
            ID_NAVMENU_VP,
            TIMER_NAV,
            vec![
                NavMenuItem::new(NodeId(4022), NodeId(4023), "Behaviors (27)"),
                NavMenuItem::new(NodeId(4024), NodeId(4025), "Primitives (51)"),
                NavMenuItem::new(NodeId(4026), NodeId(4027), "Runtime (GPU+CPU)"),
            ],
        );

        let menu_bar = MenuBar::new(
            ID_MENUBAR,
            [
                MenuBarEntry {
                    trigger_id: NodeId(4031),
                    menu_id: NodeId(4032),
                    label: "File".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action(NodeId(4033), "New Workspace"),
                        MenuItem::checkbox(NodeId(4034), "Hot-Reload Styles", true),
                        MenuItem::submenu(
                            NodeId(4035),
                            NodeId(4036),
                            "Export As",
                            [
                                MenuItem::radio(NodeId(4037), "JSON Tokens", 1, true),
                                MenuItem::radio(NodeId(4038), "TOML Tokens", 1, false),
                            ],
                        ),
                    ],
                },
                MenuBarEntry {
                    trigger_id: NodeId(4039),
                    menu_id: NodeId(4040),
                    label: "View".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action(NodeId(4041), "Toggle Inspector"),
                        MenuItem::action(NodeId(4042), "Reset Zoom"),
                    ],
                },
            ],
        );

        let context_menu = ContextMenu::new(
            ID_CTX_MENU,
            [
                MenuItem::action(NodeId(4052), "Inspect SemanticsNode"),
                MenuItem::action(NodeId(4053), "Copy Agent Ref"),
                MenuItem::action(NodeId(4054), "Audit WAI-ARIA"),
            ],
        );

        let data_grid = DataGrid::new(
            ID_GRID,
            ID_GRID_SCROLL,
            vec![
                DataGridColumn::new(NodeId(7102), "ID", 70.0),
                DataGridColumn::new(NodeId(7103), "Component", 180.0),
                DataGridColumn::new(NodeId(7104), "Layer", 110.0),
                DataGridColumn::new(NodeId(7105), "Status", 110.0),
            ],
            100_000,
            28.0,
            Size {
                width: 490.0,
                height: 210.0,
            },
            SelectionMode::Multiple,
        );

        let sortable = SortableList::new(
            ID_SORTABLE,
            vec![
                SortableItem::new(NodeId(8001), "1. uicraft-behaviors (0 deps)"),
                SortableItem::new(NodeId(8002), "2. uicraft-primitives (51 parts)"),
                SortableItem::new(NodeId(8003), "3. uicraft-runtime (GPU + CPU)"),
                SortableItem::new(NodeId(8004), "4. uicraft-agent (MCP + CLI)"),
            ],
        );

        let kanban = KanbanBoard::new(
            ID_KANBAN,
            vec![
                KanbanColumn::new(
                    ContainerId(1),
                    NodeId(8021),
                    "Todo",
                    vec![
                        KanbanCard::new(NodeId(8024), "SDF Blur Shader"),
                        KanbanCard::new(NodeId(8025), "Auto BoxStyle Tween"),
                    ],
                ),
                KanbanColumn::new(
                    ContainerId(2),
                    NodeId(8022),
                    "Doing",
                    vec![KanbanCard::new(NodeId(8026), "Unified Studio Demo")],
                ),
                KanbanColumn::new(
                    ContainerId(3),
                    NodeId(8023),
                    "Done",
                    vec![KanbanCard::new(NodeId(8027), "51 Headless Primitives")],
                ),
            ],
        );

        let tree = Tree::new(
            vec![
                TreeNodeData {
                    id: NodeId(9011),
                    parent: None,
                    label: "crates/".into(),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(9012),
                    parent: Some(NodeId(9011)),
                    label: "uicraft-behaviors/ (27 modules)".into(),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(9013),
                    parent: Some(NodeId(9011)),
                    label: "uicraft-primitives/ (51 primitives)".into(),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(9014),
                    parent: Some(NodeId(9011)),
                    label: "uicraft-runtime/ (GPU + CPU)".into(),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(9015),
                    parent: None,
                    label: "docs/SKILL.md (< 1k tokens)".into(),
                    disabled: false,
                },
            ],
            [NodeId(9011)],
            true,
            TIMER_TREE,
        );

        let mut big_code = String::with_capacity(4_800_000);
        for i in 0..100_000usize {
            if i > 0 {
                big_code.push('\n');
            }
            match i {
                0 => big_code.push_str("// Native Rust UI — B-Tree Rope 100,000 dòng (0 deps!) 🇻🇳"),
                1 => big_code.push_str("pub fn render_frame(scene: &mut Scene, lines: usize) {"),
                2 => big_code.push_str("    let alpha = \"RichText + Color Emoji 🚀\";"),
                3 => big_code.push_str("    let beta = \"Multi-Cursor + Exact Pixel Damage\";"),
                4 => big_code.push_str("    println!(\"Rendered {} lines\", lines);"),
                5 => big_code.push('}'),
                _ => {
                    use std::fmt::Write;
                    let _ = write!(
                        big_code,
                        "let item_{i:06}: u64 = {i}; // Virtual O(1) viewport row #{i}"
                    );
                }
            }
        }
        let mut code_editor = CodeEditor::new(
            ID_CODE_EDITOR,
            &big_code,
            platform,
            Size {
                width: 490.0,
                height: 150.0,
            },
            20.0,
        );
        let c0 = code_editor.rope().line_to_byte(2) + 8;
        code_editor.set_primary_cursor(c0, false);

        let mut password = PasswordInput::new(ID_PASS_INPUT, ID_PASS_REVEAL, platform);
        let _ = password.handle_event(
            &InputEvent::SemanticAction {
                target: ID_PASS_INPUT,
                action: SemanticAction::SetText("s3cr3t-token".into()),
            },
            Timestamp(0),
        );

        let mut guard_secret = PasswordInput::new(ID_GUARD_SECRET, NodeId(9063), platform);
        let _ = guard_secret.handle_event(
            &InputEvent::SemanticAction {
                target: ID_GUARD_SECRET,
                action: SemanticAction::SetText("sk-live-agent-redacted".into()),
            },
            Timestamp(0),
        );

        Self {
            avatar,
            sparkle,
            button: Button::new(ID_BTN_PRIMARY),
            button_clicks: 0,
            toggle_btn: ToggleButton::new(ID_TOGGLE_BTN, false),
            toggle_group,
            toolbar,
            toolbar_last: "Chưa bấm nút nào",
            tabs,
            radio_group,
            checkbox: Checkbox::new(ID_CHECKBOX, CheckedState::Indeterminate),
            switch: Switch::new(ID_SWITCH, true),
            breadcrumb,
            breadcrumb_current: "uicraft-primitives".into(),
            stepper,
            carousel,
            listbox,
            select,
            combobox,
            dropdown,
            dropdown_last: "Chưa chọn".into(),
            command,
            command_last: "Nhấn Ctrl+K hoặc bấm nút".into(),
            dialog: Dialog::new(ID_DLG, ID_DLG_BACKDROP, ID_DLG_CANCEL, ID_DLG_CONFIRM),
            dialog_status: "Đang đóng".into(),
            alert_dialog: AlertDialog::new(ID_ADLG, ID_ADLG_CANCEL, ID_ADLG_CONFIRM),
            alert_status: "Đang đóng".into(),
            sheet: Sheet::new(
                ID_SHEET,
                SheetSide::Right,
                [FocusItem::enabled(ID_SHEET_CLOSE)],
            ),
            popover: Popover::new(ID_POP_TRIG, ID_POP_CONTENT, [ID_POP_ACTION]),
            accordion,
            collapsible: Collapsible::new(ID_COLLAPSE_TRIG, ID_COLLAPSE_BODY, true),
            skip_delay: SkipDelayGroup::new(400),
            tooltip1: Tooltip::new(ID_TIP1_TRIG, ID_TIP1_BODY, TIMER_TIP1, 250, 100),
            tooltip2: Tooltip::new(ID_TIP2_TRIG, ID_TIP2_BODY, TIMER_TIP2, 250, 100),
            hover_card: HoverCard::new(ID_HC_TRIG, ID_HC_CARD, TIMER_HC).with_delays(150, 150),
            nav_menu,
            menu_bar,
            context_menu,
            menu_last: "Chưa chọn lệnh menu".into(),
            text_input: TextInput::single_line(ID_TEXT_INPUT, "Native Rust UI Lab", platform),
            text_area: TextArea::multiline(
                ID_TEXT_AREA,
                "Dòng 1: Hỗ trợ IME & Undo/Redo\nDòng 2: Sans-I/O 0 deps",
                platform,
            ),
            code_editor,
            password,
            editable: Editable::new(ID_EDITABLE, "Bấm vào đây để sửa tại chỗ", platform),
            tags_input: TagsInput::new(ID_TAGS_GROUP, ID_TAGS_INPUT, 5032)
                .with_initial_tags(["rust", "reka-ui", "wgpu"])
                .with_max_tags(8),
            otp_input: OtpInput::new(
                ID_OTP_GROUP,
                vec![
                    NodeId(5041),
                    NodeId(5042),
                    NodeId(5043),
                    NodeId(5044),
                    NodeId(5045),
                    NodeId(5046),
                ],
                true,
            ),
            slider: Slider::new(ID_SLIDER, 0.0, 100.0, 5.0, 65.0),
            range_slider: RangeSlider::new(
                ID_RSLIDER_LO,
                ID_RSLIDER_HI,
                0.0,
                100.0,
                5.0,
                25.0,
                75.0,
            )
            .with_min_gap(10.0),
            number_input: NumberInput::new(
                ID_NUM_INPUT,
                ID_NUM_DEC,
                ID_NUM_INC,
                0.0,
                100.0,
                5.0,
                40.0,
            ),
            time_field: TimeField::new(ID_TIME_FIELD, TimeValue::new(14, 30, 0))
                .with_hour_cycle(HourCycle::H24)
                .with_seconds(true),
            rating: RatingGroup::new(ID_RATING, 5, 4.5).with_allow_half(true),
            resizable: Resizable::new(
                ID_RESIZABLE,
                Orientation::Horizontal,
                120.0,
                360.0,
                220.0,
                15.0,
            ),
            color_picker: ColorPicker::new(
                ID_COLOR_AREA,
                ID_COLOR_HUE,
                ID_COLOR_ALPHA,
                HsvColor::new(217.0, 0.78, 0.96, 1.0),
            ),
            calendar: Calendar::new(
                CalendarDate::new(2026, 11, 25),
                CalendarSelectionMode::Single,
            ),
            date_picker: DatePicker::new(ID_DP_TRIG, ID_DP_POP, CalendarDate::new(2026, 11, 25)),
            date_range: DateRangePicker::new(
                ID_DRP_TRIG,
                ID_DRP_POP,
                CalendarDate::new(2026, 11, 25),
            ),
            data_grid,
            sortable,
            kanban,
            drop_zone: FileDropZone::new(ID_DROP_ZONE, ID_DROP_TRIG, 8050)
                .with_accept_extensions(["png", "jpg", "json", "toml"])
                .with_max_file_size(2_000_000)
                .with_max_files(4),
            scroll_area: ScrollArea::new(
                ID_SCROLL_VIEW,
                ID_SCROLL_BAR,
                Size {
                    width: 480.0,
                    height: 210.0,
                },
                Size {
                    width: 480.0,
                    height: 200.0 * 28.0,
                },
            ),
            tree,
            pagination: Pagination::new(ID_PAGINATION, ID_PAG_PREV, ID_PAG_NEXT, 9023, 50, 1),
            progress: Progress::determinate(ID_PROGRESS, 0.0, 100.0, 62.0),
            meter: Meter::new(ID_METER, 0.0, 100.0, 74.0).with_thresholds(
                Some(30.0),
                Some(70.0),
                Some(90.0),
            ),
            toasts: ToastQueue::new(3),
            next_toast_id: 9042,
            tween: Tween::new(0.0, 1.0, Timestamp(0), 600, Easing::EaseOut),
            spring: Spring::new(0.0, SpringConfig::snappy(), Timestamp(0)),
            spring_open: false,
            guard_secret,
            guard_confirm_clicks: 0,
            slider_rect: Rect::default(),
            rslider_rect: Rect::default(),
            rating_rect: Rect::default(),
            color_area_rect: Rect::default(),
            color_hue_rect: Rect::default(),
            color_alpha_rect: Rect::default(),
            hc_trig_rect: Rect::default(),
            hc_card_rect: Rect::default(),
            nav_vp_rect: Rect::default(),
            ctx_zone_rect: Rect::default(),
            grid_rect: Rect::default(),
            sheet_rect: Rect::default(),
            last_now: Timestamp(0),
        }
    }
}

fn make_avatar_image() -> ImageData {
    let size = 36u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let r = (45 + (x * 185) / size) as u8;
            let g = (100 + (y * 135) / size) as u8;
            let b = 240u8;
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    ImageData::from_rgba8(size, size, rgba).expect("avatar")
}

fn make_sparkle_icon() -> ImageData {
    let size = 18u32;
    let mid = size / 2;
    let mut alpha = vec![0u8; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x.abs_diff(mid);
            let dy = y.abs_diff(mid);
            if dx + dy <= 5 || (dx <= 1 && dy <= 7) || (dy <= 1 && dx <= 7) {
                alpha[(y * size + x) as usize] = 255;
            }
        }
    }
    ImageData::from_alpha_mask(size, size, &alpha).expect("sparkle")
}
