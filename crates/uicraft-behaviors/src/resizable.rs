//! Behavior `ResizableBehavior`: Kéo vách ngăn chia panel (SplitPane / Sidebar)
//! bằng cả chuột (`DragBehavior` + Pointer Capture) lẫn bàn phím (`←/→` hoặc `↑/↓`, `Home`/`End`,
//! và `Enter` để thu gọn/mở lại panel).
//!
//! Spec: W3C WAI-ARIA APG Window Splitter Pattern

use crate::{DragBehavior, Effect, Key, NodeId, Orientation, Point, PointerButton};

#[derive(Debug, Clone)]
pub struct ResizableBehavior {
    handle_id: NodeId,
    orientation: Orientation,
    min_size: f64,
    max_size: f64,
    step: f64,
    size: f64,
    collapsible: bool,
    collapsed: bool,
    size_before_collapse: f64,
    drag_start_size: f64,
    drag: DragBehavior,
}

impl ResizableBehavior {
    pub fn new(
        handle_id: NodeId,
        orientation: Orientation,
        min_size: f64,
        max_size: f64,
        initial_size: f64,
        step: f64,
    ) -> Self {
        let clamped = initial_size.clamp(min_size, max_size);
        Self {
            handle_id,
            orientation,
            min_size,
            max_size: max_size.max(min_size),
            step: step.max(1.0),
            size: clamped,
            collapsible: true,
            collapsed: false,
            size_before_collapse: clamped,
            drag_start_size: clamped,
            drag: DragBehavior::new(),
        }
    }

    pub fn with_collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    pub fn size(&self) -> f64 {
        if self.collapsed { 0.0 } else { self.size }
    }

    pub fn min_size(&self) -> f64 {
        self.min_size
    }

    pub fn max_size(&self) -> f64 {
        self.max_size
    }

    pub fn step(&self) -> f64 {
        self.step
    }

    pub fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    pub fn pointer_down(&mut self, button: PointerButton, position: Point) -> Vec<Effect> {
        if button == PointerButton::Primary {
            self.drag_start_size = self.size();
        }
        self.drag.pointer_down(button, self.handle_id, position)
    }

    pub fn pointer_move(&mut self, position: Point) -> Vec<Effect> {
        let Some(delta) = self.drag.pointer_move(position) else {
            return Vec::new();
        };
        let total_d = match self.orientation {
            Orientation::Horizontal => delta.current.x - delta.start.x,
            Orientation::Vertical => delta.current.y - delta.start.y,
        };
        if self.collapsed && total_d > 0.0 {
            self.collapsed = false;
        }
        self.set_size(self.drag_start_size + total_d)
    }

    pub fn pointer_up(&mut self, button: PointerButton) -> Vec<Effect> {
        self.drag.pointer_up(button)
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        self.drag.cancel()
    }

    pub fn toggle_collapse(&mut self) -> Vec<Effect> {
        if !self.collapsible {
            return Vec::new();
        }
        if self.collapsed {
            self.collapsed = false;
            self.size = self
                .size_before_collapse
                .clamp(self.min_size, self.max_size);
        } else {
            self.size_before_collapse = self.size;
            self.collapsed = true;
        }
        vec![
            Effect::ValueChanged {
                target: self.handle_id,
                value: self.size(),
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn handle_key_down(&mut self, key: &Key, large_step: bool) -> Vec<Effect> {
        let step = if large_step {
            self.step * 4.0
        } else {
            self.step
        };
        match (self.orientation, key) {
            (Orientation::Horizontal, Key::ArrowRight)
            | (Orientation::Vertical, Key::ArrowDown) => {
                self.collapsed = false;
                self.set_size(self.size + step)
            }
            (Orientation::Horizontal, Key::ArrowLeft) | (Orientation::Vertical, Key::ArrowUp) => {
                self.collapsed = false;
                self.set_size(self.size - step)
            }
            (_, Key::Home) => {
                self.collapsed = false;
                self.set_size(self.min_size)
            }
            (_, Key::End) => {
                self.collapsed = false;
                self.set_size(self.max_size)
            }
            (_, Key::Enter) => self.toggle_collapse(),
            _ => Vec::new(),
        }
    }

    fn set_size(&mut self, next: f64) -> Vec<Effect> {
        let clamped = next.clamp(self.min_size, self.max_size);
        if (self.size - clamped).abs() < f64::EPSILON {
            return Vec::new();
        }
        self.size = clamped;
        vec![
            Effect::ValueChanged {
                target: self.handle_id,
                value: clamped,
            },
            Effect::RequestRedraw,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizes_by_drag_keyboard_and_collapses_on_enter() {
        let mut r = ResizableBehavior::new(
            NodeId(1),
            Orientation::Horizontal,
            160.0,
            400.0,
            220.0,
            10.0,
        );

        // Kéo sang phải 50px -> 270px.
        let down = r.pointer_down(PointerButton::Primary, Point { x: 220.0, y: 100.0 });
        assert!(down.contains(&Effect::CapturePointer(NodeId(1))));
        r.pointer_move(Point { x: 270.0, y: 100.0 });
        assert_eq!(r.size(), 270.0);
        r.pointer_up(PointerButton::Primary);

        // Nhấn Enter -> thu gọn về 0; nhấn Enter lần nữa -> khôi phục 270px!
        r.handle_key_down(&Key::Enter, false);
        assert!(r.is_collapsed());
        assert_eq!(r.size(), 0.0);

        r.handle_key_down(&Key::Enter, false);
        assert!(!r.is_collapsed());
        assert_eq!(r.size(), 270.0);
    }

    #[test]
    fn drag_past_bounds_and_outside_window_stays_synced_to_cursor() {
        let mut r = ResizableBehavior::new(
            NodeId(1),
            Orientation::Horizontal,
            160.0,
            360.0,
            220.0,
            10.0,
        );

        r.pointer_down(PointerButton::Primary, Point { x: 220.0, y: 100.0 });

        // Drag far past max_size (outside window right edge) -> clamps cleanly at 360.
        r.pointer_move(Point { x: 600.0, y: 100.0 });
        assert_eq!(r.size(), 360.0);

        // Moving back slightly while still > 360 must NOT jump away from cursor!
        r.pointer_move(Point { x: 520.0, y: 100.0 });
        assert_eq!(r.size(), 360.0);

        // Once cursor re-enters [160, 360], divider tracks 1:1 with cursor!
        r.pointer_move(Point { x: 300.0, y: 100.0 });
        assert_eq!(r.size(), 300.0);

        // Drag far past min_size (outside window left edge: x < 0) -> clamps at 160.
        r.pointer_move(Point { x: -80.0, y: 100.0 });
        assert_eq!(r.size(), 160.0);

        // Moving right while still < 160 must wait at 160 until cursor reaches 160!
        r.pointer_move(Point { x: 40.0, y: 100.0 });
        assert_eq!(r.size(), 160.0);

        r.pointer_move(Point { x: 200.0, y: 100.0 });
        assert_eq!(r.size(), 200.0);
    }
}
