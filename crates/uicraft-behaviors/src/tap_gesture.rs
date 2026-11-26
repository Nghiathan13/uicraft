//! Behavior `TapGesture` (Click / Double-Click / Triple-Click / Long-Press) thuần Sans-I/O (0 deps).
//!
//! Spec: OS Native Multi-Click (Single/Double/Triple-Click) & Long-Press Gesture
//!
//! Dùng chung cho Text Editing (double-click chọn từ, triple-click chọn dòng), File Explorer,
//! Context Menu trên touch/pen (long-press), và bất kỳ phần tử tương tác nào.
//! Mọi mốc thời gian đều đi qua [`Timestamp`] và [`TimerId`] nên unit test chạy xác định 100%.

use crate::{Effect, InputEvent, NodeId, Point, PointerButton, TimerId, Timestamp};

/// Sự kiện cử chỉ cấp cao được nhận diện từ chuỗi `PointerDown` / `PointerMoved` / `PointerUp` / `TimerFired`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapEvent {
    SingleClick { target: NodeId, position: Point },
    DoubleClick { target: NodeId, position: Point },
    TripleClick { target: NodeId, position: Point },
    LongPress { target: NodeId, position: Point },
}

/// Máy trạng thái nhận diện Click / Double-Click / Triple-Click / Long-Press.
#[derive(Debug, Clone)]
pub struct TapGesture {
    long_press_timer: TimerId,
    /// Ngưỡng thời gian tối đa giữa 2 lần click liên tiếp (mặc định 400 ms).
    multi_click_ms: u64,
    /// Thời gian giữ tối thiểu để kích hoạt Long-Press (mặc định 500 ms).
    long_press_ms: u64,
    /// Ngưỡng dịch chuyển tối đa (logical px) vẫn coi là cùng 1 điểm bấm (mặc định 6.0 px).
    move_slop_px: f64,

    active_target: Option<NodeId>,
    down_pos: Point,
    long_press_fired: bool,

    last_target: Option<NodeId>,
    last_down_time: Option<Timestamp>,
    last_down_pos: Point,
    click_count: u8,
}

impl TapGesture {
    pub const fn new(long_press_timer: TimerId) -> Self {
        Self {
            long_press_timer,
            multi_click_ms: 400,
            long_press_ms: 500,
            move_slop_px: 6.0,
            active_target: None,
            down_pos: Point { x: 0.0, y: 0.0 },
            long_press_fired: false,
            last_target: None,
            last_down_time: None,
            last_down_pos: Point { x: 0.0, y: 0.0 },
            click_count: 0,
        }
    }

    pub const fn with_thresholds(
        mut self,
        multi_click_ms: u64,
        long_press_ms: u64,
        move_slop_px: f64,
    ) -> Self {
        self.multi_click_ms = multi_click_ms;
        self.long_press_ms = long_press_ms;
        self.move_slop_px = move_slop_px;
        self
    }

    /// Số lần click liên tiếp gần nhất (`1`, `2` hoặc `3`).
    pub const fn click_count(&self) -> u8 {
        self.click_count
    }

    pub const fn is_pressing(&self) -> bool {
        self.active_target.is_some()
    }

    /// Xử lý trực tiếp 1 lượt `PointerDown` ở nút chính; trả về `(TapEvent, Vec<Effect>)`.
    /// Phát ngay `SingleClick` / `DoubleClick` / `TripleClick` trên `PointerDown` giống chuẩn macOS/Windows/Zed
    /// để người dùng kéo giữ chuột bôi đen ngay sau double/triple-click!
    pub fn pointer_down(
        &mut self,
        target: NodeId,
        position: Point,
        now: Timestamp,
    ) -> (TapEvent, Vec<Effect>) {
        let within_time = self
            .last_down_time
            .is_some_and(|prev| now.elapsed_since(prev) <= self.multi_click_ms);
        let within_slop =
            distance_sq(self.last_down_pos, position) <= self.move_slop_px * self.move_slop_px;
        let same_target = self.last_target == Some(target);

        self.click_count = if same_target && within_time && within_slop {
            match self.click_count {
                1 => 2,
                2 => 3,
                _ => 1,
            }
        } else {
            1
        };

        self.active_target = Some(target);
        self.down_pos = position;
        self.long_press_fired = false;
        self.last_target = Some(target);
        self.last_down_time = Some(now);
        self.last_down_pos = position;

        let event = match self.click_count {
            2 => TapEvent::DoubleClick { target, position },
            3 => TapEvent::TripleClick { target, position },
            _ => TapEvent::SingleClick { target, position },
        };

        let mut effects = Vec::new();
        if self.click_count == 1 && self.long_press_ms > 0 {
            effects.push(Effect::ScheduleTimer {
                id: self.long_press_timer,
                delay_ms: self.long_press_ms,
            });
        } else {
            effects.push(Effect::CancelTimer(self.long_press_timer));
        }
        (event, effects)
    }

    /// Cập nhật chuyển động con trỏ; nếu di chuyển vượt `move_slop_px` sẽ hủy hẹn giờ Long-Press.
    pub fn pointer_move(&mut self, position: Point) -> Vec<Effect> {
        if self.active_target.is_some()
            && !self.long_press_fired
            && distance_sq(self.down_pos, position) > self.move_slop_px * self.move_slop_px
        {
            self.active_target = None;
            return vec![Effect::CancelTimer(self.long_press_timer)];
        }
        Vec::new()
    }

    /// Thả nút chuột, hủy hẹn giờ Long-Press nếu đang chạy.
    pub fn pointer_up(&mut self) -> Vec<Effect> {
        if self.active_target.take().is_some() && !self.long_press_fired {
            vec![Effect::CancelTimer(self.long_press_timer)]
        } else {
            Vec::new()
        }
    }

    /// Nhận sự kiện hết giờ Long-Press.
    pub fn timer_fired(&mut self, id: TimerId) -> Option<TapEvent> {
        if id == self.long_press_timer
            && let Some(target) = self.active_target
            && !self.long_press_fired
        {
            self.long_press_fired = true;
            return Some(TapEvent::LongPress {
                target,
                position: self.down_pos,
            });
        }
        None
    }

    /// Tiện ích nhận trực tiếp `InputEvent` chuẩn.
    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
    ) -> (Option<TapEvent>, Vec<Effect>) {
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                target: Some(target),
            } => {
                let (ev, eff) = self.pointer_down(*target, *position, now);
                (Some(ev), eff)
            }
            InputEvent::PointerMoved { position, .. } => (None, self.pointer_move(*position)),
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::WindowFocused(false) => (None, self.pointer_up()),
            InputEvent::TimerFired(id) => (self.timer_fired(*id), Vec::new()),
            _ => (None, Vec::new()),
        }
    }
}

#[inline]
fn distance_sq(a: Point, b: Point) -> f64 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_single_double_triple_click_and_resets_after_timeout_or_slop() {
        let mut tap = TapGesture::new(TimerId(99));
        let target = NodeId(10);
        let p = Point { x: 50.0, y: 20.0 };

        let (e1, eff1) = tap.pointer_down(target, p, Timestamp(100));
        assert_eq!(
            e1,
            TapEvent::SingleClick {
                target,
                position: p
            }
        );
        assert!(eff1.contains(&Effect::ScheduleTimer {
            id: TimerId(99),
            delay_ms: 500
        }));

        let (e2, _) = tap.pointer_down(target, Point { x: 52.0, y: 21.0 }, Timestamp(250));
        assert!(matches!(
            e2,
            TapEvent::DoubleClick {
                target: NodeId(10),
                ..
            }
        ));

        let (e3, _) = tap.pointer_down(target, p, Timestamp(400));
        assert_eq!(
            e3,
            TapEvent::TripleClick {
                target,
                position: p
            }
        );

        // Click lần 4 quay lại SingleClick
        let (e4, _) = tap.pointer_down(target, p, Timestamp(500));
        assert_eq!(
            e4,
            TapEvent::SingleClick {
                target,
                position: p
            }
        );

        // Quá ngưỡng 400ms -> reset về SingleClick
        let (e5, _) = tap.pointer_down(target, p, Timestamp(1200));
        assert_eq!(
            e5,
            TapEvent::SingleClick {
                target,
                position: p
            }
        );

        // Dịch chuyển vượt move_slop_px -> reset về SingleClick
        let (e6, _) = tap.pointer_down(target, Point { x: 80.0, y: 20.0 }, Timestamp(1300));
        assert_eq!(
            e6,
            TapEvent::SingleClick {
                target,
                position: Point { x: 80.0, y: 20.0 }
            }
        );
    }

    #[test]
    fn recognizes_long_press_and_cancels_when_pointer_moves_or_releases() {
        let mut tap = TapGesture::new(TimerId(77));
        let target = NodeId(5);
        let p = Point { x: 10.0, y: 10.0 };

        let (_, _) = tap.pointer_down(target, p, Timestamp(0));
        // Kéo vượt slop -> hủy Long-Press
        let cancel = tap.pointer_move(Point { x: 30.0, y: 10.0 });
        assert_eq!(cancel, vec![Effect::CancelTimer(TimerId(77))]);
        assert_eq!(tap.timer_fired(TimerId(77)), None);

        // Nhấn giữ yên -> TimerFired kích hoạt LongPress!
        let (_, _) = tap.pointer_down(target, p, Timestamp(1000));
        assert_eq!(
            tap.timer_fired(TimerId(77)),
            Some(TapEvent::LongPress {
                target,
                position: p
            })
        );
        // Không bắn lặp 2 lần
        assert_eq!(tap.timer_fired(TimerId(77)), None);
    }
}
