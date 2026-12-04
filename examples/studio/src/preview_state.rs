//! State cho **Registry Gallery** — mỗi primitive khởi tạo 1 lần rồi tái dùng cho preview.
//! Studio chỉ còn 75 component screen; toàn bộ demo behavior cũ đã được bỏ.

use std::cell::RefCell;
use std::rc::Rc;

use uicraft_behaviors::{
    CaretBlink, NodeId, PlatformProfile, PressBehavior, Rect, Size, SkipDelayGroup, TimerId,
};
use uicraft_components::code_editor::CodeEditorSelection;
use uicraft_components::data_grid::DataGridMetrics;
use uicraft_components::resizable::ResizableMetrics;
use uicraft_components::virtual_list::VirtualListMetrics;
use uicraft_primitives::*;
use uicraft_runtime::Scene;

pub const ID_ROOT: NodeId = NodeId(0);
pub const ID_STAGE_BG: NodeId = NodeId(5);
pub const ID_BTN_PRIMARY: NodeId = NodeId(1001);
pub const ID_BTN_DISABLED: NodeId = NodeId(1003);
pub const ID_TOGGLE_BTN: NodeId = NodeId(1002);
pub const ID_TOGGLE_BTN_DISABLED: NodeId = NodeId(1004);
pub const ID_TOGGLE_GRP: NodeId = NodeId(1010);
pub const TOGGLE_GROUP_IDS: [NodeId; 4] = [NodeId(1011), NodeId(1012), NodeId(1013), NodeId(1014)];
pub const ID_TB: NodeId = NodeId(1020);
pub const TOOLBAR_IDS: [NodeId; 3] = [NodeId(1021), NodeId(1022), NodeId(1023)];
pub const ID_TOOLBAR_SAMPLE: NodeId = NodeId(1024);
pub const ID_TABS: NodeId = NodeId(1030);
pub const TAB_IDS: [NodeId; 3] = [NodeId(1031), NodeId(1032), NodeId(1033)];
pub const ID_TABS_PANEL: NodeId = NodeId(1034);
pub const ID_TABS_CONTENT: NodeId = NodeId(1035);
pub const ID_RG: NodeId = NodeId(1040);
pub const RADIO_IDS: [NodeId; 4] = [NodeId(1041), NodeId(1042), NodeId(1043), NodeId(1044)];
pub const ID_RG_LABEL: NodeId = NodeId(1045);
pub const ID_CHECKBOX: NodeId = NodeId(1050);
pub const ID_SWITCH: NodeId = NodeId(1051);
pub const ID_CHECKBOX_AUTO_SAVE: NodeId = NodeId(1052);
pub const ID_CHECKBOX_FORMAT: NodeId = NodeId(1053);
pub const ID_CHECKBOX_DISABLED: NodeId = NodeId(1054);
pub const ID_BREADCRUMB: NodeId = NodeId(1060);
pub const BREADCRUMB_PAGES: [NodeId; 3] = [NodeId(1061), NodeId(1062), NodeId(1063)];
pub const BREADCRUMB_SEPARATORS: [NodeId; 2] = [NodeId(1064), NodeId(1065)];
pub const ID_BREADCRUMB_HEADING: NodeId = NodeId(1066);
pub const ID_BREADCRUMB_BODY: NodeId = NodeId(1067);
pub const ID_STEPPER: NodeId = NodeId(1070);
pub const STEPPER_IDS: [NodeId; 3] = [NodeId(1071), NodeId(1072), NodeId(1073)];
pub const ID_STEPPER_STATUS: NodeId = NodeId(1074);
pub const ID_STEPPER_DETAIL: NodeId = NodeId(1075);
pub const ID_STEP_PREV: NodeId = NodeId(1078);
pub const ID_STEP_NEXT: NodeId = NodeId(1079);
pub const ID_CAROUSEL: NodeId = NodeId(1080);
pub const CAROUSEL_IDS: [NodeId; 7] = [
    ID_CAROUSEL,
    NodeId(10801),
    NodeId(10802),
    NodeId(10803),
    NodeId(10804),
    NodeId(10805),
    NodeId(10806),
];
pub const CAROUSEL_DOTS: [NodeId; 3] = [NodeId(10807), NodeId(10808), NodeId(10809)];
pub const ID_CAROUSEL_HEADING: NodeId = NodeId(10810);
pub const CAROUSEL_CONTENT: [NodeId; 4] =
    [NodeId(10811), NodeId(10812), NodeId(10813), NodeId(10814)];
pub const ID_SEGMENTED_GROUP: NodeId = NodeId(1090);
pub const SEGMENT_IDS: [NodeId; 4] = [NodeId(1091), NodeId(1092), NodeId(1093), NodeId(1094)];
pub const ID_SEGMENTED_LABEL: NodeId = NodeId(1095);
pub const ID_LISTBOX: NodeId = NodeId(2000);
pub const LISTBOX_IDS: [NodeId; 5] = [
    NodeId(2001),
    NodeId(2002),
    NodeId(2003),
    NodeId(2004),
    NodeId(2005),
];
pub const ID_LISTBOX_LABEL: NodeId = NodeId(2006);
pub const ID_LISTBOX_STATUS: NodeId = NodeId(2007);
pub const ID_SELECT_TRIG: NodeId = NodeId(2010);
pub const ID_SELECT_POP: NodeId = NodeId(2011);
pub const SELECT_OPTIONS: [NodeId; 3] = [NodeId(2012), NodeId(2013), NodeId(2014)];
pub const ID_SELECT_LABEL: NodeId = NodeId(2015);
pub const ID_COMBO_INPUT: NodeId = NodeId(2020);
pub const ID_COMBO_LIST: NodeId = NodeId(2021);
pub const COMBO_ITEM_IDS: [NodeId; 5] = [
    NodeId(2022),
    NodeId(2023),
    NodeId(2024),
    NodeId(2025),
    NodeId(2026),
];
pub const ID_COMBO_LABEL: NodeId = NodeId(2027);
pub const ID_COMBO_STATUS: NodeId = NodeId(2028);
pub const COMBO_TAG_IDS: [NodeId; 5] = [
    NodeId(61_000),
    NodeId(61_001),
    NodeId(61_002),
    NodeId(61_003),
    NodeId(61_004),
];
pub const ID_DROPDOWN_TRIG: NodeId = NodeId(2030);
pub const ID_DROPDOWN_MENU: NodeId = NodeId(2031);
pub const DROPDOWN_ITEM_IDS: [NodeId; 4] = [NodeId(2032), NodeId(2033), NodeId(2034), NodeId(2035)];
pub const ID_DROPDOWN_STATUS: NodeId = NodeId(2036);
pub const ID_CMD_OPEN_BTN: NodeId = NodeId(2040);
pub const ID_CMD_PALETTE: NodeId = NodeId(2041);
pub const ID_CMD_BACKDROP: NodeId = NodeId(2042);
pub const ID_CMD_INPUT: NodeId = NodeId(2043);
pub const ID_CMD_LISTBOX: NodeId = NodeId(2044);
pub const ID_CMD_CLOSE: NodeId = NodeId(2053);
pub const ID_CMD_STATUS: NodeId = NodeId(2054);
pub const ID_CMD_SCROLLBAR: NodeId = NodeId(2055);
pub const CMD_ITEM_IDS: [NodeId; 8] = [
    NodeId(2045),
    NodeId(2046),
    NodeId(2047),
    NodeId(2048),
    NodeId(2049),
    NodeId(2050),
    NodeId(2051),
    NodeId(2052),
];
pub const ID_DLG_OPEN: NodeId = NodeId(3001);
pub const ID_DLG: NodeId = NodeId(3002);
pub const ID_DLG_BACKDROP: NodeId = NodeId(3003);
pub const ID_DLG_CANCEL: NodeId = NodeId(3004);
pub const ID_DLG_CONFIRM: NodeId = NodeId(3005);
pub const ID_DLG_TITLE: NodeId = NodeId(3006);
pub const ID_ADLG_OPEN: NodeId = NodeId(3011);
pub const ID_ADLG: NodeId = NodeId(3012);
pub const ID_ADLG_CANCEL: NodeId = NodeId(3013);
pub const ID_ADLG_CONFIRM: NodeId = NodeId(3014);
pub const ID_ADLG_BACKDROP: NodeId = NodeId(3015);
pub const ID_ADLG_TITLE: NodeId = NodeId(3016);
pub const ID_ADLG_DESCRIPTION: NodeId = NodeId(3017);
pub const ID_ADLG_STATUS: NodeId = NodeId(3018);
pub const ID_SHEET_OPEN: NodeId = NodeId(3021);
pub const ID_SHEET: NodeId = NodeId(3022);
pub const ID_SHEET_BACKDROP: NodeId = NodeId(3023);
pub const ID_SHEET_CLOSE: NodeId = NodeId(3024);
pub const ID_SHEET_SAVE: NodeId = NodeId(3025);
pub const ID_SHEET_TITLE: NodeId = NodeId(3026);
pub const ID_SHEET_DESCRIPTION: NodeId = NodeId(3027);
pub const ID_SHEET_STATUS: NodeId = NodeId(3028);
pub const ID_POP_TRIG: NodeId = NodeId(3031);
pub const ID_POP_CONTENT: NodeId = NodeId(3032);
pub const ID_POP_ACTION: NodeId = NodeId(3033);
pub const ID_POP_CLOSE: NodeId = NodeId(3034);
pub const ID_POP_TITLE: NodeId = NodeId(3035);
pub const ID_POP_DESCRIPTION: NodeId = NodeId(3036);
pub const ID_POP_STATUS: NodeId = NodeId(3037);
pub const ID_ACCORDION: NodeId = NodeId(3040);
pub const ACCORDION_SECTIONS: [(NodeId, NodeId); 2] =
    [(NodeId(3041), NodeId(3042)), (NodeId(3043), NodeId(3044))];
pub const ACCORDION_HEADINGS: [NodeId; 2] = [NodeId(3045), NodeId(3046)];
pub const ACCORDION_CONTROLS: [NodeId; 2] = [NodeId(3047), NodeId(3048)];
pub const ID_COLLAPSE_TRIG: NodeId = NodeId(3050);
pub const ID_COLLAPSE_BODY: NodeId = NodeId(3051);
pub const ID_COLLAPSE_CONTROL: NodeId = NodeId(3052);
pub const ID_TIP1_TRIG: NodeId = NodeId(4001);
pub const ID_TIP1_BODY: NodeId = NodeId(4002);
pub const ID_TIP2_TRIG: NodeId = NodeId(4003);
pub const ID_TIP2_BODY: NodeId = NodeId(4004);
pub const ID_HC_TRIG: NodeId = NodeId(4010);
pub const ID_HC_CARD: NodeId = NodeId(4011);
pub const ID_HC_TITLE: NodeId = NodeId(4012);
pub const ID_HC_DESCRIPTION: NodeId = NodeId(4013);
pub const ID_HC_ACTION: NodeId = NodeId(4014);
pub const ID_HC_STATUS: NodeId = NodeId(4015);
pub const ID_NAVMENU: NodeId = NodeId(4020);
pub const ID_NAVMENU_VP: NodeId = NodeId(4021);
pub const NAVMENU_SECTIONS: [(NodeId, NodeId); 2] =
    [(NodeId(4022), NodeId(4023)), (NodeId(4024), NodeId(4025))];
pub const ID_NAVMENU_HEADING: NodeId = NodeId(4026);
pub const ID_NAVMENU_BODY: NodeId = NodeId(4027);
pub const ID_MENUBAR: NodeId = NodeId(4030);
pub const ID_MENUBAR_STATUS: NodeId = NodeId(4031);
pub const MENUBAR_TRIGGER_IDS: [NodeId; 3] = [NodeId(4032), NodeId(4033), NodeId(4034)];
pub const MENUBAR_MENU_IDS: [NodeId; 3] = [NodeId(4035), NodeId(4036), NodeId(4037)];
pub const ID_MENUBAR_ZOOM_SUBMENU: NodeId = NodeId(4038);
pub const MENUBAR_FILE_ITEM_IDS: [NodeId; 3] = [NodeId(4039), NodeId(4040), NodeId(4041)];
pub const MENUBAR_EDIT_ITEM_IDS: [NodeId; 3] = [NodeId(4042), NodeId(4043), NodeId(4044)];
pub const MENUBAR_VIEW_ITEM_IDS: [NodeId; 2] = [NodeId(4045), NodeId(4046)];
pub const MENUBAR_ZOOM_ITEM_IDS: [NodeId; 3] = [NodeId(4047), NodeId(4048), NodeId(4049)];
pub const ID_CTX_AREA: NodeId = NodeId(4050);
pub const ID_CTX_MENU: NodeId = NodeId(4051);
pub const ID_CTX_SUBMENU: NodeId = NodeId(4052);
pub const ID_CTX_STATUS: NodeId = NodeId(4053);
pub const CTX_ROOT_ITEM_IDS: [NodeId; 4] = [NodeId(4054), NodeId(4055), NodeId(4056), NodeId(4057)];
pub const CTX_SUBMENU_ITEM_IDS: [NodeId; 2] = [NodeId(4058), NodeId(4059)];
pub const ID_TEXT_INPUT: NodeId = NodeId(5001);
pub const ID_TEXT_AREA: NodeId = NodeId(5002);
pub const ID_TEXT_AREA_DISABLED: NodeId = NodeId(5003);
pub const ID_TEXT_AREA_LABEL: NodeId = NodeId(5004);
pub const ID_TEXT_AREA_DISABLED_LABEL: NodeId = NodeId(5005);
pub const ID_PASS_INPUT: NodeId = NodeId(5010);
pub const ID_PASS_REVEAL: NodeId = NodeId(5011);
pub const ID_PASS_INPUT_DISABLED: NodeId = NodeId(5012);
pub const ID_PASS_REVEAL_DISABLED: NodeId = NodeId(5013);
pub const ID_PASS_LABEL: NodeId = NodeId(5014);
pub const ID_PASS_DISABLED_LABEL: NodeId = NodeId(5015);
pub const ID_EDITABLE: NodeId = NodeId(5020);
pub const ID_EDITABLE_LABEL: NodeId = NodeId(5021);
pub const ID_EDITABLE_INSTRUCTIONS: NodeId = NodeId(5022);
pub const ID_TAGS_GROUP: NodeId = NodeId(5030);
pub const ID_TAGS_INPUT: NodeId = NodeId(5031);
pub const ID_TAGS_LABEL: NodeId = NodeId(5032);
pub const ID_TAGS_INSTRUCTIONS: NodeId = NodeId(5033);
pub const ID_TAGS_STATUS: NodeId = NodeId(5034);
const TAG_REMOVE_ID_BASE: u64 = 60_000;
pub const ID_OTP_GROUP: NodeId = NodeId(5040);
pub const OTP_SLOTS: [NodeId; 6] = [
    NodeId(5041),
    NodeId(5042),
    NodeId(5043),
    NodeId(5044),
    NodeId(5045),
    NodeId(5046),
];
pub const ID_OTP_LABEL: NodeId = NodeId(5047);
pub const ID_OTP_INSTRUCTIONS: NodeId = NodeId(5048);
pub const ID_CODE_EDITOR: NodeId = NodeId(5050);
pub const ID_CODE_ADD_CURSOR: NodeId = NodeId(5051);
pub const ID_CODE_INSERT_MUT: NodeId = NodeId(5052);
pub const ID_CODE_UNDO: NodeId = NodeId(5053);
pub const ID_CODE_JUMP_50K: NodeId = NodeId(5054);
pub const ID_PREVIEW_CODE_SCROLLBAR: NodeId = NodeId(5055);
pub const ID_FIELD_GROUP: NodeId = NodeId(5060);
pub const ID_FIELD_LABEL: NodeId = NodeId(5061);
pub const ID_FIELD_INPUT: NodeId = NodeId(5062);
pub const ID_FIELD_DESCRIPTION: NodeId = NodeId(5063);
pub const ID_FIELD_ERROR: NodeId = NodeId(5064);
pub const ID_SLIDER: NodeId = NodeId(6001);
pub const ID_RSLIDER_LO: NodeId = NodeId(6002);
pub const ID_RSLIDER_HI: NodeId = NodeId(6003);
pub const ID_SLIDER_DISABLED: NodeId = NodeId(6004);
pub const ID_SLIDER_LABEL: NodeId = NodeId(6005);
pub const ID_SLIDER_VALUE: NodeId = NodeId(6006);
pub const ID_SLIDER_DISABLED_LABEL: NodeId = NodeId(6007);
pub const ID_SLIDER_DISABLED_VALUE: NodeId = NodeId(6008);
pub const ID_RSLIDER_TRACK: NodeId = NodeId(6009);
pub const ID_RSLIDER_LABEL: NodeId = NodeId(6060);
pub const ID_RSLIDER_VALUE: NodeId = NodeId(6061);
pub const ID_RSLIDER_DISABLED_TRACK: NodeId = NodeId(6062);
pub const ID_RSLIDER_DISABLED_LO: NodeId = NodeId(6063);
pub const ID_RSLIDER_DISABLED_HI: NodeId = NodeId(6064);
pub const ID_RSLIDER_DISABLED_LABEL: NodeId = NodeId(6065);
pub const ID_RSLIDER_DISABLED_VALUE: NodeId = NodeId(6066);
pub const ID_NUM_INPUT: NodeId = NodeId(6010);
pub const ID_NUM_DEC: NodeId = NodeId(6011);
pub const ID_NUM_INC: NodeId = NodeId(6012);
pub const ID_NUM_LABEL: NodeId = NodeId(6013);
pub const ID_NUM_RANGE: NodeId = NodeId(6014);
pub const ID_TIME_FIELD: NodeId = NodeId(6020);
pub const ID_TIME_FIELD_LABEL: NodeId = NodeId(6021);
pub const ID_TIME_FIELD_READOUT: NodeId = NodeId(6022);
pub const TIME_FIELD_SEGMENT_IDS: [NodeId; 4] =
    [NodeId(6023), NodeId(6024), NodeId(6025), NodeId(6026)];
pub const ID_RATING: NodeId = NodeId(6030);
pub const ID_RATING_LABEL: NodeId = NodeId(6031);
pub const ID_RATING_READOUT: NodeId = NodeId(6032);
pub const ID_RESIZABLE: NodeId = NodeId(6040);
pub const ID_RESIZABLE_GROUP: NodeId = NodeId(6041);
pub const ID_RESIZABLE_PRIMARY: NodeId = NodeId(6042);
pub const ID_RESIZABLE_SECONDARY: NodeId = NodeId(6043);
pub const ID_RESIZABLE_LABEL: NodeId = NodeId(6044);
pub const ID_RESIZABLE_STATUS: NodeId = NodeId(6045);
pub const ID_RESIZABLE_TOGGLE_BTN: NodeId = NodeId(6046);
pub const ID_COLOR_GRP: NodeId = NodeId(6050);
pub const ID_COLOR_AREA: NodeId = NodeId(6051);
pub const ID_COLOR_HUE: NodeId = NodeId(6052);
pub const ID_COLOR_ALPHA: NodeId = NodeId(6053);
pub const ID_COLOR_LABEL: NodeId = NodeId(6054);
pub const ID_COLOR_SWATCH: NodeId = NodeId(6055);
pub const ID_COLOR_STATUS: NodeId = NodeId(6056);
pub const ID_CALENDAR: NodeId = NodeId(7000);
pub const ID_CALENDAR_PANEL: NodeId = NodeId(7001);
pub const ID_CALENDAR_HEADING: NodeId = NodeId(7002);
pub const ID_CALENDAR_PREV: NodeId = NodeId(7003);
pub const ID_CALENDAR_NEXT: NodeId = NodeId(7004);
pub const ID_CALENDAR_STATUS: NodeId = NodeId(7005);
pub const ID_CALENDAR_TODAY: NodeId = NodeId(7006);
pub const CALENDAR_WEEKDAY_IDS: [NodeId; 7] = [
    NodeId(7030),
    NodeId(7031),
    NodeId(7032),
    NodeId(7033),
    NodeId(7034),
    NodeId(7035),
    NodeId(7036),
];
pub const ID_DP_TRIG: NodeId = NodeId(7010);
pub const ID_DP_POP: NodeId = NodeId(7011);
pub const ID_DP_CAL: NodeId = NodeId(7012);
pub const ID_DP_LABEL: NodeId = NodeId(7013);
pub const ID_DP_STATUS: NodeId = NodeId(7014);
pub const ID_DP_CAL_PANEL: NodeId = NodeId(7015);
pub const ID_DP_CAL_HEADING: NodeId = NodeId(7016);
pub const ID_DP_CAL_PREV: NodeId = NodeId(7017);
pub const ID_DP_CAL_NEXT: NodeId = NodeId(7018);
pub const ID_DATE_POP_SCROLLBAR: NodeId = NodeId(7019);
pub const DP_WEEKDAY_IDS: [NodeId; 7] = [
    NodeId(7040),
    NodeId(7041),
    NodeId(7042),
    NodeId(7043),
    NodeId(7044),
    NodeId(7045),
    NodeId(7046),
];
pub const ID_DRP_TRIG: NodeId = NodeId(7020);
pub const ID_DRP_POP: NodeId = NodeId(7021);
pub const ID_DRP_CAL: NodeId = NodeId(7022);
pub const ID_DRP_LABEL: NodeId = NodeId(7023);
pub const ID_DRP_STATUS: NodeId = NodeId(7024);
pub const ID_DRP_CAL_PANEL: NodeId = NodeId(7025);
pub const ID_DRP_CAL_HEADING: NodeId = NodeId(7026);
pub const ID_DRP_CAL_PREV: NodeId = NodeId(7027);
pub const ID_DRP_CAL_NEXT: NodeId = NodeId(7028);
pub const ID_DRP_PRESET: NodeId = NodeId(7029);
pub const DRP_WEEKDAY_IDS: [NodeId; 7] = [
    NodeId(7050),
    NodeId(7051),
    NodeId(7052),
    NodeId(7053),
    NodeId(7054),
    NodeId(7055),
    NodeId(7056),
];
pub const ID_GRID: NodeId = NodeId(7100);
pub const ID_GRID_SCROLL: NodeId = NodeId(7101);
pub const ID_GRID_HEADER_ROW: NodeId = NodeId(7102);
pub const ID_GRID_LABEL: NodeId = NodeId(7103);
pub const ID_GRID_STATUS: NodeId = NodeId(7104);
pub const ID_GRID_H_SCROLL: NodeId = NodeId(7105);
pub const GRID_COL_IDS: [NodeId; 4] = [NodeId(7110), NodeId(7111), NodeId(7112), NodeId(7113)];
pub const GRID_RESIZE_IDS: [NodeId; 4] = [NodeId(7120), NodeId(7121), NodeId(7122), NodeId(7123)];
pub const ID_VLIST: NodeId = NodeId(7500);
pub const ID_VLIST_SCROLL: NodeId = NodeId(7501);
pub const ID_VLIST_LABEL: NodeId = NodeId(7502);
pub const ID_VLIST_STATUS: NodeId = NodeId(7503);
pub const ID_VLIST_TOGGLE_HEIGHT: NodeId = NodeId(7504);
pub const ID_SORTABLE: NodeId = NodeId(8000);
pub const SORTABLE_ITEMS: [NodeId; 4] = [NodeId(8001), NodeId(8002), NodeId(8003), NodeId(8004)];
pub const SORTABLE_CONTROLS: [NodeId; 3] = [NodeId(8005), NodeId(8006), NodeId(8007)];
pub const ID_KANBAN: NodeId = NodeId(8020);
pub const KANBAN_COLUMNS: [NodeId; 3] = [NodeId(8021), NodeId(8022), NodeId(8023)];
pub const KANBAN_CARDS: [NodeId; 4] = [NodeId(8024), NodeId(8025), NodeId(8026), NodeId(8027)];
pub const KANBAN_MOVE_BUTTONS: [NodeId; 4] =
    [NodeId(8032), NodeId(8033), NodeId(8034), NodeId(8035)];
pub const ID_KANBAN_STATUS: NodeId = NodeId(8036);
pub const ID_DROP_ZONE: NodeId = NodeId(8040);
pub const ID_DROP_TRIG: NodeId = NodeId(8041);
pub const ID_DROP_HINT: NodeId = NodeId(8042);
pub const ID_DROP_STATUS: NodeId = NodeId(8043);
pub const DROP_FILES_ID_BASE: u64 = 80_000;
pub const ID_SCROLL_VIEW: NodeId = NodeId(9001);
pub const ID_SCROLL_BAR: NodeId = NodeId(9002);
pub const ID_SCROLL_TRACK: NodeId = NodeId(9003);
pub const ID_SCROLL_LABEL: NodeId = NodeId(9004);
pub const ID_SCROLL_STATUS: NodeId = NodeId(9005);
pub const ID_SCROLL_ACTION: NodeId = NodeId(9006);
pub const ID_TREE: NodeId = NodeId(9010);
pub const ID_TREE_LABEL: NodeId = NodeId(9201);
pub const ID_TREE_STATUS: NodeId = NodeId(9202);
pub const TREE_IDS: [NodeId; 9] = [
    NodeId(9210),
    NodeId(9211),
    NodeId(9212),
    NodeId(9213),
    NodeId(9214),
    NodeId(9215),
    NodeId(9216),
    NodeId(9217),
    NodeId(9218),
];
pub const ID_PAGINATION: NodeId = NodeId(9020);
pub const ID_PAG_PREV: NodeId = NodeId(9021);
pub const ID_PAG_NEXT: NodeId = NodeId(9022);
pub const ID_PAG_STATUS: NodeId = NodeId(9023);
pub const PAG_RESULTS: [NodeId; 3] = [NodeId(9024), NodeId(9025), NodeId(9026)];
pub const PAG_ELLIPSES: [NodeId; 2] = [NodeId(9027), NodeId(9028)];
pub const PAG_PAGE_BASE: u64 = 9100;
pub const ID_PROGRESS: NodeId = NodeId(9030);
pub const ID_PROGRESS_RUN: NodeId = NodeId(9031);
pub const ID_PROGRESS_LABEL: NodeId = NodeId(9033);
pub const ID_PROGRESS_STATUS: NodeId = NodeId(9034);
pub const ID_METER: NodeId = NodeId(9032);
pub const ID_METER_LABEL: NodeId = NodeId(9035);
pub const ID_METER_DETAIL: NodeId = NodeId(9036);
pub const ID_TOAST_ADD: NodeId = NodeId(9040);
pub const ID_TOAST_ERROR: NodeId = NodeId(9041);
pub const ID_TOAST_STATUS: NodeId = NodeId(9042);
pub const AVATAR_IDS: [NodeId; 3] = [NodeId(9043), NodeId(9044), NodeId(9045)];
pub const AVATAR_CAPTIONS: [NodeId; 3] = [NodeId(9046), NodeId(9047), NodeId(9048)];
pub const ID_ANIM_TRIGGER: NodeId = NodeId(9050);
pub const ID_ANIM_SPRING_TOGGLE: NodeId = NodeId(9051);
pub const ID_GUARD_SECRET: NodeId = NodeId(9060);
pub const ID_GUARD_CONFIRM: NodeId = NodeId(9061);
pub const ID_GUARD_OFFLIMITS: NodeId = NodeId(9062);
pub const ALERT_CONTROL_IDS: [NodeId; 2] = [NodeId(9068), NodeId(9069)];
pub const ALERT_MESSAGE_IDS: [NodeId; 2] = [NodeId(9070), NodeId(9071)];
pub const ID_TITLEBAR_DRAG: NodeId = NodeId(9076);
pub const TITLEBAR_CONTROL_IDS: [NodeId; 3] = [NodeId(9077), NodeId(9078), NodeId(9079)];
pub const ID_TITLEBAR_RECOVER: NodeId = NodeId(9080);
pub const TITLEBAR_FRAME_IDS: [NodeId; 2] = [NodeId(9081), NodeId(9082)];
pub const ID_SPINNER_ICON: NodeId = NodeId(9083);
pub const ID_SPINNER_STATUS: NodeId = NodeId(9084);
pub const ID_SPINNER_RUN: NodeId = NodeId(9085);
pub const SKELETON_PREVIEW_IDS: [NodeId; 5] = [
    NodeId(9086),
    NodeId(9087),
    NodeId(9088),
    NodeId(9089),
    NodeId(9090),
];
pub const ID_SKELETON_RUN: NodeId = NodeId(9091);
pub const ID_SIDEBAR_PREVIEW_NAV: NodeId = NodeId(9092);
pub const ID_SIDEBAR_PREVIEW_TOGGLE: NodeId = NodeId(9093);
pub const SIDEBAR_PREVIEW_LINKS: [NodeId; 3] = [NodeId(9094), NodeId(9095), NodeId(9096)];
pub const ID_SIDEBAR_PREVIEW_PANEL: NodeId = NodeId(9097);
pub const ID_SIDEBAR_PREVIEW_HEADING: NodeId = NodeId(9098);
pub const ID_SIDEBAR_PREVIEW_BODY: NodeId = NodeId(9099);
pub const ID_STATUS_BAR_ACTION: NodeId = NodeId(9290);
pub const STATUS_BAR_PREVIEW_IDS: [NodeId; 4] =
    [NodeId(9291), NodeId(9292), NodeId(9293), NodeId(9294)];
pub const STATUS_BAR_PREVIEW_SEPARATORS: [NodeId; 2] = [NodeId(9295), NodeId(9296)];
pub const ID_EMPTY_STATE_ACTION: NodeId = NodeId(9299);
pub const EMPTY_STATE_PREVIEW_IDS: [NodeId; 4] =
    [NodeId(9300), NodeId(9301), NodeId(9302), NodeId(9303)];
pub const BUTTON_GROUP_BUTTONS: [NodeId; 3] = [NodeId(9304), NodeId(9305), NodeId(9306)];
pub const BUTTON_GROUP_PREVIEW_IDS: [NodeId; 3] = [NodeId(9307), NodeId(9308), NodeId(9309)];
pub const INPUT_GROUP_FIELD_IDS: [NodeId; 5] = [
    NodeId(9310),
    NodeId(9311),
    NodeId(9312),
    NodeId(9313),
    NodeId(9314),
];
pub const ID_INPUT_GROUP_LABEL: NodeId = INPUT_GROUP_FIELD_IDS[1];
pub const ID_INPUT_GROUP_INPUT: NodeId = INPUT_GROUP_FIELD_IDS[2];
pub const INPUT_GROUP_ADDONS: [NodeId; 2] = [NodeId(9315), NodeId(9316)];
pub const AVATAR_GROUP_MEMBERS: [NodeId; 5] = [
    NodeId(9317),
    NodeId(9318),
    NodeId(9319),
    NodeId(9320),
    NodeId(9321),
];
pub const AVATAR_GROUP_PREVIEW_IDS: [NodeId; 2] = [NodeId(9322), NodeId(9323)];
pub const ID_COPY_BUTTON_ACTION: NodeId = NodeId(9324);
pub const COPY_BUTTON_PREVIEW_IDS: [NodeId; 2] = [NodeId(9325), NodeId(9326)];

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
pub const TIMER_INPUT_CARET: TimerId = TimerId(21);
pub const TIMER_PREVIEW_CODE_CARET: TimerId = TimerId(22);
pub const TIMER_TEXTAREA_CARET: TimerId = TimerId(23);
pub const TIMER_PASS_CARET: TimerId = TimerId(24);
pub const TIMER_NUMBER_CARET: TimerId = TimerId(25);
pub const TIMER_TAGS_CARET: TimerId = TimerId(26);
pub const TIMER_FIELD_CARET: TimerId = TimerId(27);
pub const TIMER_EDITABLE_CARET: TimerId = TimerId(28);
pub const TIMER_SHEET_ANIM: TimerId = TimerId(29);
pub const TIMER_PROGRESS: TimerId = TimerId(30);
pub const TIMER_SPINNER_FRAME: TimerId = TimerId(31);
pub const TIMER_SPINNER_COMPLETE: TimerId = TimerId(32);
pub const TIMER_SKELETON_COMPLETE: TimerId = TimerId(33);
pub const TIMER_INPUT_GROUP_CARET: TimerId = TimerId(34);
pub const TIMER_COPY_FEEDBACK: TimerId = TimerId(35);
pub const TIMER_CMD_INPUT: TimerId = TimerId(36);
pub const TIMER_OTP_CARET: TimerId = TimerId(37);
pub const TIMER_COMBOBOX_CARET: TimerId = TimerId(38);
pub const TIMER_TIME_FIELD_CARET: TimerId = TimerId(39);

pub struct PreviewState {
    pub button: Button,
    pub disabled_button: Button,
    pub toggle: ToggleButton,
    pub disabled_toggle: ToggleButton,
    pub toggle_widths: Option<crate::toggle_usage::TogglePreviewWidths>,
    pub checkboxes: [Checkbox; 4],
    pub checkbox_width: Option<f64>,
    pub switch: Switch,
    pub dialog_trigger: Button,
    pub dialog: Dialog,
    pub alert_dialog_trigger: Button,
    pub alert_dialog: AlertDialog,
    pub alert_dialog_status: crate::alert_dialog_usage::AlertDialogStatus,
    pub sheet_trigger: Button,
    pub sheet: Sheet,
    pub sheet_status: crate::sheet_usage::SheetStatus,
    pub popover: Popover,
    pub popover_action: Button,
    pub popover_close: Button,
    pub popover_alerts_paused: bool,
    pub popover_trigger_size: Option<Size>,
    pub tooltip_triggers: [ToggleButton; 2],
    pub tooltips: [Tooltip; 2],
    pub tooltip_group: SkipDelayGroup,
    pub tooltip_trigger_sizes: Option<[Size; 2]>,
    pub tooltip_sizes: Option<(Size, [Size; 2])>,
    pub hover_card_trigger: Button,
    pub hover_card: HoverCard,
    pub hover_card_action: Button,
    pub hover_card_following: bool,
    pub hover_card_trigger_size: Option<Size>,
    pub tabs: Tabs,
    pub tab_sizes: Option<[Size; 3]>,
    pub segmented: SegmentedControl,
    pub segment_widths: Option<[f64; 4]>,
    pub toolbar: Toolbar,
    pub toolbar_item_widths: Option<[f64; 3]>,
    pub toolbar_text_size: u8,
    pub breadcrumb: Breadcrumb,
    pub breadcrumb_widths: Option<[f64; 3]>,
    pub kbd_metrics: Option<crate::kbd_usage::KbdPreviewMetrics>,
    pub pagination: Pagination,
    pub carousel: Carousel,
    pub toggle_group: ToggleGroup,
    pub toggle_group_widths: Option<[f64; 4]>,
    pub text_input: TextInput,
    pub text_area: TextArea,
    pub disabled_text_area: TextArea,
    /// Chiều cao tự giãn của textarea demo (`field-sizing: content`), đo mỗi khung hình.
    pub textarea_height: Option<f64>,
    /// Handle kéo giãn chiều cao (WCAG 2.5.7); `None` cho tới khung hình đầu tiên.
    pub textarea_resize: Option<Resizable>,
    /// Người dùng đã kéo handle: resize thắng autosize cho tới khi reset (`Escape`).
    pub textarea_resized: bool,
    /// Handle kéo ngang (`ColResize`, WCAG 2.5.7).
    pub textarea_resize_width: Option<Resizable>,
    /// Bề rộng do người dùng kéo (`None` = bề rộng thiết kế mặc định).
    pub textarea_width: Option<f64>,
    /// Rect thực tế của grip (nguồn sự thật cho vùng kéo + cursor, không phụ thuộc hit-test id).
    pub textarea_grip_rect: Option<Rect>,
    /// Chiều cao **toàn bộ nội dung** (không kẹp `max_lines`) để vẽ scrollbar + clamp wheel.
    pub textarea_content_height: Option<f64>,
    /// Scroll offset runtime đang dùng (đồng bộ ngược từ prepare) để vẽ thumb.
    pub textarea_scroll: f64,
    pub password: PasswordInput,
    pub disabled_password: PasswordInput,
    pub number_input: NumberInput,
    pub otp_input: OtpInput,
    pub tags_input: TagsInput,
    pub tag_widths: Vec<(NodeId, f64)>,
    pub email_field: crate::field_usage::EmailField,
    pub combobox: Combobox,
    pub combobox_metrics: Option<crate::combobox_usage::ComboboxMetrics>,
    pub combobox_tag_press: PressBehavior,
    pub select: Select,
    pub select_size: Option<crate::select_usage::SelectSize>,
    pub command_trigger: Button,
    pub command_palette: CommandPalette,
    pub dropdown: Dropdown,
    pub dropdown_last_action: Option<&'static str>,
    pub dropdown_size: Option<crate::dropdown_usage::DropdownSize>,
    pub context_menu: ContextMenu,
    pub context_menu_last_action: Option<&'static str>,
    pub context_menu_widths: Option<crate::context_menu_usage::ContextMenuWidths>,
    pub menubar: MenuBar,
    pub menubar_last_action: Option<&'static str>,
    pub menubar_metrics: Option<crate::menubar_usage::MenubarMetrics>,
    pub date_picker: DatePicker,
    pub date_picker_prev: Button,
    pub date_picker_next: Button,
    pub date_picker_trigger_width: Option<f64>,
    pub date_range: DateRangePicker,
    pub date_range_prev: Button,
    pub date_range_next: Button,
    pub date_range_preset: Button,
    pub date_range_widths: Option<crate::date_range_picker_usage::DateRangeWidths>,
    pub date_popup_view: crate::date_picker_usage::CalendarPopupView,
    pub time_field: TimeField,
    pub editable: Editable,
    pub radio_group: RadioGroup,
    pub radio_width: Option<f64>,
    pub slider: Slider,
    pub disabled_slider: Slider,
    pub slider_width: Option<f64>,
    pub range_slider: RangeSlider,
    pub disabled_range_slider: RangeSlider,
    pub range_slider_measurements: Option<crate::range_slider_usage::RangeSliderMeasurements>,
    pub rating: RatingGroup,
    pub color_picker: ColorPicker,
    pub data_grid: DataGrid,
    pub data_grid_metrics: Option<DataGridMetrics>,
    pub data_grid_scrollbar_dragging: Option<NodeId>,
    pub data_grid_focused: Option<NodeId>,
    pub virtual_list: VirtualList,
    pub virtual_list_toggle_btn: Button,
    pub virtual_list_toggle_width: Option<f64>,
    pub virtual_list_metrics: Option<VirtualListMetrics>,
    pub virtual_list_scrollbar_dragging: bool,
    pub virtual_list_focused: Option<NodeId>,
    pub calendar: Calendar,
    pub calendar_controls: crate::calendar_usage::CalendarControls,
    pub listbox: Listbox,
    pub listbox_width: Option<f64>,
    pub tree: Tree,
    pub tree_width: Option<f64>,
    pub tree_focused: Option<NodeId>,
    pub tree_hovered: Option<NodeId>,
    pub sortable: SortableList,
    pub kanban: KanbanBoard,
    pub drop_zone: FileDropZone,
    pub drop_feedback: crate::file_drop_zone_usage::Feedback,
    pub timeline: crate::timeline_usage::TimelinePreview,
    pub scroll_area: ScrollArea,
    pub scroll_area_action_btn: Button,
    pub scroll_area_action_width: Option<f64>,
    pub scroll_area_focused: Option<NodeId>,
    pub progress: crate::progress_usage::ProgressPreview,
    pub meter: Meter,
    pub avatar: crate::avatar_usage::AvatarPreview,
    pub alert: crate::alert_usage::AlertPreview,
    pub titlebar: crate::titlebar_usage::TitlebarPreview,
    pub spinner: crate::spinner_usage::SpinnerPreview,
    pub skeleton: crate::skeleton_usage::SkeletonPreview,
    pub sidebar_preview: crate::sidebar_usage::SidebarPreview,
    pub status_bar: crate::status_bar_usage::StatusBarPreview,
    pub empty_state: crate::empty_state_usage::EmptyStatePreview,
    pub button_group: crate::button_group_usage::ButtonGroupPreview,
    pub input_group: crate::input_group_usage::WorkspaceAddress,
    pub avatar_group: [Avatar; 5],
    pub copy_button: crate::copy_button_usage::CopyPreview,
    pub accordion: Accordion,
    pub accordion_controls: [Checkbox; 2],
    pub collapsible: Collapsible,
    pub collapsible_control: Checkbox,
    pub nav_menu: NavigationMenu,
    pub nav_menu_widths: Option<[f64; 2]>,
    pub nav_page: NodeId,
    pub resizable: Resizable,
    pub resizable_toggle_btn: Button,
    pub resizable_toggle_width: Option<f64>,
    pub resizable_metrics: Option<ResizableMetrics>,
    pub resizable_focused: Option<NodeId>,
    pub stepper: Stepper,
    pub stepper_prev: Button,
    pub stepper_next: Button,
    pub stepper_widths: Option<crate::stepper_usage::StepperWidths>,
    pub toast_triggers: [Button; 2],
    pub toasts: ToastQueue,
    pub toast_seq: u64,
    pub toast_last_event: String,
    pub toast_trigger_sizes: Option<[Size; 2]>,
    pub code_editor: CodeEditor,
    pub code_editor_selection: CodeEditorSelection,
    pub code_editor_scene: Rc<RefCell<Scene>>,
    pub code_editor_frame: Rect,
    pub code_editor_viewport: Rect,
}

impl PreviewState {
    pub fn new() -> Self {
        let platform = if cfg!(target_os = "macos") {
            PlatformProfile::MacOs
        } else {
            PlatformProfile::WindowsLinux
        };
        let tabs = crate::tabs_usage::create_tabs(TAB_IDS);
        let toolbar = crate::toolbar_usage::create_toolbar(TOOLBAR_IDS);
        let mut toggle_group =
            crate::toggle_group_usage::create_toggle_group(ID_TOGGLE_GRP, TOGGLE_GROUP_IDS);
        let _ = toggle_group.set_focused(None);
        let text_input = TextInput::single_line(ID_TEXT_INPUT, "Native Rust UI Lab", platform)
            .with_blink_timer(TIMER_INPUT_CARET, CaretBlink::DEFAULT_INTERVAL_MS);
        let [text_area, disabled_text_area] = crate::textarea_usage::create_text_areas(
            ID_TEXT_AREA,
            ID_TEXT_AREA_DISABLED,
            platform,
            TIMER_TEXTAREA_CARET,
        );
        let [password, disabled_password] = crate::password_input_usage::create_password_inputs(
            [ID_PASS_INPUT, ID_PASS_REVEAL],
            [ID_PASS_INPUT_DISABLED, ID_PASS_REVEAL_DISABLED],
            platform,
            TIMER_PASS_CARET,
        );
        let otp_input = crate::otp_input_usage::create_otp_input(ID_OTP_GROUP, OTP_SLOTS)
            .with_blink_timer(TIMER_OTP_CARET, CaretBlink::DEFAULT_INTERVAL_MS);
        let tags_input = crate::tags_input_usage::create_tags_input(
            ID_TAGS_GROUP,
            ID_TAGS_INPUT,
            TAG_REMOVE_ID_BASE,
            TIMER_TAGS_CARET,
        );
        let combobox =
            crate::combobox_usage::create_combobox(ID_COMBO_INPUT, ID_COMBO_LIST, COMBO_ITEM_IDS)
                .with_blink_timer(TIMER_COMBOBOX_CARET, CaretBlink::DEFAULT_INTERVAL_MS);
        let select = crate::select_usage::create_select(
            ID_SELECT_TRIG,
            ID_SELECT_POP,
            SELECT_OPTIONS,
            TIMER_SELECT,
        );
        let command_palette = crate::command_usage::create_command_palette(
            [
                ID_CMD_PALETTE,
                ID_CMD_BACKDROP,
                ID_CMD_INPUT,
                ID_CMD_LISTBOX,
            ],
            [ID_CMD_CLOSE, ID_CMD_STATUS, ID_CMD_SCROLLBAR],
            CMD_ITEM_IDS,
            platform,
            TIMER_CMD,
        )
        .with_input_blink_timer(TIMER_CMD_INPUT);
        let dropdown = crate::dropdown_usage::create_dropdown(
            ID_DROPDOWN_TRIG,
            ID_DROPDOWN_MENU,
            DROPDOWN_ITEM_IDS,
            TIMER_DROPDOWN,
        );
        let context_menu = crate::context_menu_usage::create_context_menu(
            ID_CTX_AREA,
            ID_CTX_MENU,
            ID_CTX_SUBMENU,
            CTX_ROOT_ITEM_IDS,
            CTX_SUBMENU_ITEM_IDS,
        );
        let menubar = crate::menubar_usage::create_menubar(
            ID_MENUBAR,
            MENUBAR_TRIGGER_IDS,
            MENUBAR_MENU_IDS,
            ID_MENUBAR_ZOOM_SUBMENU,
            MENUBAR_FILE_ITEM_IDS,
            MENUBAR_EDIT_ITEM_IDS,
            MENUBAR_VIEW_ITEM_IDS,
            MENUBAR_ZOOM_ITEM_IDS,
        );
        let (date_picker, date_picker_prev, date_picker_next) =
            crate::date_picker_usage::create_date_picker(
                ID_DP_TRIG,
                ID_DP_POP,
                uicraft_components::calendar::CalendarIds {
                    panel_id: ID_DP_CAL_PANEL,
                    heading_id: ID_DP_CAL_HEADING,
                    prev_id: ID_DP_CAL_PREV,
                    next_id: ID_DP_CAL_NEXT,
                    grid_id: ID_DP_CAL,
                    weekday_ids: DP_WEEKDAY_IDS,
                },
            );
        let (date_range, date_range_prev, date_range_next, date_range_preset) =
            crate::date_range_picker_usage::create_date_range_picker(
                ID_DRP_TRIG,
                ID_DRP_POP,
                ID_DRP_PRESET,
                uicraft_components::calendar::CalendarIds {
                    panel_id: ID_DRP_CAL_PANEL,
                    heading_id: ID_DRP_CAL_HEADING,
                    prev_id: ID_DRP_CAL_PREV,
                    next_id: ID_DRP_CAL_NEXT,
                    grid_id: ID_DRP_CAL,
                    weekday_ids: DRP_WEEKDAY_IDS,
                },
            );
        let time_field = crate::time_field_usage::create_time_field(ID_TIME_FIELD)
            .with_blink_timer(TIMER_TIME_FIELD_CARET, CaretBlink::DEFAULT_INTERVAL_MS);
        let editable =
            crate::editable_usage::create_editable(ID_EDITABLE, platform, TIMER_EDITABLE_CARET);
        let radio_group = crate::radio_group_usage::create_radio_group(RADIO_IDS);
        let [slider, disabled_slider] =
            crate::slider_usage::create_sliders(ID_SLIDER, ID_SLIDER_DISABLED);
        let [range_slider, disabled_range_slider] = crate::range_slider_usage::create_range_sliders(
            [ID_RSLIDER_TRACK, ID_RSLIDER_LO, ID_RSLIDER_HI],
            [
                ID_RSLIDER_DISABLED_TRACK,
                ID_RSLIDER_DISABLED_LO,
                ID_RSLIDER_DISABLED_HI,
            ],
        );
        let rating = crate::rating_usage::create_rating(ID_RATING);
        let color_picker = crate::color_picker_usage::create_color_picker(
            ID_COLOR_AREA,
            ID_COLOR_HUE,
            ID_COLOR_ALPHA,
        );
        let data_grid = crate::data_grid_usage::create_data_grid(
            ID_GRID,
            ID_GRID_HEADER_ROW,
            GRID_COL_IDS,
            GRID_RESIZE_IDS,
        );
        let (virtual_list, virtual_list_toggle_btn) =
            crate::virtual_list_usage::create_virtual_list(ID_VLIST, ID_VLIST_TOGGLE_HEIGHT);
        let (calendar, calendar_controls) = crate::calendar_usage::create_calendar([
            ID_CALENDAR_PREV,
            ID_CALENDAR_NEXT,
            ID_CALENDAR_TODAY,
        ]);
        let listbox = crate::listbox_usage::create_listbox(LISTBOX_IDS, TIMER_LISTBOX);
        let tree = crate::tree_usage::create_tree(TREE_IDS, TIMER_TREE);
        let sortable = crate::sortable_list_usage::create_sortable_list(
            ID_SORTABLE,
            SORTABLE_ITEMS,
            SORTABLE_CONTROLS,
        );
        let drop_zone = crate::file_drop_zone_usage::create_zone(
            ID_DROP_ZONE,
            ID_DROP_TRIG,
            DROP_FILES_ID_BASE,
        );
        let (scroll_area, scroll_area_action_btn) = crate::scroll_area_usage::create_scroll_area(
            ID_SCROLL_VIEW,
            ID_SCROLL_BAR,
            ID_SCROLL_TRACK,
            ID_SCROLL_ACTION,
        );
        let progress = crate::progress_usage::ProgressPreview::new(
            ID_PROGRESS,
            ID_PROGRESS_RUN,
            TIMER_PROGRESS,
        );
        let meter = crate::meter_usage::create_meter(ID_METER);
        let (accordion, accordion_controls) =
            crate::accordion_usage::create_accordion(ACCORDION_SECTIONS, ACCORDION_CONTROLS);
        let (collapsible, collapsible_control) = crate::collapsible_usage::create_collapsible([
            ID_COLLAPSE_TRIG,
            ID_COLLAPSE_BODY,
            ID_COLLAPSE_CONTROL,
        ]);
        let nav_menu = crate::navigation_menu_usage::create_menu(
            ID_NAVMENU,
            ID_NAVMENU_VP,
            TIMER_NAV,
            NAVMENU_SECTIONS,
        );
        let (resizable, resizable_toggle_btn) = crate::resizable_usage::create_resizable(
            ID_RESIZABLE,
            ID_RESIZABLE_PRIMARY,
            ID_RESIZABLE_TOGGLE_BTN,
        );
        let (stepper, stepper_prev, stepper_next) = crate::stepper_usage::create_stepper(
            ID_STEPPER,
            STEPPER_IDS,
            ID_STEP_PREV,
            ID_STEP_NEXT,
        );
        let (toast_triggers, toasts) =
            crate::toast_usage::create_toasts(ID_TOAST_ADD, ID_TOAST_ERROR);
        let [button, disabled_button] =
            crate::button_usage::create_buttons(ID_BTN_PRIMARY, ID_BTN_DISABLED);
        let [toggle, disabled_toggle] =
            crate::toggle_usage::create_toggles(ID_TOGGLE_BTN, ID_TOGGLE_BTN_DISABLED);
        let checkboxes = crate::checkbox_usage::create_checkboxes([
            ID_CHECKBOX,
            ID_CHECKBOX_AUTO_SAVE,
            ID_CHECKBOX_FORMAT,
            ID_CHECKBOX_DISABLED,
        ]);
        let code_editor = crate::code_editor_usage::create_code_editor(
            ID_CODE_EDITOR,
            platform,
            TIMER_PREVIEW_CODE_CARET,
        );
        let (tooltip_triggers, tooltips, tooltip_group) = crate::tooltip_usage::create_tooltips(
            [ID_TIP1_TRIG, ID_TIP2_TRIG],
            [ID_TIP1_BODY, ID_TIP2_BODY],
            [TIMER_TIP1, TIMER_TIP2],
        );
        let (hover_card_trigger, hover_card, hover_card_action) =
            crate::hover_card_usage::create_hover_card(
                ID_HC_TRIG,
                ID_HC_CARD,
                ID_HC_ACTION,
                TIMER_HC,
            );
        Self {
            button,
            disabled_button,
            toggle,
            disabled_toggle,
            toggle_widths: None,
            checkboxes,
            checkbox_width: None,
            switch: Switch::new(ID_SWITCH, false),
            dialog_trigger: Button::new(ID_DLG_OPEN),
            dialog: Dialog::new(ID_DLG, ID_DLG_BACKDROP, ID_DLG_CANCEL, ID_DLG_CONFIRM),
            alert_dialog_trigger: Button::new(ID_ADLG_OPEN),
            alert_dialog: AlertDialog::new(ID_ADLG, ID_ADLG_CANCEL, ID_ADLG_CONFIRM),
            alert_dialog_status: crate::alert_dialog_usage::AlertDialogStatus::default(),
            sheet_trigger: Button::new(ID_SHEET_OPEN),
            sheet: crate::sheet_usage::create_sheet([
                ID_SHEET,
                ID_SHEET_BACKDROP,
                ID_SHEET_CLOSE,
                ID_SHEET_SAVE,
            ]),
            sheet_status: crate::sheet_usage::SheetStatus::default(),
            popover: crate::popover_usage::create_popover(
                ID_POP_TRIG,
                ID_POP_CONTENT,
                ID_POP_ACTION,
                ID_POP_CLOSE,
            ),
            popover_action: Button::new(ID_POP_ACTION),
            popover_close: Button::new(ID_POP_CLOSE),
            popover_alerts_paused: false,
            popover_trigger_size: None,
            tooltip_triggers,
            tooltips,
            tooltip_group,
            tooltip_trigger_sizes: None,
            tooltip_sizes: None,
            hover_card_trigger,
            hover_card,
            hover_card_action,
            hover_card_following: false,
            hover_card_trigger_size: None,
            tabs,
            tab_sizes: None,
            segmented: crate::segmented_control_usage::create_segmented_control(
                ID_SEGMENTED_GROUP,
                SEGMENT_IDS,
            ),
            segment_widths: None,
            toolbar,
            toolbar_item_widths: None,
            toolbar_text_size: crate::toolbar_usage::DEFAULT_SIZE,
            breadcrumb: crate::breadcrumb_usage::create_breadcrumb(ID_BREADCRUMB, BREADCRUMB_PAGES),
            breadcrumb_widths: None,
            kbd_metrics: None,
            pagination: crate::pagination_usage::create_pagination(
                [ID_PAGINATION, ID_PAG_PREV, ID_PAG_NEXT],
                PAG_PAGE_BASE,
            ),
            carousel: crate::carousel_usage::create_carousel(
                CAROUSEL_IDS,
                CAROUSEL_DOTS,
                TIMER_CAROUSEL,
            ),
            toggle_group,
            toggle_group_widths: None,
            text_input,
            text_area,
            disabled_text_area,
            textarea_height: None,
            textarea_resize: None,
            textarea_resized: false,
            textarea_resize_width: None,
            textarea_width: None,
            textarea_grip_rect: None,
            textarea_content_height: None,
            textarea_scroll: 0.0,
            password,
            disabled_password,
            number_input: crate::number_input_usage::create_number_input(
                [ID_NUM_INPUT, ID_NUM_DEC, ID_NUM_INC],
                TIMER_NUMBER_CARET,
            ),
            otp_input,
            tags_input,
            tag_widths: Vec::new(),
            email_field: crate::field_usage::EmailField::new(
                [
                    ID_FIELD_GROUP,
                    ID_FIELD_LABEL,
                    ID_FIELD_INPUT,
                    ID_FIELD_DESCRIPTION,
                    ID_FIELD_ERROR,
                ],
                platform,
                TIMER_FIELD_CARET,
            ),
            combobox,
            combobox_metrics: None,
            combobox_tag_press: PressBehavior::new(),
            select,
            select_size: None,
            command_trigger: Button::new(ID_CMD_OPEN_BTN),
            command_palette,
            dropdown,
            dropdown_last_action: None,
            dropdown_size: None,
            context_menu,
            context_menu_last_action: None,
            context_menu_widths: None,
            menubar,
            menubar_last_action: None,
            menubar_metrics: None,
            date_picker,
            date_picker_prev,
            date_picker_next,
            date_picker_trigger_width: None,
            date_range,
            date_range_prev,
            date_range_next,
            date_range_preset,
            date_range_widths: None,
            date_popup_view: crate::date_picker_usage::CalendarPopupView::new(
                ID_DATE_POP_SCROLLBAR,
            ),
            time_field,
            editable,
            radio_group,
            radio_width: None,
            slider,
            disabled_slider,
            slider_width: None,
            range_slider,
            disabled_range_slider,
            range_slider_measurements: None,
            rating,
            color_picker,
            data_grid,
            data_grid_metrics: None,
            data_grid_scrollbar_dragging: None,
            data_grid_focused: None,
            virtual_list,
            virtual_list_toggle_btn,
            virtual_list_toggle_width: None,
            virtual_list_metrics: None,
            virtual_list_scrollbar_dragging: false,
            virtual_list_focused: None,
            calendar,
            calendar_controls,
            listbox,
            listbox_width: None,
            tree,
            tree_width: None,
            tree_focused: None,
            tree_hovered: None,
            sortable,
            kanban: crate::kanban_usage::create_kanban(
                ID_KANBAN,
                KANBAN_COLUMNS,
                KANBAN_CARDS,
                KANBAN_MOVE_BUTTONS,
            ),
            drop_zone,
            drop_feedback: crate::file_drop_zone_usage::Feedback::default(),
            timeline: crate::timeline_usage::TimelinePreview::new(
                crate::preview::TIMELINE_PREVIEW_IDS,
                crate::preview::TIMELINE_SCROLL_IDS,
            ),
            scroll_area,
            scroll_area_action_btn,
            scroll_area_action_width: None,
            scroll_area_focused: None,
            progress,
            meter,
            avatar: crate::avatar_usage::AvatarPreview::new(AVATAR_IDS),
            alert: crate::alert_usage::AlertPreview::new(ALERT_CONTROL_IDS),
            titlebar: crate::titlebar_usage::TitlebarPreview::new(
                ID_TITLEBAR_DRAG,
                TITLEBAR_CONTROL_IDS,
                ID_TITLEBAR_RECOVER,
            ),
            spinner: crate::spinner_usage::SpinnerPreview::new(
                ID_SPINNER_RUN,
                TIMER_SPINNER_FRAME,
                TIMER_SPINNER_COMPLETE,
            ),
            skeleton: crate::skeleton_usage::SkeletonPreview::new(
                ID_SKELETON_RUN,
                TIMER_SKELETON_COMPLETE,
            ),
            sidebar_preview: crate::sidebar_usage::SidebarPreview::new(
                ID_SIDEBAR_PREVIEW_TOGGLE,
                SIDEBAR_PREVIEW_LINKS,
                ID_SIDEBAR_PREVIEW_HEADING,
            ),
            status_bar: crate::status_bar_usage::StatusBarPreview::new(ID_STATUS_BAR_ACTION),
            empty_state: crate::empty_state_usage::EmptyStatePreview::new(ID_EMPTY_STATE_ACTION),
            button_group: crate::button_group_usage::ButtonGroupPreview::new(BUTTON_GROUP_BUTTONS),
            input_group: crate::input_group_usage::WorkspaceAddress::new(
                INPUT_GROUP_FIELD_IDS,
                platform,
                TIMER_INPUT_GROUP_CARET,
            ),
            avatar_group: crate::avatar_group_usage::create_members(AVATAR_GROUP_MEMBERS),
            copy_button: crate::copy_button_usage::CopyPreview::new(
                ID_COPY_BUTTON_ACTION,
                TIMER_COPY_FEEDBACK,
            ),
            accordion,
            accordion_controls,
            collapsible,
            collapsible_control,
            nav_menu,
            nav_menu_widths: None,
            nav_page: crate::navigation_menu_usage::PAGES[0].0,
            resizable,
            resizable_toggle_btn,
            resizable_toggle_width: None,
            resizable_metrics: None,
            resizable_focused: None,
            stepper,
            stepper_prev,
            stepper_next,
            stepper_widths: None,
            toast_triggers,
            toasts,
            toast_seq: 0,
            toast_last_event: "Ready".to_owned(),
            toast_trigger_sizes: None,
            code_editor,
            code_editor_selection: CodeEditorSelection::default(),
            code_editor_scene: Rc::new(RefCell::new(Scene::new())),
            code_editor_frame: Rect::default(),
            code_editor_viewport: Rect::default(),
        }
    }
}
