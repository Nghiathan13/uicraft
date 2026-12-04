//! Tầng 2 (Behaviors): Các hành vi tương tác UI nguyên tử + mô hình Ngữ nghĩa (`Semantics`).
//! Thuần logic, 0 dependencies, không biết OS, winit, accesskit, taffy hay renderer là gì.

pub mod animation;
pub mod canvas;
pub mod caret_blink;
pub mod checked;
pub mod color;
pub mod compose;
pub mod cross_dnd;
pub mod disclosure;
pub mod dismiss;
pub mod drag;
pub mod focus_trap;
pub mod focus_visible;
pub mod form;
pub mod grid_focus;
pub mod history;
pub mod hover_intent;
pub mod number_spin;
pub mod pagination;
pub mod popup;
pub mod preferences;
pub mod press;
pub mod reorder;
pub mod resizable;
pub mod rope;
pub mod roving_focus;
pub mod safe_polygon;
pub mod scroll;
pub mod selection;
pub mod semantics;
pub mod shortcuts;
pub mod storage;
pub mod tap_gesture;
pub mod text_editing;
pub mod text_selection;
pub mod tree;
pub mod typeahead;
pub mod virtual_list;

pub use animation::{Easing, Spring, SpringConfig, Tween};
pub use canvas::{CanvasOptions, CanvasViewport};
pub use caret_blink::CaretBlink;
pub use checked::{CheckedState, ToggleBehavior};
pub use color::{Color2D, HsvColor};
pub use compose::{ComposedPrimitive, SlotFlags, SlotIds, SlotSpec};
pub use cross_dnd::{
    ActiveCrossDrag, ContainerDescriptor, ContainerId, CrossContainerDnd, CrossDropOutcome,
    DropPosition, DropTarget, apply_cross_container_transfer, apply_same_container_move,
};
pub use disclosure::Disclosure;
pub use dismiss::{DismissReason, FocusRecovery, LayerStack};
pub use drag::{DragBehavior, DragDelta};
pub use focus_trap::FocusTrap;
pub use focus_visible::{FocusVisible, InteractionModality};
pub use form::FormField;
pub use grid_focus::{GridCell, GridFocus};
pub use history::History;
pub use hover_intent::{HoverIntent, HoverTransition, SkipDelayGroup};
pub use number_spin::NumberSpin;
pub use pagination::{PaginationItem, PaginationModel};
pub use popup::{PopupAlign, PopupOptions, PopupPosition, PopupSide, compute_popup_position};
pub use preferences::{ColorScheme, ContrastPreference, MotionPreference, UserPreferences};
pub use press::PressBehavior;
pub use reorder::ReorderBehavior;
pub use resizable::ResizableBehavior;
pub use rope::Rope;
pub use roving_focus::{FocusItem, Orientation, RovingFocus, RovingFocusOptions};
pub use safe_polygon::{SafePolygon, SafePolygonHit};
pub use scroll::{ScrollModel, virtual_visible_range};
pub use selection::{SelectionMode, SelectionModel};
pub use semantics::{
    AgentMark, AriaViolation, AriaViolationKind, AutofillPurpose, ColumnSortDirection,
    InvalidState, LiveRegion, NumericRange, PopupKind, Role, SemanticAction, SemanticsNode,
    SemanticsTree, audit_semantics_tree,
};
pub use shortcuts::{KeyChord, PlatformProfile, ShortcutBinding, ShortcutId, ShortcutRegistry};
pub use storage::{MemoryStorage, StorageValue, UiStorage};
pub use tap_gesture::{TapEvent, TapGesture};
pub use text_editing::{
    LengthUnit, TextBuffer, ensure_caret_visible, next_grapheme_boundary, prev_grapheme_boundary,
};
pub use tree::{TreeChecked, TreeCollection, TreeNodeData, VisibleTreeRow};
pub use typeahead::{Typeahead, TypeaheadItem, TypeaheadMatch};
pub use virtual_list::{VariableHeightVirtualizer, VirtualItemLayout};

/// Định danh duy nhất của một node UI (thay vì giữ tham chiếu/con trỏ tới widget).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u64);

/// Định danh duy nhất của một bộ đếm thời gian do Tầng 2 yêu cầu Adapter đặt lịch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimerId(pub u64);

/// Mốc thời gian đơn điệu tính bằng mili-giây (do Adapter truyền vào).
/// Không gọi `Instant::now()` trong Tầng 2 để unit test chạy tức thì và hoàn toàn xác định.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(pub u64);

impl Timestamp {
    pub fn elapsed_since(self, earlier: Timestamp) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

/// Tọa độ theo đơn vị logic (độc lập với độ phân giải HiDPI / Retina).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Kích thước theo đơn vị logic.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// Hình chữ nhật theo đơn vị logic (do Layout engine như Taffy tính ra).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Kiểm tra một điểm (ví dụ vị trí con trỏ chuột) có nằm trong hình chữ nhật này không.
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.x + self.width
            && point.y >= self.y
            && point.y <= self.y + self.height
    }
}

/// Trạng thái các phím bổ trợ đang được giữ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

/// Phím trừu tượng độc lập với OS / winit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    Enter,
    Space,
    Escape,
    Tab,
    F10,
    F11,
    F12,
    Character(String),
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
    Other,
}

/// Hình dạng con trỏ chuột độc lập với OS / `winit` (không rò rỉ kiểu backend ra public API).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CursorIcon {
    #[default]
    Default,
    Pointer,
    Text,
    Crosshair,
    Move,
    NotAllowed,
    Wait,
    Progress,
    Grab,
    Grabbing,
    ColResize,
    RowResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ZoomIn,
    ZoomOut,
    Copy,
    Alias,
    Help,
}

/// Sự kiện trừu tượng mà Adapter (Tầng 1) dịch từ OS để gửi vào Tầng 2.
#[derive(Debug, Clone)]
pub enum InputEvent {
    Resized(Size),
    PointerMoved {
        position: Point,
        target: Option<NodeId>,
    },
    PointerDown {
        position: Point,
        button: PointerButton,
        target: Option<NodeId>,
    },
    PointerUp {
        position: Point,
        button: PointerButton,
        target: Option<NodeId>,
    },
    PointerWheel {
        delta_x: f64,
        delta_y: f64,
        target: Option<NodeId>,
    },
    KeyDown {
        key: Key,
        repeat: bool,
        modifiers: Modifiers,
    },
    KeyUp {
        key: Key,
    },
    /// Chuỗi gõ dở từ bộ gõ IME (Telex/VNI/CJK).
    ImePreedit {
        text: String,
    },
    /// Chuỗi đã chốt từ bộ gõ IME.
    ImeCommit(String),
    /// Văn bản được dán từ Clipboard của OS.
    ClipboardPaste(String),
    /// Người dùng đang kéo một tập tin từ OS đi ngang qua cửa sổ.
    FileHovered(String),
    /// Người dùng rời chuột khi đang kéo tập tin mà không thả.
    FileHoverCancelled,
    /// Người dùng vừa thả một tập tin từ OS vào cửa sổ.
    FileDropped(String),
    /// Tín hiệu đánh thức tùy chỉnh gửi từ background thread / async task qua `EventProxy::wake(tag)`.
    UserWakeup(u64),
    /// Lệnh ngữ nghĩa từ OS Accessibility (AccessKit / Screen Reader) hoặc AI Agent!
    SemanticAction {
        target: NodeId,
        action: SemanticAction,
    },
    TimerFired(TimerId),
    WindowFocused(bool),
    /// Hệ điều hành vừa thay đổi tùy chọn giao diện (Dark/Light, Reduced Motion, High Contrast).
    PreferencesChanged(UserPreferences),
}

/// Tác vụ (Command) mà Tầng 2 trả ra để Adapter thực thi.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Yêu cầu Adapter chuyển focus tới một node.
    SetFocus(NodeId),
    /// Yêu cầu Adapter bỏ focus hiện tại.
    ClearFocus,
    /// Thông báo một node vừa được kích hoạt thành công (click hoặc Enter/Space).
    Activated(NodeId),
    /// Thông báo trạng thái bật/tắt (Checkbox, Switch, TreeChecked) vừa thay đổi.
    CheckedChanged { target: NodeId, state: CheckedState },
    /// Thông báo tập các mục đang được chọn vừa thay đổi.
    SelectionChanged(Vec<NodeId>),
    /// Thông báo trạng thái đóng/mở của một popup, dialog, accordion, tree, tooltip... vừa thay đổi.
    OpenChanged { target: NodeId, open: bool },
    /// Thông báo giá trị số vừa thay đổi (Slider, NumberInput, Resizable...).
    ValueChanged { target: NodeId, value: f64 },
    /// Thông báo nội dung văn bản của ô nhập vừa thay đổi.
    TextChanged { target: NodeId, text: String },
    /// Yêu cầu Adapter chép chuỗi vào Clipboard của OS.
    CopyToClipboard(String),
    /// Thông báo vị trí cuộn của ScrollArea vừa thay đổi.
    ScrollChanged {
        target: NodeId,
        offset_x: f64,
        offset_y: f64,
    },
    /// Thông báo một phần tử vừa được kéo đổi vị trí trong danh sách.
    Reordered {
        item: NodeId,
        from: usize,
        to: usize,
    },
    /// Thông báo một phím tắt toàn cục/chuỗi phím vừa khớp.
    ShortcutTriggered(ShortcutId),
    /// Yêu cầu Adapter khóa con trỏ về `NodeId` này.
    CapturePointer(NodeId),
    /// Yêu cầu Adapter thả khóa con trỏ.
    ReleasePointer(NodeId),
    /// Yêu cầu Adapter hẹn giờ gọi lại `InputEvent::TimerFired(id)` sau `delay_ms` mili-giây.
    ScheduleTimer { id: TimerId, delay_ms: u64 },
    /// Yêu cầu Adapter hủy bộ đếm thời gian đang chờ.
    CancelTimer(TimerId),
    /// Yêu cầu Adapter đặt vùng hiển thị bảng gợi ý IME (Telex/VNI/CJK/Emoji) ngay dưới con trỏ văn bản.
    SetImeCursorArea(Rect),
    /// Yêu cầu Adapter vẽ lại khung hình.
    RequestRedraw,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_point() {
        let rect = Rect {
            x: 100.0,
            y: 50.0,
            width: 120.0,
            height: 40.0,
        };
        assert!(rect.contains(Point { x: 150.0, y: 70.0 }));
        assert!(rect.contains(Point { x: 100.0, y: 50.0 }));
        assert!(!rect.contains(Point { x: 99.9, y: 70.0 }));
        assert!(!rect.contains(Point { x: 150.0, y: 90.1 }));
    }
}
