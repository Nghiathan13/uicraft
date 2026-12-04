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
    primary_at_end: bool,
    min_size: f64,
    max_size: f64,
    available_size: f64,
    step: f64,
    size: f64,
    collapsible: bool,
    collapsed: bool,
    size_before_collapse: f64,
    drag_start_size: f64,
    drag_start_collapsed: bool,
    drag_start_expanded_size: f64,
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
        let max_size = max_size.max(min_size);
        let clamped = initial_size.clamp(min_size, max_size);
        Self {
            handle_id,
            orientation,
            primary_at_end: false,
            min_size,
            max_size,
            available_size: f64::INFINITY,
            step: step.max(1.0),
            size: clamped,
            collapsible: true,
            collapsed: false,
            size_before_collapse: clamped,
            drag_start_size: clamped,
            drag_start_collapsed: false,
            drag_start_expanded_size: clamped,
            drag: DragBehavior::new(),
        }
    }

    pub fn with_collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        if !collapsible && self.collapsed {
            self.collapsed = false;
            self.size = self
                .size_before_collapse
                .clamp(self.min_size, self.max_size);
        }
        self
    }

    /// Track the size of the bottom or right pane of the split.
    pub fn with_primary_at_end(mut self) -> Self {
        self.primary_at_end = true;
        self
    }

    pub fn size(&self) -> f64 {
        if self.collapsed {
            0.0
        } else {
            self.expanded_size()
        }
    }

    pub fn min_size(&self) -> f64 {
        self.min_size
    }

    pub fn max_size(&self) -> f64 {
        self.max_size.min(self.available_size)
    }

    /// Apply a layout limit while keeping the last user-selected size for a larger viewport.
    pub fn set_available_size(&mut self, available_size: f64) {
        self.available_size = available_size.max(self.min_size);
    }

    pub fn step(&self) -> f64 {
        self.step
    }

    pub fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn is_collapsible(&self) -> bool {
        self.collapsible
    }

    pub fn is_primary_at_end(&self) -> bool {
        self.primary_at_end
    }

    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// `true` khi đã nhấn xuống nhưng chưa vượt ngưỡng kéo (cần route `PointerMoved` để bắt đầu).
    pub fn is_pending(&self) -> bool {
        self.drag.is_pending()
    }

    /// Đặt ngưỡng bắt đầu kéo (px). `0.0` = bám con trỏ ngay từ pixel đầu (handle resize).
    pub fn with_drag_threshold(mut self, px: f64) -> Self {
        self.drag = self.drag.with_threshold(px);
        self
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    pub fn pointer_down(&mut self, button: PointerButton, position: Point) -> Vec<Effect> {
        if self.drag.is_dragging() || self.drag.is_pending() {
            return Vec::new();
        }
        if button == PointerButton::Primary {
            self.drag_start_size = self.size();
            self.drag_start_collapsed = self.collapsed;
            self.drag_start_expanded_size = self.size;
        }
        self.drag.pointer_down(button, self.handle_id, position)
    }

    pub fn pointer_move(&mut self, position: Point) -> Vec<Effect> {
        let Some(delta) = self.drag.pointer_move(position) else {
            return Vec::new();
        };
        let travel = match self.orientation {
            Orientation::Horizontal => delta.current.x - delta.start.x,
            Orientation::Vertical => delta.current.y - delta.start.y,
        };
        let size_delta = self.size_delta(travel);
        let was_collapsed = self.collapsed;
        if self.collapsed && size_delta > 0.0 {
            self.collapsed = false;
        }
        if self.collapsed {
            return Vec::new();
        }
        self.set_size_internal(self.drag_start_size + size_delta, was_collapsed)
    }

    pub fn pointer_up(&mut self, button: PointerButton) -> Vec<Effect> {
        self.drag.pointer_up(button)
    }

    /// Commit the release position even when the window system coalesces the last move.
    pub fn pointer_up_at(&mut self, button: PointerButton, position: Point) -> Vec<Effect> {
        if button != PointerButton::Primary || !self.drag.is_dragging() {
            return self.pointer_up(button);
        }
        let mut effects = self.pointer_move(position);
        for effect in self.pointer_up(button) {
            if !effects.contains(&effect) {
                effects.push(effect);
            }
        }
        effects
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        self.drag.cancel()
    }

    /// Cancels an active drag (e.g. `Escape`) and restores the pre-drag size & collapsed state.
    pub fn cancel_and_restore(&mut self) -> Vec<Effect> {
        if !self.drag.is_dragging() && !self.drag.is_pending() {
            return Vec::new();
        }
        let prev_size = self.size();
        let prev_collapsed = self.collapsed;
        let mut effects = self.drag.cancel();
        self.collapsed = self.drag_start_collapsed;
        self.size = self
            .drag_start_expanded_size
            .clamp(self.min_size, self.max_size);
        let next_size = self.size();
        if (next_size - prev_size).abs() >= f64::EPSILON || self.collapsed != prev_collapsed {
            effects.push(Effect::ValueChanged {
                target: self.handle_id,
                value: next_size,
            });
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
        }
        effects
    }

    /// Clamps and sets the primary pane size, uncollapsing on positive values or collapsing on `<= 0.0` when collapsible.
    pub fn set_size_clamped(&mut self, next: f64) -> Vec<Effect> {
        if !next.is_finite() {
            return Vec::new();
        }
        if next <= 0.0 && self.collapsible {
            if self.collapsed {
                return Vec::new();
            }
            self.size_before_collapse = self.size;
            self.collapsed = true;
            return vec![
                Effect::ValueChanged {
                    target: self.handle_id,
                    value: 0.0,
                },
                Effect::RequestRedraw,
            ];
        }
        let was_collapsed = self.collapsed;
        self.collapsed = false;
        self.set_size_internal(next, was_collapsed)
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
        let travel = if large_step {
            self.step * 4.0
        } else {
            self.step
        };
        let step = self.size_delta(travel);
        match (self.orientation, key) {
            (Orientation::Horizontal, Key::ArrowRight)
            | (Orientation::Vertical, Key::ArrowDown) => {
                self.uncollapse_and_set(self.expanded_size() + step)
            }
            (Orientation::Horizontal, Key::ArrowLeft) | (Orientation::Vertical, Key::ArrowUp) => {
                self.uncollapse_and_set(self.expanded_size() - step)
            }
            (_, Key::Home) => self.uncollapse_and_set(self.min_size),
            (_, Key::End) => self.uncollapse_and_set(self.max_size()),
            (_, Key::Enter) => self.toggle_collapse(),
            _ => Vec::new(),
        }
    }

    fn size_delta(&self, travel: f64) -> f64 {
        if self.primary_at_end { -travel } else { travel }
    }

    fn expanded_size(&self) -> f64 {
        self.size.min(self.max_size())
    }

    fn uncollapse_and_set(&mut self, next: f64) -> Vec<Effect> {
        let was_collapsed = self.collapsed;
        self.collapsed = false;
        self.set_size_internal(next, was_collapsed)
    }

    fn set_size_internal(&mut self, next: f64, was_collapsed: bool) -> Vec<Effect> {
        if !next.is_finite() {
            if was_collapsed {
                self.collapsed = true;
            }
            return Vec::new();
        }
        let clamped = next.clamp(self.min_size, self.max_size());
        let size_changed = (self.expanded_size() - clamped).abs() >= f64::EPSILON;
        if !was_collapsed && !size_changed {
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
    fn trailing_primary_pane_shrinks_when_the_divider_moves_toward_it() {
        let mut r =
            ResizableBehavior::new(NodeId(1), Orientation::Vertical, 120.0, 460.0, 300.0, 16.0)
                .with_primary_at_end();

        r.pointer_down(PointerButton::Primary, Point { x: 0.0, y: 350.0 });
        r.pointer_move(Point { x: 0.0, y: 390.0 });
        assert_eq!(r.size(), 260.0);
        r.pointer_move(Point { x: 0.0, y: 320.0 });
        assert_eq!(r.size(), 330.0);
        r.pointer_up(PointerButton::Primary);

        r.handle_key_down(&Key::ArrowDown, false);
        assert_eq!(r.size(), 314.0);
        r.handle_key_down(&Key::ArrowUp, false);
        assert_eq!(r.size(), 330.0);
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

    #[test]
    fn release_commits_its_own_position_without_restarting_an_active_drag() {
        let handle = NodeId(1);
        let mut r =
            ResizableBehavior::new(handle, Orientation::Horizontal, 100.0, 400.0, 220.0, 10.0);
        r.pointer_down(PointerButton::Primary, Point { x: 225.0, y: 20.0 });
        r.pointer_move(Point { x: 310.0, y: 60.0 });
        assert!(
            r.pointer_down(PointerButton::Primary, Point { x: 310.0, y: 60.0 })
                .is_empty()
        );
        assert!(
            r.pointer_up_at(PointerButton::Secondary, Point { x: 80.0, y: -10.0 })
                .is_empty()
        );
        assert!(r.is_dragging());
        let release = r.pointer_up_at(PointerButton::Primary, Point { x: 275.0, y: -20.0 });
        assert_eq!(r.size(), 270.0);
        assert!(release.contains(&Effect::ValueChanged {
            target: handle,
            value: 270.0
        }));
        assert!(release.contains(&Effect::ReleasePointer(handle)));
        assert!(!r.is_dragging());
    }

    #[test]
    fn uncollapses_with_value_changed_even_when_at_min_or_max_and_supports_set_size_clamped() {
        let mut r = ResizableBehavior::new(
            NodeId(1),
            Orientation::Horizontal,
            120.0,
            360.0,
            120.0,
            15.0,
        );
        assert!(r.is_collapsible());

        // Collapse at min_size, then press Home -> uncollapses and emits ValueChanged(120.0).
        r.handle_key_down(&Key::Enter, false);
        assert!(r.is_collapsed());
        assert_eq!(r.size(), 0.0);

        let home_eff = r.handle_key_down(&Key::Home, false);
        assert!(!r.is_collapsed());
        assert_eq!(r.size(), 120.0);
        assert_eq!(
            home_eff,
            vec![
                Effect::ValueChanged {
                    target: NodeId(1),
                    value: 120.0
                },
                Effect::RequestRedraw,
            ]
        );

        // Collapse at max_size, then press End -> uncollapses and emits ValueChanged(360.0).
        r.handle_key_down(&Key::End, false);
        assert_eq!(r.size(), 360.0);
        r.handle_key_down(&Key::Enter, false);
        assert!(r.is_collapsed());

        let end_eff = r.handle_key_down(&Key::End, false);
        assert!(!r.is_collapsed());
        assert_eq!(r.size(), 360.0);
        assert_eq!(
            end_eff,
            vec![
                Effect::ValueChanged {
                    target: NodeId(1),
                    value: 360.0
                },
                Effect::RequestRedraw,
            ]
        );

        // set_size_clamped handles non-finite guards, collapsing at <= 0, and uncollapsing.
        assert!(r.set_size_clamped(f64::NAN).is_empty());
        assert!(r.set_size_clamped(f64::INFINITY).is_empty());

        let collapse_eff = r.set_size_clamped(0.0);
        assert!(r.is_collapsed());
        assert_eq!(r.size(), 0.0);
        assert!(collapse_eff.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 0.0,
        }));
        assert!(r.set_size_clamped(-10.0).is_empty());

        let restore_eff = r.set_size_clamped(200.0);
        assert!(!r.is_collapsed());
        assert_eq!(r.size(), 200.0);
        assert_eq!(
            restore_eff,
            vec![
                Effect::ValueChanged {
                    target: NodeId(1),
                    value: 200.0,
                },
                Effect::RequestRedraw,
            ]
        );
    }

    #[test]
    fn cancel_and_restore_reverts_drag_size_and_collapsed_state() {
        let mut r = ResizableBehavior::new(
            NodeId(7),
            Orientation::Horizontal,
            120.0,
            360.0,
            220.0,
            15.0,
        );
        // No-op when not dragging.
        assert!(r.cancel_and_restore().is_empty());

        // Drag from 220 -> 300, then cancel_and_restore -> restores 220 + ValueChanged + ReleasePointer.
        r.pointer_down(PointerButton::Primary, Point { x: 220.0, y: 20.0 });
        r.pointer_move(Point { x: 300.0, y: 20.0 });
        assert_eq!(r.size(), 300.0);

        let restored = r.cancel_and_restore();
        assert!(!r.is_dragging());
        assert_eq!(r.size(), 220.0);
        assert!(restored.contains(&Effect::ReleasePointer(NodeId(7))));
        assert!(restored.contains(&Effect::ValueChanged {
            target: NodeId(7),
            value: 220.0,
        }));
        assert!(restored.contains(&Effect::RequestRedraw));

        // Collapse (pre-collapse = 220), drag open to 180, then cancel_and_restore -> back to collapsed + 220 saved.
        r.toggle_collapse();
        assert!(r.is_collapsed());
        r.pointer_down(PointerButton::Primary, Point { x: 0.0, y: 20.0 });
        r.pointer_move(Point { x: 180.0, y: 20.0 });
        assert!(!r.is_collapsed());
        assert_eq!(r.size(), 180.0);

        let restored_collapsed = r.cancel_and_restore();
        assert!(r.is_collapsed());
        assert_eq!(r.size(), 0.0);
        assert!(restored_collapsed.contains(&Effect::ValueChanged {
            target: NodeId(7),
            value: 0.0,
        }));
        r.toggle_collapse();
        assert!(!r.is_collapsed());
        assert_eq!(r.size(), 220.0);
    }

    #[test]
    fn drag_tracks_the_cursor_exactly_across_subpixel_moves_and_reversals() {
        let mut r =
            ResizableBehavior::new(NodeId(1), Orientation::Vertical, 100.0, 300.0, 200.0, 16.0);
        r.pointer_down(PointerButton::Primary, Point { x: 0.0, y: 0.0 });

        // 200 lần move dưới 1px: tổng phải đúng bằng quãng đường con trỏ (không trôi/dồn).
        let mut y = 0.0;
        for _ in 0..200 {
            y += 0.37;
            r.pointer_move(Point { x: 0.0, y });
        }
        assert!(
            (r.size() - (200.0 + y)).abs() < 1e-9,
            "size={} expected={}",
            r.size(),
            200.0 + y
        );

        // Kẹp ở max, đảo chiều phải bám lại ngay (dùng mốc tuyệt đối, không dính clamp).
        r.pointer_move(Point {
            x: 0.0,
            y: 10_000.0,
        });
        assert_eq!(r.size(), 300.0);
        r.pointer_move(Point { x: 0.0, y: 50.0 });
        assert!((r.size() - 250.0).abs() < 1e-9, "size={}", r.size());

        // Quãng đường âm không được xuống dưới min.
        r.pointer_move(Point { x: 0.0, y: -500.0 });
        assert_eq!(r.size(), 100.0);
    }
}
