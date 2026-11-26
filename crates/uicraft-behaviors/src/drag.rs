//! Behavior `DragBehavior`: Quản lý thao tác kéo thả kết hợp **Pointer Capture**.
//! Khi bắt đầu kéo, phát `Effect::CapturePointer(target)` để Adapter giữ luồng chuột
//! ngay cả khi người dùng rê chuột lệch ra ngoài biên của phần tử (rất cần cho Slider, Splitter, Scrollbar).
//!
//! Spec: W3C Pointer Events Level 3 + React Aria `useMove`

use crate::{Effect, NodeId, Point, PointerButton};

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
}

#[derive(Debug, Default, Clone)]
pub struct DragBehavior {
    session: Option<DragSession>,
}

impl DragBehavior {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_dragging(&self) -> bool {
        self.session.is_some()
    }

    pub fn dragging_target(&self) -> Option<NodeId> {
        self.session.map(|s| s.target)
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
        self.session = Some(DragSession {
            target,
            start: position,
            current: position,
        });
        vec![Effect::CapturePointer(target), Effect::RequestRedraw]
    }

    pub fn pointer_move(&mut self, position: Point) -> Option<DragDelta> {
        let session = self.session.as_mut()?;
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
        vec![
            Effect::ReleasePointer(session.target),
            Effect::RequestRedraw,
        ]
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        let Some(session) = self.session.take() else {
            return Vec::new();
        };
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
        assert!(drag.cancel().is_empty());
    }
}
