//! Primitive `HoverCard`: Ghép [`HoverIntent`] + [`SafePolygon`] + [`Disclosure`] + `PopupPlacement`.
//! Khác với `Tooltip` (chỉ đọc ngắn), `HoverCard` cho phép người dùng di chuyển chuột từ trigger
//! qua hành lang tam giác an toàn (`SafePolygon`) vào bên trong card để đọc hoặc bấm liên kết bên trong!
//!
//! Spec: Radix `HoverCard` + Floating UI `safePolygon` + WCAG 2.2 SC 1.4.13

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, HoverIntent, HoverTransition, InputEvent, Key, NodeId, Point, PopupOptions,
    PopupPosition, Rect, Role, SafePolygon, SafePolygonHit, SemanticsNode, Size, TimerId,
    Timestamp, compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct HoverCard {
    trigger_id: NodeId,
    card_id: NodeId,
    timer_id: TimerId,
    disclosure: Disclosure,
    intent: HoverIntent,
    safe_polygon: Option<SafePolygon>,
    pointer_inside_trigger: bool,
    pointer_inside_card: bool,
    last_pointer: Point,
    popup_options: PopupOptions,
}

impl HoverCard {
    pub fn new(trigger_id: NodeId, card_id: NodeId, timer_id: TimerId) -> Self {
        Self {
            trigger_id,
            card_id,
            timer_id,
            disclosure: Disclosure::new(card_id, false),
            intent: HoverIntent::new(card_id, timer_id, 300, 150),
            safe_polygon: None,
            pointer_inside_trigger: false,
            pointer_inside_card: false,
            last_pointer: Point::default(),
            popup_options: PopupOptions::default(),
        }
    }

    pub fn with_delays(mut self, open_delay_ms: u64, close_delay_ms: u64) -> Self {
        self.intent = HoverIntent::new(self.card_id, self.timer_id, open_delay_ms, close_delay_ms);
        self
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn card_id(&self) -> NodeId {
        self.card_id
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        card_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, card_size, viewport, self.popup_options)
    }

    fn apply_transition(&mut self, tr: HoverTransition, mut eff: Vec<Effect>) -> Vec<Effect> {
        match tr {
            HoverTransition::ShouldOpen => eff.extend(self.disclosure.open()),
            HoverTransition::ShouldClose => {
                self.safe_polygon = None;
                eff.extend(self.disclosure.close());
            }
            HoverTransition::None => {}
        }
        eff
    }

    /// Xử lý sự kiện di chuyển chuột, timer đóng/mở và `Escape`.
    /// Nhận `trigger_rect` và `card_rect` (nếu đang mở) để kích hoạt hành lang [`SafePolygon`].
    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        trigger_rect: Rect,
        card_rect: Option<Rect>,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { position, .. } => {
                let prev_pt = self.last_pointer;
                self.last_pointer = *position;
                let in_trigger = trigger_rect.contains(*position);
                let in_card = self.is_open() && card_rect.is_some_and(|r| r.contains(*position));

                if in_trigger {
                    self.pointer_inside_trigger = true;
                    self.pointer_inside_card = false;
                    self.safe_polygon = None;
                    let (tr, eff) = self.intent.pointer_enter(self.is_open(), now, None);
                    return self.apply_transition(tr, eff);
                }

                if in_card {
                    self.pointer_inside_trigger = false;
                    self.pointer_inside_card = true;
                    self.safe_polygon = None;
                    let (tr, eff) = self.intent.pointer_enter(self.is_open(), now, None);
                    return self.apply_transition(tr, eff);
                }

                // Chuột không nằm trên trigger lẫn card: kiểm tra hành lang SafePolygon!
                if self.is_open() {
                    if self.pointer_inside_trigger
                        && let Some(cr) = card_rect
                    {
                        self.safe_polygon = Some(SafePolygon::new(trigger_rect, cr, prev_pt));
                    }
                    self.pointer_inside_trigger = false;
                    self.pointer_inside_card = false;

                    if let Some(poly) = self.safe_polygon.as_mut() {
                        match poly.evaluate(*position) {
                            SafePolygonHit::InsideCorridor
                            | SafePolygonHit::InsideTrigger
                            | SafePolygonHit::EnteredTarget => {
                                // Đang lia chuột chéo hợp lệ -> giữ HoverCard mở yên ổn!
                                return Vec::new();
                            }
                            SafePolygonHit::Outside => {
                                self.safe_polygon = None;
                                let (tr, eff) = self.intent.pointer_leave(true, now, None);
                                return self.apply_transition(tr, eff);
                            }
                        }
                    }

                    let (tr, eff) = self.intent.pointer_leave(true, now, None);
                    return self.apply_transition(tr, eff);
                }

                if self.pointer_inside_trigger {
                    self.pointer_inside_trigger = false;
                    let (tr, eff) = self.intent.pointer_leave(false, now, None);
                    return self.apply_transition(tr, eff);
                }
                Vec::new()
            }
            InputEvent::TimerFired(tid) => {
                let tr = self.intent.handle_timer(*tid, now, None);
                self.apply_transition(tr, Vec::new())
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } if self.is_open() => {
                self.safe_polygon = None;
                let mut eff = vec![Effect::CancelTimer(self.timer_id)];
                eff.extend(self.disclosure.close());
                eff
            }
            InputEvent::WindowFocused(false) => {
                self.pointer_inside_trigger = false;
                self.pointer_inside_card = false;
                self.safe_polygon = None;
                let mut eff = vec![Effect::CancelTimer(self.timer_id)];
                eff.extend(self.disclosure.close());
                eff
            }
            _ => Vec::new(),
        }
    }

    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.card_id, Role::Dialog, label)
                .with_bounds(bounds)
                .with_modal(false)
        })
    }
}
