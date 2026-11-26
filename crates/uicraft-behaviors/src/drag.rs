//! Behavior `DragBehavior`: Quản lý thao tác kéo thả kết hợp **Pointer Capture**.
//! Khi bắt đầu kéo, phát `Effect::CapturePointer(target)` để Adapter giữ luồng chuột
//! ngay cả khi người dùng rê chuột lệch ra ngoài biên của phần tử (rất cần cho Slider, Splitter, Scrollbar).
//!
//! Spec: W3C Pointer Events Level 3 + React Aria `useMove`

use crate::{Effect, Key, NodeId, Point, PointerButton};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragDelta {
    pub target: NodeId,
    pub start: Point,
    pub current: Point,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Debug, Clone, Copy)]
struct DragSession {
    target: NodeId,
    start: Point,
    current: Point,
    active: bool,
}

#[derive(Debug, Default, Clone)]
pub struct DragBehavior {
    session: Option<DragSession>,
    /// Ngưỡng dịch chuyển tối thiểu (logical px) trước khi kích hoạt kéo (hysteresis).
    /// Mặc định `0.0` (kích hoạt ngay khi nhấn để tương thích ngược 100%).
    threshold: f64,
    /// Đánh dấu phiên kéo gần nhất đã bị hủy bằng `cancel()` hoặc phím `Escape`.
    cancelled: bool,
}

impl DragBehavior {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cấu hình ngưỡng trượt tối thiểu (hysteresis, đơn vị logical px) theo W3C Pointer Events L3
    /// & React Aria `useMove` để tránh nhầm thao tác click nhẹ thành drag.
    pub fn with_threshold(mut self, px: f64) -> Self {
        self.threshold = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    pub fn threshold(&self) -> f64 {
        self.threshold
    }

    /// Trả `true` khi thao tác kéo đã vượt ngưỡng `threshold` và đang hoạt động.
    pub fn is_dragging(&self) -> bool {
        self.session.is_some_and(|s| s.active)
    }

    /// Trả `true` khi con trỏ đã nhấn xuống nhưng chưa vượt ngưỡng `threshold`.
    pub fn is_pending(&self) -> bool {
        self.session.is_some_and(|s| !s.active)
    }

    /// Trả `true` nếu phiên kéo gần nhất bị hủy qua [`Self::cancel`] hoặc phím `Escape`.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn dragging_target(&self) -> Option<NodeId> {
        self.session.filter(|s| s.active).map(|s| s.target)
    }

    pub fn pointer_down(
        &mut self,
        button: PointerButton,
        target: NodeId,
        position: Point,
    ) -> Vec<Effect> {
        if button != PointerButton::Primary {
            return Vec::new();
        }
        self.cancelled = false;
        let active = self.threshold <= 0.0;
        self.session = Some(DragSession {
            target,
            start: position,
            current: position,
            active,
        });
        vec![Effect::CapturePointer(target), Effect::RequestRedraw]
    }

    pub fn pointer_move(&mut self, position: Point) -> Option<DragDelta> {
        let session = self.session.as_mut()?;
        if !session.active {
            let dist = (position.x - session.start.x).hypot(position.y - session.start.y);
            if dist < self.threshold {
                return None;
            }
            session.active = true;
        }
        let dx = position.x - session.current.x;
        let dy = position.y - session.current.y;
        session.current = position;
        Some(DragDelta {
            target: session.target,
            start: session.start,
            current: position,
            dx,
            dy,
        })
    }

    pub fn pointer_up(&mut self, button: PointerButton) -> Vec<Effect> {
        if button != PointerButton::Primary {
            return Vec::new();
        }
        let Some(session) = self.session.take() else {
            return Vec::new();
        };
        self.cancelled = false;
        vec![
            Effect::ReleasePointer(session.target),
            Effect::RequestRedraw,
        ]
    }

    /// Hủy kéo khi người dùng nhấn `Escape` (W3C Pointer Events L3 / React Aria `useMove`).
    pub fn handle_key_down(&mut self, key: &Key) -> Vec<Effect> {
        if matches!(key, Key::Escape) {
            self.cancel()
        } else {
            Vec::new()
        }
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        let Some(session) = self.session.take() else {
            return Vec::new();
        };
        self.cancelled = true;
        vec![
            Effect::ReleasePointer(session.target),
            Effect::RequestRedraw,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_captures_moves_and_releases_pointer() {
        let mut drag = DragBehavior::new();

        let down = drag.pointer_down(
            PointerButton::Primary,
            NodeId(7),
            Point { x: 100.0, y: 200.0 },
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(7))));
        assert!(drag.is_dragging());

        let delta = drag
            .pointer_move(Point { x: 145.0, y: 500.0 })
            .expect("Phải có DragDelta");
        assert_eq!(delta.target, NodeId(7));
        assert_eq!(delta.dx, 45.0);
        assert_eq!(delta.dy, 300.0);

        let up = drag.pointer_up(PointerButton::Primary);
        assert!(up.contains(&Effect::ReleasePointer(NodeId(7))));
        assert!(!drag.is_dragging());
    }

    #[test]
    fn ignores_secondary_button_and_cancel_releases_pointer() {
        let mut drag = DragBehavior::new();
        assert!(
            drag.pointer_down(PointerButton::Secondary, NodeId(7), Point::default())
                .is_empty()
        );
        assert!(!drag.is_dragging());

        drag.pointer_down(PointerButton::Primary, NodeId(7), Point::default());
        assert_eq!(
            drag.cancel(),
            vec![Effect::ReleasePointer(NodeId(7)), Effect::RequestRedraw]
        );
        assert!(!drag.is_dragging());
        assert!(drag.is_cancelled());
        assert!(drag.cancel().is_empty());
    }

    #[test]
    fn drag_hysteresis_threshold_ignores_jitter_and_activates_once_exceeded() {
        let mut drag = DragBehavior::new().with_threshold(5.0);
        assert_eq!(drag.threshold(), 5.0);

        let down = drag.pointer_down(
            PointerButton::Primary,
            NodeId(9),
            Point { x: 100.0, y: 100.0 },
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(9))));
        assert!(drag.is_pending());
        assert!(!drag.is_dragging());
        assert_eq!(drag.dragging_target(), None);

        // Di chuyển < 5px (sqrt(3^2 + 3^2) = 4.24 < 5.0) -> không phát DragDelta.
        assert!(drag.pointer_move(Point { x: 103.0, y: 103.0 }).is_none());
        assert!(drag.is_pending());
        assert!(!drag.is_dragging());

        // Vượt ngưỡng 5px (sqrt(3^2 + 4^2) = 5.0) -> kích hoạt kéo với delta chuẩn từ start!
        let delta = drag
            .pointer_move(Point { x: 103.0, y: 104.0 })
            .expect("Vượt ngưỡng threshold phải bắt đầu drag");
        assert!(drag.is_dragging());
        assert!(!drag.is_pending());
        assert_eq!(drag.dragging_target(), Some(NodeId(9)));
        assert_eq!(delta.dx, 3.0);
        assert_eq!(delta.dy, 4.0);

        // Nhả chuột kết thúc kéo bình thường -> is_cancelled = false.
        let up = drag.pointer_up(PointerButton::Primary);
        assert!(up.contains(&Effect::ReleasePointer(NodeId(9))));
        assert!(!drag.is_dragging());
        assert!(!drag.is_cancelled());
    }

    #[test]
    fn drag_escape_key_cancels_active_and_pending_sessions() {
        let mut drag = DragBehavior::new().with_threshold(6.0);
        drag.pointer_down(
            PointerButton::Primary,
            NodeId(12),
            Point { x: 10.0, y: 10.0 },
        );
        // Phím khác Escape không hủy kéo.
        assert!(drag.handle_key_down(&Key::Enter).is_empty());
        assert!(drag.is_pending());

        // Escape hủy ngay kể cả khi đang pending và giải phóng Pointer Capture.
        let esc = drag.handle_key_down(&Key::Escape);
        assert_eq!(
            esc,
            vec![Effect::ReleasePointer(NodeId(12)), Effect::RequestRedraw]
        );
        assert!(drag.is_cancelled());
        assert!(!drag.is_pending());
        assert!(!drag.is_dragging());

        // Bắt đầu kéo mới phải xóa cờ cancelled cũ.
        drag.pointer_down(
            PointerButton::Primary,
            NodeId(12),
            Point { x: 20.0, y: 20.0 },
        );
        assert!(!drag.is_cancelled());
        let _ = drag.pointer_move(Point { x: 30.0, y: 20.0 }).unwrap();
        assert!(drag.is_dragging());

        let esc2 = drag.handle_key_down(&Key::Escape);
        assert!(esc2.contains(&Effect::ReleasePointer(NodeId(12))));
        assert!(drag.is_cancelled());
        assert!(!drag.is_dragging());
    }
}
