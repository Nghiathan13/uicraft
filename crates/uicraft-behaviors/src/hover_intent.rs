//! Behavior `HoverIntent` + `SkipDelayGroup`: Quản lý độ trễ mở/đóng khi di chuột
//! (chuẩn cho `Tooltip`, `HoverCard`, `Submenu`).
//! - Di chuột vào nút lần đầu: đợi `open_delay_ms` (vd 400ms) mới mở.
//! - Chuyển nhanh sang nút khác trong cùng `SkipDelayGroup` trong cửa sổ `skip_window_ms`: mở tức thì (0ms)!
//!
//! Spec: Radix Tooltip + Floating UI `HoverIntent` + `SkipDelayGroup`

use crate::{Effect, NodeId, Point, Rect, TimerId, Timestamp};

/// Nhóm chia sẻ trạng thái skip-delay giữa nhiều Tooltip (vd các nút trên cùng một Toolbar).
#[derive(Debug, Clone)]
pub struct SkipDelayGroup {
    skip_window_ms: u64,
    active_owner: Option<NodeId>,
    last_closed_at: Option<Timestamp>,
}

impl SkipDelayGroup {
    pub fn new(skip_window_ms: u64) -> Self {
        Self {
            skip_window_ms,
            active_owner: None,
            last_closed_at: None,
        }
    }

    /// Kiểm tra xem một tooltip mới có được phép bỏ qua `open_delay` (mở ngay lập tức) không.
    pub fn should_skip_delay(&self, now: Timestamp) -> bool {
        if self.active_owner.is_some() {
            return true;
        }
        self.last_closed_at
            .is_some_and(|closed| now.elapsed_since(closed) <= self.skip_window_ms)
    }

    pub fn notify_opened(&mut self, owner: NodeId) {
        self.active_owner = Some(owner);
        self.last_closed_at = None;
    }

    pub fn notify_closed(&mut self, owner: NodeId, now: Timestamp) {
        if self.active_owner == Some(owner) {
            self.active_owner = None;
            self.last_closed_at = Some(now);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingPhase {
    None,
    Opening,
    Closing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverTransition {
    None,
    ShouldOpen,
    ShouldClose,
}

#[derive(Debug, Clone)]
pub struct HoverIntent {
    owner: NodeId,
    timer_id: TimerId,
    open_delay_ms: u64,
    close_delay_ms: u64,
    pending: PendingPhase,
}

impl HoverIntent {
    pub fn new(owner: NodeId, timer_id: TimerId, open_delay_ms: u64, close_delay_ms: u64) -> Self {
        Self {
            owner,
            timer_id,
            open_delay_ms,
            close_delay_ms,
            pending: PendingPhase::None,
        }
    }

    pub fn is_opening(&self) -> bool {
        self.pending == PendingPhase::Opening
    }

    /// Test the corridor between the facing edges of a vertically positioned popup and its trigger.
    pub fn contains_vertical_gap(trigger: Rect, popup: Rect, point: Point) -> bool {
        let (upper, lower) = if trigger.y < popup.y {
            (trigger, popup)
        } else {
            (popup, trigger)
        };
        let start = upper.y + upper.height;
        if !(start..lower.y).contains(&point.y) {
            return false;
        }
        let progress = (point.y - start) / (lower.y - start);
        let left = upper.x + (lower.x - upper.x) * progress;
        let width = upper.width + (lower.width - upper.width) * progress;
        point.x >= left && point.x <= left + width
    }

    pub fn pointer_enter(
        &mut self,
        is_open: bool,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> (HoverTransition, Vec<Effect>) {
        if is_open {
            // Đang chờ đóng mà chuột quay lại -> hủy timer đóng.
            if self.pending == PendingPhase::Closing {
                self.pending = PendingPhase::None;
                return (
                    HoverTransition::None,
                    vec![Effect::CancelTimer(self.timer_id)],
                );
            }
            return (HoverTransition::None, Vec::new());
        }

        let skip = group.as_ref().is_some_and(|g| g.should_skip_delay(now));
        if skip || self.open_delay_ms == 0 {
            self.pending = PendingPhase::None;
            if let Some(g) = group {
                g.notify_opened(self.owner);
            }
            return (
                HoverTransition::ShouldOpen,
                vec![Effect::CancelTimer(self.timer_id)],
            );
        }

        self.pending = PendingPhase::Opening;
        (
            HoverTransition::None,
            vec![Effect::ScheduleTimer {
                id: self.timer_id,
                delay_ms: self.open_delay_ms,
            }],
        )
    }

    pub fn pointer_leave(
        &mut self,
        is_open: bool,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> (HoverTransition, Vec<Effect>) {
        if !is_open {
            if self.pending == PendingPhase::Opening {
                self.pending = PendingPhase::None;
                return (
                    HoverTransition::None,
                    vec![Effect::CancelTimer(self.timer_id)],
                );
            }
            return (HoverTransition::None, Vec::new());
        }

        if self.close_delay_ms == 0 {
            self.pending = PendingPhase::None;
            if let Some(g) = group {
                g.notify_closed(self.owner, now);
            }
            return (
                HoverTransition::ShouldClose,
                vec![Effect::CancelTimer(self.timer_id)],
            );
        }

        self.pending = PendingPhase::Closing;
        (
            HoverTransition::None,
            vec![Effect::ScheduleTimer {
                id: self.timer_id,
                delay_ms: self.close_delay_ms,
            }],
        )
    }

    pub fn handle_timer(
        &mut self,
        id: TimerId,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> HoverTransition {
        if id != self.timer_id {
            return HoverTransition::None;
        }
        let phase = self.pending;
        self.pending = PendingPhase::None;
        match phase {
            PendingPhase::Opening => {
                if let Some(g) = group {
                    g.notify_opened(self.owner);
                }
                HoverTransition::ShouldOpen
            }
            PendingPhase::Closing => {
                if let Some(g) = group {
                    g.notify_closed(self.owner, now);
                }
                HoverTransition::ShouldClose
            }
            PendingPhase::None => HoverTransition::None,
        }
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        if self.pending != PendingPhase::None {
            self.pending = PendingPhase::None;
            vec![Effect::CancelTimer(self.timer_id)]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_open_and_cancels_if_left_early() {
        let mut intent = HoverIntent::new(NodeId(1), TimerId(10), 400, 100);
        let (tr, effects) = intent.pointer_enter(false, Timestamp(0), None);
        assert_eq!(tr, HoverTransition::None);
        assert_eq!(
            effects,
            vec![Effect::ScheduleTimer {
                id: TimerId(10),
                delay_ms: 400
            }]
        );

        // Rời chuột trước khi đủ 400ms -> hủy timer.
        let (tr, effects) = intent.pointer_leave(false, Timestamp(150), None);
        assert_eq!(tr, HoverTransition::None);
        assert_eq!(effects, vec![Effect::CancelTimer(TimerId(10))]);
        assert_eq!(
            intent.handle_timer(TimerId(10), Timestamp(400), None),
            HoverTransition::None
        );
    }

    #[test]
    fn skip_delay_group_opens_second_tooltip_instantly() {
        let mut group = SkipDelayGroup::new(300);
        let mut t1 = HoverIntent::new(NodeId(1), TimerId(1), 400, 0);
        let mut t2 = HoverIntent::new(NodeId(2), TimerId(2), 400, 0);

        // Tooltip 1 mở sau 400ms.
        t1.pointer_enter(false, Timestamp(0), Some(&mut group));
        assert_eq!(
            t1.handle_timer(TimerId(1), Timestamp(400), Some(&mut group)),
            HoverTransition::ShouldOpen
        );

        // Tooltip 1 đóng ở t=500ms.
        assert_eq!(
            t1.pointer_leave(true, Timestamp(500), Some(&mut group)).0,
            HoverTransition::ShouldClose
        );

        // Tooltip 2 được rê chuột ở t=650ms (trong cửa sổ 300ms) -> mở TỨC THÌ (0ms)!
        let (tr, _) = t2.pointer_enter(false, Timestamp(650), Some(&mut group));
        assert_eq!(tr, HoverTransition::ShouldOpen);
    }
}
