//! Primitive `Sheet` / `Drawer` (ngăn kéo trượt từ 4 mép màn hình Left/Right/Top/Bottom):
//! Ghép [`Disclosure`] + [`FocusTrap`] + [`FocusRecovery`] + vật lý lò xo [`Spring`] (120 FPS xác định!).
//!
//! Spec: Vaul / Apple HIG Sheet + WAI-ARIA APG Dialog (Modal) Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, FocusTrap, InputEvent, Key, NodeId,
    PointerButton, Rect, Role, SemanticsNode, Spring, SpringConfig, Timestamp,
};

/// Cạnh màn hình nơi [`Sheet`] trượt ra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetSide {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone)]
pub struct Sheet {
    id: NodeId,
    side: SheetSide,
    modal: bool,
    disclosure: Disclosure,
    trap: FocusTrap,
    recovery: FocusRecovery,
    spring: Spring,
}

impl Sheet {
    pub fn new(
        id: NodeId,
        side: SheetSide,
        focusable_items: impl IntoIterator<Item = FocusItem>,
    ) -> Self {
        Self {
            id,
            side,
            modal: true,
            disclosure: Disclosure::new(id, false),
            trap: FocusTrap::new(focusable_items.into_iter().collect()),
            recovery: FocusRecovery::new(),
            spring: Spring::new(0.0, SpringConfig::snappy(), Timestamp(0)),
        }
    }

    pub fn with_modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn side(&self) -> SheetSide {
        self.side
    }

    pub const fn is_modal(&self) -> bool {
        self.modal
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.trap.focused()
    }

    /// Tiến độ trượt `0.0` (ẩn hoàn toàn) → `1.0` (mở hoàn toàn) do lò xo [`Spring`] tính toán.
    pub const fn slide_progress(&self) -> f32 {
        self.spring.value()
    }

    /// `true` nếu cần tiếp tục vẽ vì đang mở hoặc hoạt ảnh đóng chưa dừng hẳn.
    pub fn is_visible(&self) -> bool {
        self.is_open() || !self.spring.is_settled() || self.spring.value() > 0.001
    }

    /// Cập nhật hoạt ảnh lò xo đến mốc thời gian `now`. Trả `true` nếu cần vẽ lại frame.
    pub fn tick(&mut self, now: Timestamp) -> bool {
        self.spring.step_to(now)
    }

    pub fn open(&mut self, return_focus_to: Option<NodeId>, now: Timestamp) -> Vec<Effect> {
        if self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(return_focus_to);
        self.spring.set_target(1.0, now);
        let mut eff = self.disclosure.open();
        eff.extend(self.trap.activate());
        eff
    }

    pub fn close(&mut self, now: Timestamp) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        self.spring.set_target(0.0, now);
        let mut eff = self.disclosure.close();
        eff.extend(self.trap.deactivate());
        eff.extend(self.recovery.restore());
        eff
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        sheet_rect: Rect,
    ) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        match event {
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } => self.close(now),
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if self.modal => self.trap.handle_tab(modifiers.shift),
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                target,
            } => {
                if !sheet_rect.contains(*position) {
                    return self.close(now);
                }
                if let Some(tid) = *target {
                    return self.trap.set_focused(Some(tid));
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA (`Role::Dialog` + `modal`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.id, Role::Dialog, label)
                .with_bounds(bounds)
                .with_modal(self.modal)
                .with_children(children)
        })
    }
}
