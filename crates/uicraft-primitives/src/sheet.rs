//! Primitive `Sheet` / `Drawer` (ngăn kéo trượt từ 4 mép màn hình Left/Right/Top/Bottom):
//! Ghép [`Disclosure`] + [`FocusTrap`] + [`FocusRecovery`] + vật lý lò xo [`Spring`] (120 FPS xác định!).
//!
//! Spec: Vaul / Apple HIG Sheet + WAI-ARIA APG Dialog (Modal) Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, DragBehavior, Effect, FocusItem, FocusRecovery, FocusTrap, InputEvent, Key, NodeId,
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
    backdrop_id: Option<NodeId>,
    side: SheetSide,
    modal: bool,
    disclosure: Disclosure,
    trap: FocusTrap,
    recovery: FocusRecovery,
    spring: Spring,
    swipe_drag: DragBehavior,
    swipe_to_dismiss: bool,
    swipe_threshold: f64,
    swipe_offset: f64,
}

impl Sheet {
    pub fn new(
        id: NodeId,
        side: SheetSide,
        focusable_items: impl IntoIterator<Item = FocusItem>,
    ) -> Self {
        Self {
            id,
            backdrop_id: None,
            side,
            modal: true,
            disclosure: Disclosure::new(id, false),
            trap: FocusTrap::new(focusable_items.into_iter().collect()),
            recovery: FocusRecovery::new(),
            spring: Spring::new(0.0, SpringConfig::snappy(), Timestamp(0)),
            swipe_drag: DragBehavior::new().with_threshold(4.0),
            swipe_to_dismiss: true,
            swipe_threshold: 0.35,
            swipe_offset: 0.0,
        }
    }

    pub fn with_modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// Gắn `NodeId` lớp nền mờ (backdrop) để đóng ngay khi click trúng backdrop (Vaul / Radix Dialog).
    pub const fn with_backdrop(mut self, backdrop_id: NodeId) -> Self {
        self.backdrop_id = Some(backdrop_id);
        self
    }

    /// Bật/tắt cử chỉ vuốt để đóng (mặc định `true` — Vaul / Apple HIG Sheet).
    pub const fn with_swipe_to_dismiss(mut self, enabled: bool) -> Self {
        self.swipe_to_dismiss = enabled;
        self
    }

    /// Ngưỡng tỷ lệ vuốt theo kích thước trục (`0.05..=0.95`, mặc định `0.35`) để chốt đóng sheet.
    pub fn with_swipe_threshold(mut self, fraction: f64) -> Self {
        if fraction.is_finite() {
            self.swipe_threshold = fraction.clamp(0.05, 0.95);
        }
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn backdrop_id(&self) -> Option<NodeId> {
        self.backdrop_id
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

    /// Khoảng dịch vuốt hiện tại (`>= 0.0`, logical px) hướng về mép đóng — dùng để dịch khung sheet trực tiếp.
    pub const fn swipe_offset(&self) -> f64 {
        self.swipe_offset
    }

    pub fn is_swiping(&self) -> bool {
        self.swipe_drag.is_dragging()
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
        self.swipe_offset = 0.0;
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
        let mut eff = self.swipe_drag.cancel();
        self.swipe_offset = 0.0;
        self.spring.set_target(0.0, now);
        eff.extend(self.disclosure.close());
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
                if self.backdrop_id.is_some() && *target == self.backdrop_id {
                    return self.close(now);
                }
                if !sheet_rect.contains(*position) {
                    return self.close(now);
                }
                let mut eff = Vec::new();
                if let Some(tid) = *target {
                    eff.extend(self.trap.set_focused(Some(tid)));
                }
                if self.swipe_to_dismiss {
                    eff.extend(self.swipe_drag.pointer_down(
                        PointerButton::Primary,
                        self.id,
                        *position,
                    ));
                }
                eff
            }
            InputEvent::PointerMoved { position, .. } => {
                if let Some(delta) = self.swipe_drag.pointer_move(*position) {
                    let dismiss_dist = match self.side {
                        SheetSide::Left => delta.start.x - delta.current.x,
                        SheetSide::Right => delta.current.x - delta.start.x,
                        SheetSide::Top => delta.start.y - delta.current.y,
                        SheetSide::Bottom => delta.current.y - delta.start.y,
                    };
                    self.swipe_offset = dismiss_dist.max(0.0);
                    return vec![Effect::RequestRedraw];
                }
                Vec::new()
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                let mut eff = self.swipe_drag.pointer_up(PointerButton::Primary);
                let offset = self.swipe_offset;
                self.swipe_offset = 0.0;
                if offset > 0.0 {
                    let axis_size = match self.side {
                        SheetSide::Left | SheetSide::Right => sheet_rect.width,
                        SheetSide::Top | SheetSide::Bottom => sheet_rect.height,
                    };
                    if axis_size > 0.0 && (offset / axis_size) >= self.swipe_threshold {
                        eff.extend(self.close(now));
                    } else {
                        self.spring.set_target(1.0, now);
                        eff.push(Effect::RequestRedraw);
                    }
                }
                eff
            }
            InputEvent::WindowFocused(false) => {
                self.swipe_offset = 0.0;
                self.swipe_drag.cancel()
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

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Point;

    #[test]
    fn sheet_backdrop_click_and_four_edge_swipe_to_dismiss() {
        let rect = Rect {
            x: 0.0,
            y: 400.0,
            width: 400.0,
            height: 300.0,
        };
        let mut bottom = Sheet::new(
            NodeId(10),
            SheetSide::Bottom,
            [FocusItem {
                id: NodeId(11),
                disabled: false,
            }],
        )
        .with_backdrop(NodeId(99))
        .with_swipe_threshold(0.35);

        bottom.open(Some(NodeId(1)), Timestamp(0));
        assert!(bottom.is_open());

        // Vuốt xuống chỉ 60px (20% < 35%) -> thả tay bật ngược lại, KHÔNG đóng!
        bottom.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 450.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            Timestamp(10),
            rect,
        );
        bottom.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 200.0, y: 510.0 },
                target: Some(NodeId(10)),
            },
            Timestamp(20),
            rect,
        );
        assert!(bottom.is_swiping());
        assert_eq!(bottom.swipe_offset(), 60.0);
        bottom.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 200.0, y: 510.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            Timestamp(30),
            rect,
        );
        assert!(bottom.is_open());
        assert_eq!(bottom.swipe_offset(), 0.0);

        // Vuốt xuống 120px (40% >= 35%) -> chốt đóng và trả focus về NodeId(1)!
        bottom.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 450.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            Timestamp(40),
            rect,
        );
        bottom.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 200.0, y: 570.0 },
                target: Some(NodeId(10)),
            },
            Timestamp(50),
            rect,
        );
        let dismiss_eff = bottom.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 200.0, y: 570.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            Timestamp(60),
            rect,
        );
        assert!(!bottom.is_open());
        assert!(dismiss_eff.contains(&Effect::SetFocus(NodeId(1))));

        // Mở lại rồi click trúng backdrop NodeId(99) -> đóng ngay!
        bottom.open(Some(NodeId(1)), Timestamp(70));
        let bd_eff = bottom.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 450.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(99)),
            },
            Timestamp(80),
            rect,
        );
        assert!(!bottom.is_open());
        assert!(bd_eff.contains(&Effect::SetFocus(NodeId(1))));
    }
}
