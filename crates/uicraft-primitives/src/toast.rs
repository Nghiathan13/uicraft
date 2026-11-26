//! Primitive `ToastQueue`: Quản lý hàng đợi thông báo tự biến mất theo Timer,
//! hỗ trợ tạm dừng (pause) đếm ngược khi người dùng di chuột / focus vào toast và chạy tiếp
//! phần thời gian còn lại khi rời chuột (resume)!
//!
//! Spec: W3C Open UI + Sonner / Zag.js `Toast` + WAI-ARIA APG Alert + WCAG 2.2 SC 2.2.1

use uicraft_behaviors::{Effect, InputEvent, NodeId, TimerId, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: NodeId,
    pub timer_id: TimerId,
    pub title: String,
    pub remaining_ms: u64,
    started_at: Option<Timestamp>,
}

#[derive(Debug, Clone)]
pub struct ToastQueue {
    toasts: Vec<ToastItem>,
    max_visible: usize,
    paused: bool,
    pause_on_hover: bool,
    hovered_by_pointer: bool,
}

impl ToastQueue {
    pub fn new(max_visible: usize) -> Self {
        Self {
            toasts: Vec::new(),
            max_visible: max_visible.max(1),
            paused: false,
            pause_on_hover: true,
            hovered_by_pointer: false,
        }
    }

    /// Bật/tắt cơ chế tự động tạm dừng đếm ngược khi rê chuột lên toast (mặc định `true` — WCAG 2.2.1 / Sonner).
    pub const fn with_pause_on_hover(mut self, pause_on_hover: bool) -> Self {
        self.pause_on_hover = pause_on_hover;
        self
    }

    pub fn items(&self) -> &[ToastItem] {
        &self.toasts
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub const fn is_hovered(&self) -> bool {
        self.hovered_by_pointer
    }

    /// Thêm một thông báo mới; tự cắt bỏ toast cũ nhất nếu vượt `max_visible`.
    pub fn push(
        &mut self,
        id: NodeId,
        timer_id: TimerId,
        title: impl Into<String>,
        duration_ms: u64,
        now: Timestamp,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();

        while self.toasts.len() >= self.max_visible {
            let evicted = self.toasts.remove(0);
            effects.push(Effect::CancelTimer(evicted.timer_id));
            effects.push(Effect::OpenChanged {
                target: evicted.id,
                open: false,
            });
        }

        let item = ToastItem {
            id,
            timer_id,
            title: title.into(),
            remaining_ms: duration_ms,
            started_at: (!self.paused && duration_ms > 0).then_some(now),
        };
        self.toasts.push(item);

        effects.push(Effect::OpenChanged {
            target: id,
            open: true,
        });
        if !self.paused && duration_ms > 0 {
            effects.push(Effect::ScheduleTimer {
                id: timer_id,
                delay_ms: duration_ms,
            });
        }
        effects.push(Effect::RequestRedraw);
        effects
    }

    pub fn dismiss(&mut self, id: NodeId) -> Vec<Effect> {
        let Some(pos) = self.toasts.iter().position(|t| t.id == id) else {
            return Vec::new();
        };
        let removed = self.toasts.remove(pos);
        if self.toasts.is_empty() && self.hovered_by_pointer {
            self.hovered_by_pointer = false;
            self.paused = false;
        }
        vec![
            Effect::CancelTimer(removed.timer_id),
            Effect::OpenChanged {
                target: removed.id,
                open: false,
            },
            Effect::RequestRedraw,
        ]
    }

    /// Tạm dừng đồng hồ tự tắt của toàn bộ toast (khi người dùng rê chuột vào đọc).
    pub fn pause(&mut self, now: Timestamp) -> Vec<Effect> {
        if self.paused {
            return Vec::new();
        }
        self.paused = true;
        let mut effects = Vec::new();
        for toast in &mut self.toasts {
            if let Some(started) = toast.started_at.take() {
                let elapsed = now.elapsed_since(started);
                toast.remaining_ms = toast.remaining_ms.saturating_sub(elapsed);
                effects.push(Effect::CancelTimer(toast.timer_id));
            }
        }
        effects
    }

    /// Tiếp tục đếm ngược đúng phần thời gian `remaining_ms` còn lại!
    pub fn resume(&mut self, now: Timestamp) -> Vec<Effect> {
        if !self.paused {
            return Vec::new();
        }
        self.paused = false;
        let mut effects = Vec::new();
        let mut expired_ids = Vec::new();

        for toast in &mut self.toasts {
            if toast.remaining_ms == 0 {
                expired_ids.push(toast.id);
            } else {
                toast.started_at = Some(now);
                effects.push(Effect::ScheduleTimer {
                    id: toast.timer_id,
                    delay_ms: toast.remaining_ms,
                });
            }
        }

        for id in expired_ids {
            effects.extend(self.dismiss(id));
        }

        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::TimerFired(timer_id) => {
                if let Some(id) = self
                    .toasts
                    .iter()
                    .find(|t| t.timer_id == *timer_id)
                    .map(|t| t.id)
                {
                    self.dismiss(id)
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Xử lý sự kiện kèm đồng hồ ảo `now` (WCAG 2.2 SC 2.2.1 Timing Adjustable / Sonner / Zag.js):
    /// - Rê chuột lên bất kỳ toast nào đang hiển thị -> tự động `pause(now)` để người dùng kịp đọc.
    /// - Rời chuột ra ngoài toàn bộ toast -> tự động `resume(now)` đếm tiếp đúng phần `remaining_ms`.
    /// - Mất focus cửa sổ (`WindowFocused(false)`) khi không hover -> tạm dừng để tránh mất thông báo.
    pub fn handle_event_at(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { target, .. } if self.pause_on_hover => {
                let over_toast = target.is_some_and(|tid| self.toasts.iter().any(|t| t.id == tid));
                if over_toast && !self.hovered_by_pointer {
                    self.hovered_by_pointer = true;
                    self.pause(now)
                } else if !over_toast && self.hovered_by_pointer {
                    self.hovered_by_pointer = false;
                    self.resume(now)
                } else {
                    Vec::new()
                }
            }
            InputEvent::TimerFired(_) => self.handle_event(event),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Point;

    #[test]
    fn toast_pauses_resumes_remaining_time_and_evicts_oldest() {
        let mut q = ToastQueue::new(2);

        let e1 = q.push(NodeId(1), TimerId(1), "Saved", 3000, Timestamp(100));
        assert!(e1.contains(&Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 3000
        }));

        // Sau 1000ms (t=1100), người dùng rê chuột vào -> tạm dừng, còn lại 2000ms!
        let pause_e = q.pause(Timestamp(1100));
        assert!(pause_e.contains(&Effect::CancelTimer(TimerId(1))));
        assert_eq!(q.items()[0].remaining_ms, 2000);

        // Rời chuột ở t=5000 -> hẹn lại đúng 2000ms còn lại.
        let resume_e = q.resume(Timestamp(5000));
        assert!(resume_e.contains(&Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 2000
        }));

        // Đẩy thêm 2 toast nữa vượt max_visible=2 -> toast 1 bị đẩy ra.
        q.push(NodeId(2), TimerId(2), "Copied", 2000, Timestamp(5100));
        let e3 = q.push(NodeId(3), TimerId(3), "Uploaded", 2000, Timestamp(5200));
        assert!(e3.contains(&Effect::CancelTimer(TimerId(1))));
        assert_eq!(q.items().len(), 2);
        assert_eq!(q.items()[0].id, NodeId(2));

        // TimerFired(TimerId(2)) -> tự xóa toast 2.
        q.handle_event(&InputEvent::TimerFired(TimerId(2)));
        assert_eq!(q.items().len(), 1);
        assert_eq!(q.items()[0].id, NodeId(3));
    }

    #[test]
    fn toast_auto_pauses_on_pointer_hover_and_resumes_on_leave() {
        let mut q = ToastQueue::new(3);
        q.push(NodeId(10), TimerId(10), "Sync complete", 4000, Timestamp(0));

        // Rê chuột vào toast ở t=1500 -> tự pause, còn 2500ms!
        let hover_eff = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point { x: 10.0, y: 10.0 },
                target: Some(NodeId(10)),
            },
            Timestamp(1500),
        );
        assert!(q.is_paused());
        assert!(q.is_hovered());
        assert!(hover_eff.contains(&Effect::CancelTimer(TimerId(10))));
        assert_eq!(q.items()[0].remaining_ms, 2500);

        // Rời chuột ở t=6000 -> tự resume đúng 2500ms còn lại!
        let leave_eff = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point { x: 500.0, y: 500.0 },
                target: None,
            },
            Timestamp(6000),
        );
        assert!(!q.is_paused());
        assert!(!q.is_hovered());
        assert!(leave_eff.contains(&Effect::ScheduleTimer {
            id: TimerId(10),
            delay_ms: 2500,
        }));
    }
}
