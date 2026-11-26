//! Primitive `Tooltip`: Ghép `HoverIntent` (+ `SkipDelayGroup`) + `Disclosure` + `PopupPlacement`.
//! - Di chuột vào nút: đợi `open_delay_ms` (hoặc mở 0ms nếu cùng `SkipDelayGroup` vừa mở).
//! - Focus bằng bàn phím: mở ngay lập tức để người dùng bàn phím luôn thấy gợi ý.
//! - Nhấn `Escape` hoặc rời chuột/mất focus: đóng ngay.
//!
//! Spec: W3C WAI-ARIA APG Tooltip Pattern + Radix `SkipDelayGroup` + WCAG 2.2 SC 1.4.13

use uicraft_behaviors::{
    Disclosure, Effect, HoverIntent, HoverTransition, InputEvent, Key, NodeId, PopupOptions,
    PopupPosition, PopupSide, Rect, Size, SkipDelayGroup, TimerId, Timestamp,
    compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct Tooltip {
    pub(crate) trigger_id: NodeId,
    pub(crate) disclosure: Disclosure,
    hover: HoverIntent,
    hovered: bool,
    focused: bool,
    popup_options: PopupOptions,
}

impl Tooltip {
    pub fn new(
        trigger_id: NodeId,
        tooltip_id: NodeId,
        timer_id: TimerId,
        open_delay_ms: u64,
        close_delay_ms: u64,
    ) -> Self {
        Self {
            trigger_id,
            disclosure: Disclosure::new(tooltip_id, false),
            hover: HoverIntent::new(tooltip_id, timer_id, open_delay_ms, close_delay_ms),
            hovered: false,
            focused: false,
            popup_options: PopupOptions {
                preferred_side: PopupSide::Top,
                ..PopupOptions::default()
            },
        }
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        tooltip_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, tooltip_size, viewport, self.popup_options)
    }

    /// Người dùng focus vào trigger bằng bàn phím -> mở Tooltip tức thì.
    pub fn set_trigger_focused(
        &mut self,
        focused: bool,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> Vec<Effect> {
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            let mut effects = self.hover.cancel();
            effects.extend(self.disclosure.open());
            if let Some(g) = group {
                g.notify_opened(self.trigger_id);
            }
            effects
        } else if !self.hovered {
            let mut effects = self.hover.cancel();
            effects.extend(self.disclosure.close());
            if let Some(g) = group {
                g.notify_closed(self.trigger_id, now);
            }
            effects
        } else {
            Vec::new()
        }
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        mut group: Option<&mut SkipDelayGroup>,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { target, .. } => {
                let is_over = *target == Some(self.trigger_id);
                if is_over == self.hovered {
                    return Vec::new();
                }
                self.hovered = is_over;

                let (transition, mut effects) = if is_over {
                    self.hover
                        .pointer_enter(self.disclosure.is_open(), now, group.as_deref_mut())
                } else {
                    self.hover
                        .pointer_leave(self.disclosure.is_open(), now, group.as_deref_mut())
                };

                match transition {
                    HoverTransition::ShouldOpen => effects.extend(self.disclosure.open()),
                    HoverTransition::ShouldClose if !self.focused => {
                        effects.extend(self.disclosure.close());
                    }
                    _ => {}
                }
                effects
            }
            InputEvent::TimerFired(id) => {
                match self.hover.handle_timer(*id, now, group.as_deref_mut()) {
                    HoverTransition::ShouldOpen => self.disclosure.open(),
                    HoverTransition::ShouldClose if !self.focused => self.disclosure.close(),
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } if self.disclosure.is_open() => {
                let mut effects = self.hover.cancel();
                effects.extend(self.disclosure.close());
                if let Some(g) = group {
                    g.notify_closed(self.trigger_id, now);
                }
                effects
            }
            InputEvent::PointerDown { .. } | InputEvent::WindowFocused(false)
                if self.disclosure.is_open() =>
            {
                let mut effects = self.hover.cancel();
                effects.extend(self.disclosure.close());
                effects
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point};

    #[test]
    fn tooltip_opens_after_delay_and_closes_on_escape() {
        let mut tip = Tooltip::new(NodeId(1), NodeId(2), TimerId(7), 400, 0);

        let e1 = tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(1)),
            },
            Timestamp(0),
            None,
        );
        assert!(!tip.is_open());
        assert!(e1.contains(&Effect::ScheduleTimer {
            id: TimerId(7),
            delay_ms: 400
        }));

        // Timer hết hạn -> mở Tooltip.
        let e2 = tip.handle_event(&InputEvent::TimerFired(TimerId(7)), Timestamp(400), None);
        assert!(tip.is_open());
        assert!(e2.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));

        // Nhấn Esc -> đóng ngay lập tức.
        tip.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(450),
            None,
        );
        assert!(!tip.is_open());
    }
}
