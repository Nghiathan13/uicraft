//! Primitive `Sheet` / `Drawer` (ngăn kéo trượt từ 4 mép màn hình Left/Right/Top/Bottom):
//! Ghép [`Disclosure`] + [`FocusTrap`] + [`FocusRecovery`] + vật lý lò xo [`Spring`] (120 FPS xác định!).
//!
//! Spec: Vaul / Apple HIG Sheet + WAI-ARIA APG Dialog (Modal) Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, DragBehavior, Effect, FocusItem, FocusRecovery, FocusTrap, InputEvent, Key, NodeId,
    PointerButton, PressBehavior, Rect, Role, SemanticAction, SemanticsNode, Spring, SpringConfig,
    Timestamp,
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
    close_id: Option<NodeId>,
    side: SheetSide,
    modal: bool,
    disclosure: Disclosure,
    trap: FocusTrap,
    recovery: FocusRecovery,
    press: PressBehavior,
    spring: Spring,
    swipe_drag: DragBehavior,
    swipe_to_dismiss: bool,
    swipe_threshold: f64,
    swipe_offset: f64,
    reduced_motion: bool,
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
            close_id: None,
            side,
            modal: true,
            disclosure: Disclosure::new(id, false),
            trap: FocusTrap::new(focusable_items.into_iter().collect()),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
            spring: Spring::new(0.0, SpringConfig::snappy(), Timestamp(0)),
            swipe_drag: DragBehavior::new().with_threshold(4.0),
            swipe_to_dismiss: true,
            swipe_threshold: 0.35,
            swipe_offset: 0.0,
            reduced_motion: false,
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

    /// Gắn `NodeId` nút đóng bên trong sheet để tự động đóng và phục hồi focus khi kích hoạt.
    pub const fn with_close_button(mut self, close_id: NodeId) -> Self {
        self.close_id = Some(close_id);
        self
    }

    /// Bật/tắt chế độ giảm chuyển động (WCAG 2.3.3 `prefers-reduced-motion`).
    pub const fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self.spring = self.spring.with_reduced_motion(reduced);
        self
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        self.spring.set_reduced_motion(reduced);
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

    pub const fn close_button_id(&self) -> Option<NodeId> {
        self.close_id
    }

    pub const fn side(&self) -> SheetSide {
        self.side
    }

    pub const fn is_modal(&self) -> bool {
        self.modal
    }

    pub const fn is_reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.trap.focused()
    }

    pub fn is_focused(&self, id: NodeId) -> bool {
        self.is_open() && self.trap.focused() == Some(id)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.is_open() && self.press.is_pressed(id)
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

    pub fn is_settled(&self) -> bool {
        self.spring.is_settled()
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
        if self.reduced_motion {
            self.spring.snap_to(1.0, now);
        } else {
            self.spring.set_target(1.0, now);
        }
        let mut eff = self.disclosure.open();
        eff.extend(self.trap.activate());
        eff
    }

    pub fn close(&mut self, now: Timestamp) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let mut eff = self.press.cancel();
        eff.extend(self.swipe_drag.cancel());
        self.swipe_offset = 0.0;
        if self.reduced_motion {
            self.spring.snap_to(0.0, now);
        } else {
            self.spring.set_target(0.0, now);
        }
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
                key,
                repeat,
                modifiers,
            } => {
                let chord = modifiers.ctrl || modifiers.alt || modifiers.meta;
                match key {
                    Key::Escape if !chord => self.close(now),
                    Key::Tab if self.modal && !chord => {
                        let mut eff = self.press.cancel();
                        eff.extend(self.trap.handle_tab(modifiers.shift));
                        eff
                    }
                    Key::Enter | Key::Space if !chord => {
                        self.press.key_down(key, *repeat, self.trap.focused())
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyUp { key } => {
                let mut eff = self.press.key_up(key);
                self.close_if_close_button_activated(&mut eff, now);
                eff
            }
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                target,
            } => {
                if self.backdrop_id.is_some() && *target == self.backdrop_id {
                    return self.close(now);
                }
                if let Some(tid) = target.filter(|id| self.trap.contains(*id)) {
                    let mut eff = Vec::new();
                    let focus_eff = self.trap.set_focused(Some(tid));
                    if !focus_eff.is_empty() {
                        self.press.cancel_into(&mut eff);
                        eff.extend(focus_eff);
                    }
                    self.press
                        .pointer_down_into(PointerButton::Primary, Some(tid), &mut eff);
                    return eff;
                }
                if !sheet_rect.contains(*position) {
                    return self.close(now);
                }
                let mut eff = self.press.cancel();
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
                target,
                ..
            } => {
                let valid = target.filter(|id| self.trap.contains(*id));
                let mut eff = self.press.pointer_up(PointerButton::Primary, valid);
                self.close_if_close_button_activated(&mut eff, now);

                if self.swipe_drag.is_dragging() || self.swipe_drag.is_pending() {
                    eff.extend(self.swipe_drag.pointer_up(PointerButton::Primary));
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
                }
                eff
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Focus if self.trap.contains(*target) => {
                    let mut eff = self.trap.set_focused(Some(*target));
                    if !eff.is_empty() {
                        self.press.cancel_into(&mut eff);
                    }
                    eff
                }
                SemanticAction::Click if self.trap.contains(*target) => {
                    let mut eff = vec![Effect::Activated(*target)];
                    self.close_if_close_button_activated(&mut eff, now);
                    eff
                }
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => {
                self.swipe_offset = 0.0;
                let mut eff = self.press.cancel();
                eff.extend(self.swipe_drag.cancel());
                eff
            }
            _ => Vec::new(),
        }
    }

    fn close_if_close_button_activated(&mut self, effects: &mut Vec<Effect>, now: Timestamp) {
        if let Some(close_id) = self.close_id
            && effects.contains(&Effect::Activated(close_id))
        {
            effects.extend(self.close(now));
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

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA liên kết `aria-labelledby` và `aria-describedby`.
    pub fn semantics_node_labelled(
        &self,
        title_id: NodeId,
        description_id: NodeId,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.id, Role::Dialog, "")
                .with_bounds(bounds)
                .with_modal(self.modal)
                .with_labelled_by([title_id])
                .with_described_by([description_id])
                .with_children(children)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point, SemanticsTree, audit_semantics_tree};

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

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn child_button_activation_close_button_and_modifier_guards() {
        let rect = Rect {
            x: 600.0,
            y: 0.0,
            width: 360.0,
            height: 720.0,
        };
        let close_id = NodeId(11);
        let save_id = NodeId(12);
        let opener = NodeId(1);
        let mut sheet = Sheet::new(
            NodeId(10),
            SheetSide::Right,
            [FocusItem::enabled(close_id), FocusItem::enabled(save_id)],
        )
        .with_backdrop(NodeId(99))
        .with_close_button(close_id);

        assert_eq!(sheet.close_button_id(), Some(close_id));
        assert!(!sheet.is_focused(close_id));
        assert!(!sheet.is_pressed(close_id));

        let open_eff = sheet.open(Some(opener), Timestamp(0));
        assert!(open_eff.contains(&Effect::SetFocus(close_id)));
        assert!(sheet.is_focused(close_id));

        // Pointer down on child button does NOT start swipe drag, tracks is_pressed, and cancels on release outside trap.
        let down = sheet.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 700.0, y: 680.0 },
                button: PointerButton::Primary,
                target: Some(save_id),
            },
            Timestamp(10),
            rect,
        );
        assert!(down.contains(&Effect::SetFocus(save_id)));
        assert!(!down.contains(&Effect::CapturePointer(NodeId(10))));
        assert!(!sheet.is_swiping());
        assert!(sheet.is_focused(save_id));
        assert!(sheet.is_pressed(save_id));

        let moved = sheet.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 880.0, y: 680.0 },
                target: Some(NodeId(10)),
            },
            Timestamp(20),
            rect,
        );
        assert!(moved.is_empty());
        assert_eq!(sheet.swipe_offset(), 0.0);

        // Release outside child -> cancels press without emitting Activated.
        let cancel_up = sheet.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 880.0, y: 680.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            Timestamp(30),
            rect,
        );
        assert!(!cancel_up.contains(&Effect::Activated(save_id)));
        assert!(!sheet.is_pressed(save_id));
        assert!(sheet.is_open());

        // Primary down + up on Save emits Activated(save_id) and leaves closing decision to caller.
        sheet.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 760.0, y: 680.0 },
                button: PointerButton::Primary,
                target: Some(save_id),
            },
            Timestamp(40),
            rect,
        );
        let save_up = sheet.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 760.0, y: 680.0 },
                button: PointerButton::Primary,
                target: Some(save_id),
            },
            Timestamp(50),
            rect,
        );
        assert!(save_up.contains(&Effect::Activated(save_id)));
        assert!(sheet.is_open());

        // Modifier chords on Escape, Tab, Enter, Space are ignored.
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            for key in [Key::Escape, Key::Tab, Key::Enter, Key::Space] {
                assert!(
                    sheet
                        .handle_event(&key_down(key, modifiers), Timestamp(60), rect)
                        .is_empty()
                );
                assert!(sheet.is_open());
                assert!(!sheet.is_pressed(save_id));
                assert!(sheet.is_focused(save_id));
            }
        }

        // Plain Tab cancels active press and cycles back to close_id; Space/Enter activates close_id and closes!
        sheet.handle_event(
            &key_down(Key::Space, Modifiers::default()),
            Timestamp(70),
            rect,
        );
        assert!(sheet.is_pressed(save_id));
        let tab_eff = sheet.handle_event(
            &key_down(Key::Tab, Modifiers::default()),
            Timestamp(80),
            rect,
        );
        assert!(tab_eff.contains(&Effect::SetFocus(close_id)));
        assert!(!sheet.is_pressed(save_id));
        assert!(sheet.is_focused(close_id));

        sheet.handle_event(
            &key_down(Key::Enter, Modifiers::default()),
            Timestamp(90),
            rect,
        );
        assert!(sheet.is_pressed(close_id));
        let close_eff =
            sheet.handle_event(&InputEvent::KeyUp { key: Key::Enter }, Timestamp(100), rect);
        assert!(close_eff.contains(&Effect::Activated(close_id)));
        assert!(close_eff.contains(&Effect::SetFocus(opener)));
        assert!(!sheet.is_open());
        assert!(!sheet.is_pressed(close_id));
        assert_eq!(sheet.focused(), None);
    }

    #[test]
    fn semantic_actions_window_blur_and_four_side_swipes() {
        let opener = NodeId(5);
        let close_id = NodeId(21);
        let save_id = NodeId(22);
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 360.0,
            height: 600.0,
        };
        let mut sheet = Sheet::new(
            NodeId(20),
            SheetSide::Left,
            [FocusItem::enabled(close_id), FocusItem::enabled(save_id)],
        )
        .with_close_button(close_id);

        sheet.open(Some(opener), Timestamp(0));

        // SemanticAction::Focus outside trap is ignored; inside trap moves focus and cancels active press.
        assert!(
            sheet
                .handle_event(
                    &InputEvent::SemanticAction {
                        target: NodeId(999),
                        action: SemanticAction::Focus,
                    },
                    Timestamp(10),
                    rect,
                )
                .is_empty()
        );
        sheet.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 50.0, y: 500.0 },
                button: PointerButton::Primary,
                target: Some(close_id),
            },
            Timestamp(12),
            rect,
        );
        assert!(sheet.is_pressed(close_id));
        let focus_save = sheet.handle_event(
            &InputEvent::SemanticAction {
                target: save_id,
                action: SemanticAction::Focus,
            },
            Timestamp(15),
            rect,
        );
        assert!(focus_save.contains(&Effect::SetFocus(save_id)));
        assert!(!sheet.is_pressed(close_id));
        assert!(sheet.is_focused(save_id));

        // SemanticAction::Click on Save emits Activated without auto-closing.
        let click_save = sheet.handle_event(
            &InputEvent::SemanticAction {
                target: save_id,
                action: SemanticAction::Click,
            },
            Timestamp(20),
            rect,
        );
        assert_eq!(click_save, vec![Effect::Activated(save_id)]);
        assert!(sheet.is_open());

        // WindowFocused(false) cancels active press AND active swipe drag.
        sheet.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 200.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(20)),
            },
            Timestamp(25),
            rect,
        );
        sheet.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 100.0, y: 200.0 },
                target: Some(NodeId(20)),
            },
            Timestamp(30),
            rect,
        );
        assert!(sheet.is_swiping());
        assert_eq!(sheet.swipe_offset(), 100.0);
        let blur = sheet.handle_event(&InputEvent::WindowFocused(false), Timestamp(35), rect);
        assert!(blur.contains(&Effect::ReleasePointer(NodeId(20))));
        assert!(!sheet.is_swiping());
        assert_eq!(sheet.swipe_offset(), 0.0);

        // SemanticAction::Click on close_id closes sheet and restores focus.
        let click_close = sheet.handle_event(
            &InputEvent::SemanticAction {
                target: close_id,
                action: SemanticAction::Click,
            },
            Timestamp(40),
            rect,
        );
        assert!(click_close.contains(&Effect::Activated(close_id)));
        assert!(click_close.contains(&Effect::SetFocus(opener)));
        assert!(!sheet.is_open());

        // Swipe past threshold works for Left, Right, Top.
        for (side, r, start, end) in [
            (
                SheetSide::Left,
                rect,
                Point { x: 250.0, y: 200.0 },
                Point { x: 100.0, y: 200.0 },
            ),
            (
                SheetSide::Right,
                Rect {
                    x: 600.0,
                    y: 0.0,
                    width: 360.0,
                    height: 600.0,
                },
                Point { x: 650.0, y: 200.0 },
                Point { x: 800.0, y: 200.0 },
            ),
            (
                SheetSide::Top,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 600.0,
                    height: 300.0,
                },
                Point { x: 200.0, y: 220.0 },
                Point { x: 200.0, y: 100.0 },
            ),
        ] {
            let mut s = Sheet::new(NodeId(30), side, [FocusItem::enabled(NodeId(31))]);
            s.open(Some(opener), Timestamp(0));
            s.handle_event(
                &InputEvent::PointerDown {
                    position: start,
                    button: PointerButton::Primary,
                    target: Some(NodeId(30)),
                },
                Timestamp(10),
                r,
            );
            s.handle_event(
                &InputEvent::PointerMoved {
                    position: end,
                    target: Some(NodeId(30)),
                },
                Timestamp(20),
                r,
            );
            let up = s.handle_event(
                &InputEvent::PointerUp {
                    position: end,
                    button: PointerButton::Primary,
                    target: Some(NodeId(30)),
                },
                Timestamp(30),
                r,
            );
            assert!(!s.is_open(), "{side:?} swipe must dismiss");
            assert!(up.contains(&Effect::SetFocus(opener)));
        }
    }

    #[test]
    fn reduced_motion_snaps_immediately_and_semantics_node_labelled_audits_cleanly() {
        let mut sheet = Sheet::new(
            NodeId(100),
            SheetSide::Right,
            [
                FocusItem::enabled(NodeId(103)),
                FocusItem::enabled(NodeId(104)),
            ],
        )
        .with_reduced_motion(true);
        assert!(sheet.is_reduced_motion());
        assert!(sheet.is_settled());
        assert_eq!(sheet.slide_progress(), 0.0);
        assert!(
            sheet
                .semantics_node_labelled(
                    NodeId(101),
                    NodeId(102),
                    Rect::default(),
                    [NodeId(101), NodeId(102), NodeId(103), NodeId(104)],
                )
                .is_none()
        );

        sheet.open(Some(NodeId(1)), Timestamp(10));
        assert!(sheet.is_open());
        assert!(sheet.is_settled());
        assert_eq!(sheet.slide_progress(), 1.0);
        assert!(!sheet.tick(Timestamp(26)));

        let dialog_node = sheet
            .semantics_node_labelled(
                NodeId(101),
                NodeId(102),
                Rect {
                    x: 600.0,
                    y: 0.0,
                    width: 360.0,
                    height: 720.0,
                },
                [NodeId(101), NodeId(102), NodeId(103), NodeId(104)],
            )
            .unwrap();
        assert_eq!(dialog_node.role, Role::Dialog);
        assert!(dialog_node.modal);
        assert_eq!(dialog_node.labelled_by, [NodeId(101)]);
        assert_eq!(dialog_node.described_by, [NodeId(102)]);

        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(sheet.focused());
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([NodeId(100)]));
        tree.push(dialog_node);
        tree.push(
            SemanticsNode::new(NodeId(101), Role::Heading, "Workspace settings").with_level(2),
        );
        tree.push(SemanticsNode::new(
            NodeId(102),
            Role::Label,
            "Manage workspace settings.",
        ));
        tree.push(SemanticsNode::new(NodeId(103), Role::Button, "Close"));
        tree.push(SemanticsNode::new(
            NodeId(104),
            Role::Button,
            "Save changes",
        ));
        let violations = audit_semantics_tree(&tree);
        assert!(
            violations.is_empty(),
            "Sheet ARIA violations: {violations:?}"
        );

        sheet.close(Timestamp(30));
        assert!(!sheet.is_open());
        assert!(sheet.is_settled());
        assert_eq!(sheet.slide_progress(), 0.0);
        assert!(!sheet.is_visible());

        // Dynamic set_reduced_motion(true) mid-spring immediately settles to target.
        sheet.set_reduced_motion(false);
        assert!(!sheet.is_reduced_motion());
        sheet.open(Some(NodeId(1)), Timestamp(40));
        assert!(!sheet.is_settled());
        assert!(sheet.tick(Timestamp(56)));
        sheet.set_reduced_motion(true);
        assert!(sheet.is_settled());
        assert_eq!(sheet.slide_progress(), 1.0);
    }
}
