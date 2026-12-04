//! Primitive `Slider`: Ghép `DragBehavior` + điều hướng bàn phím (`←/→/↑/↓/PageUp/PageDown/Home/End`)
//! và `SemanticAction` (`Focus`/`Increment`/`Decrement`/`SetValue`), hỗ trợ cả `Horizontal` & `Vertical` và `disabled`.
//! Sử dụng Pointer Capture để kéo mượt kể cả khi con trỏ chuột rời khỏi thanh trượt.
//!
//! Spec: W3C WAI-ARIA APG Slider Pattern

use uicraft_behaviors::{
    DragBehavior, Effect, InputEvent, Key, NodeId, Orientation, Point, PointerButton, Rect,
    SemanticAction,
};

#[derive(Debug, Clone)]
pub struct Slider {
    id: NodeId,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
    value: f64,
    pointer_value: Option<f64>,
    orientation: Orientation,
    disabled: bool,
    focused: bool,
    drag: DragBehavior,
}

impl Slider {
    pub fn new(id: NodeId, min: f64, max: f64, step: f64, initial: f64) -> Self {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let mut slider = Self {
            id,
            min,
            max,
            step: step.max(0.0001),
            value: min,
            pointer_value: None,
            orientation: Orientation::Horizontal,
            disabled: false,
            focused: false,
            drag: DragBehavior::new().with_threshold(4.0),
        };
        slider.value = slider.clamp_and_snap(initial);
        slider
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            let _ = self.set_disabled(true);
        } else {
            self.disabled = false;
        }
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let mut eff = self.set_focused(false);
            eff.extend(self.cancel_pointer());
            eff
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn min(&self) -> f64 {
        self.min
    }

    pub const fn max(&self) -> f64 {
        self.max
    }

    pub const fn step(&self) -> f64 {
        self.step
    }

    /// The value shown by the thumb, including reversible feedback during a pointer gesture.
    pub const fn value(&self) -> f64 {
        match self.pointer_value {
            Some(value) => value,
            None => self.value,
        }
    }

    /// The last accepted value. `Effect::ValueChanged` reports changes to this value.
    pub const fn committed_value(&self) -> f64 {
        self.value
    }

    /// Tỷ lệ `0.0..=1.0` dùng để Adapter vẽ phần thanh đã kéo và vị trí nút tròn (thumb).
    pub fn fraction(&self) -> f64 {
        if (self.max - self.min).abs() < f64::EPSILON {
            0.0
        } else {
            ((self.value() - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        }
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether a press or an active drag holds the pointer.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_pending() || self.drag.is_dragging()
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if focused && self.disabled {
            return Vec::new();
        }
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else {
            let mut effects = self.cancel_pointer();
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    fn clamp_and_snap(&self, raw: f64) -> f64 {
        if !raw.is_finite() {
            return self.value;
        }
        let clamped = raw.clamp(self.min, self.max);
        let steps = ((clamped - self.min) / self.step).round();
        let snapped = (self.min + steps * self.step).clamp(self.min, self.max);
        if self.max - clamped < (clamped - snapped).abs() {
            self.max
        } else {
            snapped
        }
    }

    /// Programmatically set the slider value (clamped to `min..=max` and snapped to `step`).
    /// User interaction events are blocked separately when `self.disabled` is true.
    pub fn set_value(&mut self, next: f64) -> Vec<Effect> {
        if !next.is_finite() {
            return Vec::new();
        }
        let mut effects = self.cancel_pointer();
        let snapped = self.clamp_and_snap(next);
        if (self.value - snapped).abs() < f64::EPSILON {
            return effects;
        }
        self.value = snapped;
        effects.push(Effect::ValueChanged {
            target: self.id,
            value: snapped,
        });
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn move_by_steps(&mut self, steps: f64) -> Vec<Effect> {
        let step_span = (self.max - self.min) / self.step;
        let rounded = step_span.round();
        let last = if (step_span - rounded).abs() <= f64::EPSILON * step_span.max(1.0) * 4.0 {
            rounded
        } else {
            step_span.ceil()
        };
        let current = if self.value == self.max {
            last
        } else {
            ((self.value - self.min) / self.step).round()
        };
        self.set_value(if current + steps >= last {
            self.max
        } else {
            self.min + (current + steps) * self.step
        })
    }

    fn cancel_pointer(&mut self) -> Vec<Effect> {
        self.pointer_value = None;
        self.drag.cancel()
    }

    fn on_axis(&self, point: Point) -> Point {
        match self.orientation {
            Orientation::Horizontal => Point { x: point.x, y: 0.0 },
            Orientation::Vertical => Point { x: 0.0, y: point.y },
        }
    }

    fn value_from_point(&self, point: Point, track_rect: Rect) -> f64 {
        let ratio = match self.orientation {
            Orientation::Horizontal => {
                if track_rect.width <= 0.0 {
                    return self.value;
                }
                ((point.x - track_rect.x) / track_rect.width).clamp(0.0, 1.0)
            }
            Orientation::Vertical => {
                if track_rect.height <= 0.0 {
                    return self.value;
                }
                1.0 - ((point.y - track_rect.y) / track_rect.height).clamp(0.0, 1.0)
            }
        };
        self.min + ratio * (self.max - self.min)
    }

    /// Handle events when the track also defines the pointer target.
    pub fn handle_event(&mut self, event: &InputEvent, track_rect: Rect) -> Vec<Effect> {
        self.handle_event_with_bounds(event, track_rect, track_rect)
    }

    /// Handle events with separate geometry for the track and the full pointer target.
    pub fn handle_event_with_bounds(
        &mut self,
        event: &InputEvent,
        track_rect: Rect,
        bounds: Rect,
    ) -> Vec<Effect> {
        if let InputEvent::WindowFocused(false) = event {
            return self.cancel_pointer();
        }
        if self.disabled {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.id) {
                    let mut effects = self.set_focused(true);
                    effects.extend(self.drag.pointer_down(
                        *button,
                        self.id,
                        self.on_axis(*position),
                    ));
                    self.pointer_value =
                        Some(self.clamp_and_snap(self.value_from_point(*position, track_rect)));
                    effects
                } else {
                    self.set_focused(false)
                }
            }

            InputEvent::PointerMoved { position, .. } => {
                let dragging = self.drag.pointer_move(self.on_axis(*position)).is_some();
                if dragging || self.drag.is_pending() {
                    let next = (dragging || bounds.contains(*position))
                        .then(|| self.clamp_and_snap(self.value_from_point(*position, track_rect)));
                    if self.pointer_value != next {
                        self.pointer_value = next;
                        return vec![Effect::RequestRedraw];
                    }
                }
                Vec::new()
            }

            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
                ..
            } if self.is_dragging() => {
                let next = if self.drag.is_dragging() {
                    self.pointer_value
                } else if bounds.contains(*position) {
                    Some(self.value_from_point(*position, track_rect))
                } else {
                    None
                };
                self.pointer_value = None;
                let mut effects = self.drag.pointer_up(PointerButton::Primary);
                if let Some(next) = next {
                    for effect in self.set_value(next) {
                        if !effects.contains(&effect) {
                            effects.push(effect);
                        }
                    }
                }
                effects
            }

            InputEvent::KeyDown { key, modifiers, .. }
                if self.focused && !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
            {
                let large_steps = ((self.max - self.min) / self.step / 10.0).round().max(1.0);
                match key {
                    Key::Escape => self.cancel_pointer(),
                    Key::ArrowRight | Key::ArrowUp => self.move_by_steps(1.0),
                    Key::ArrowLeft | Key::ArrowDown => self.move_by_steps(-1.0),
                    Key::PageUp => self.move_by_steps(large_steps),
                    Key::PageDown => self.move_by_steps(-large_steps),
                    Key::Home => self.set_value(self.min),
                    Key::End => self.set_value(self.max),
                    _ => Vec::new(),
                }
            }

            InputEvent::SemanticAction { target, action } if *target == self.id => match *action {
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::Increment => self.move_by_steps(1.0),
                SemanticAction::Decrement => self.move_by_steps(-1.0),
                SemanticAction::SetValue(v) => self.set_value(v),
                _ => Vec::new(),
            },

            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn slider_drags_outside_vertical_bounds_with_pointer_capture() {
        let track = Rect {
            x: 100.0,
            y: 200.0,
            width: 200.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 5.0, 20.0);

        // Bấm giữa thanh trượt (x=200 -> 50%).
        let down = slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 210.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            track,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(1))));
        assert!(
            !down
                .iter()
                .any(|effect| matches!(effect, Effect::ValueChanged { .. }))
        );
        assert_eq!(slider.value(), 50.0);
        assert_eq!(slider.committed_value(), 20.0);

        // Rê chuột ra tận y=500 (ngoài track rất xa) và x=250 (75%) -> vẫn kéo mượt!
        let moved = slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 250.0, y: 500.0 },
                target: Some(NodeId(1)),
            },
            track,
        );
        assert_eq!(moved, [Effect::RequestRedraw]);
        assert_eq!(slider.value(), 75.0);
        assert_eq!(slider.committed_value(), 20.0);

        // Thả chuột -> nhả pointer capture.
        let up = slider.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 250.0, y: 500.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            track,
        );
        assert!(up.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(up.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 75.0,
        }));
        assert_eq!(slider.committed_value(), 75.0);
        assert!(!slider.is_dragging());
    }

    #[test]
    fn slider_supports_keyboard_stepping() {
        let track = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 10.0, 50.0);
        slider.set_focused(true);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowRight,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 60.0);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::Home,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 0.0);
    }

    #[test]
    fn slider_steps_to_and_from_an_unaligned_maximum() {
        let id = NodeId(1);
        let track = Rect::default();
        let mut slider = Slider::new(id, 0.0, 10.0, 3.0, 9.0);
        slider.set_focused(true);
        for (key, value) in [
            (Key::End, 10.0),
            (Key::ArrowLeft, 9.0),
            (Key::ArrowRight, 10.0),
            (Key::Home, 0.0),
        ] {
            slider.handle_event(
                &InputEvent::KeyDown {
                    key,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                track,
            );
            assert_eq!(slider.committed_value(), value);
        }
        slider.handle_event(
            &InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::SetValue(10.0),
            },
            track,
        );
        assert_eq!(slider.committed_value(), slider.max());
        slider.handle_event(
            &InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::Decrement,
            },
            track,
        );
        assert_eq!(slider.committed_value(), 9.0);

        let mut fractional = Slider::new(id, 0.1, 0.4, 0.1, 0.4);
        fractional.move_by_steps(-1.0);
        assert!((fractional.committed_value() - 0.3).abs() < 1e-12);
    }

    #[test]
    fn slider_clamps_out_of_range_drag_and_releases_on_window_blur() {
        let track = Rect {
            x: 100.0,
            y: 50.0,
            width: 200.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 1.0, 50.0);
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 60.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            track,
        );

        // Kéo vượt xa bên phải -> clamp về 100.0.
        slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 999.0, y: 60.0 },
                target: Some(NodeId(1)),
            },
            track,
        );
        assert_eq!(slider.value(), 100.0);

        // Mất focus cửa sổ giữa lúc kéo -> tự nhả ReleasePointer.
        let blur = slider.handle_event(&InputEvent::WindowFocused(false), track);
        assert!(blur.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(!slider.is_dragging());
        assert_eq!(slider.value(), 50.0);
    }

    #[test]
    fn slider_supports_page_end_keys_and_ignores_modifier_chords() {
        let track = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 5.0, 20.0);
        slider.set_focused(true);

        // PageUp jumps by ((max - min) / 10).max(step) = 10.0.
        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::PageUp,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 30.0);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::PageDown,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 20.0);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::End,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 100.0);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 95.0);

        // Modifier chords must not change value.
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
            let eff = slider.handle_event(
                &InputEvent::KeyDown {
                    key: Key::ArrowLeft,
                    repeat: false,
                    modifiers,
                },
                track,
            );
            assert!(eff.is_empty());
            assert_eq!(slider.value(), 95.0);
        }
    }

    #[test]
    fn disabled_slider_blocks_interaction_and_set_disabled_cancels_drag_and_focus() {
        let track = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(4), 0.0, 100.0, 5.0, 40.0);
        assert!(
            slider
                .set_focused(true)
                .contains(&Effect::SetFocus(NodeId(4)))
        );

        // Start dragging, then disable -> must cancel drag and clear focus.
        let down = slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 100.0, y: 10.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(4)),
            },
            track,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(4))));
        assert!(slider.is_dragging());
        assert_eq!(slider.value(), 50.0);

        let disabled_eff = slider.set_disabled(true);
        assert!(disabled_eff.contains(&Effect::ReleasePointer(NodeId(4))));
        assert!(disabled_eff.contains(&Effect::ClearFocus));
        assert!(disabled_eff.contains(&Effect::RequestRedraw));
        assert!(slider.is_disabled());
        assert!(!slider.is_focused());
        assert!(!slider.is_dragging());

        // Disabled slider cannot be focused and ignores pointer, keyboard, and semantic actions.
        assert!(slider.set_focused(true).is_empty());
        assert!(
            slider
                .handle_event(
                    &InputEvent::PointerDown {
                        position: Point { x: 180.0, y: 10.0 },
                        button: PointerButton::Primary,
                        target: Some(NodeId(4)),
                    },
                    track,
                )
                .is_empty()
        );
        assert!(
            slider
                .handle_event(
                    &InputEvent::KeyDown {
                        key: Key::ArrowRight,
                        repeat: false,
                        modifiers: Modifiers::default(),
                    },
                    track,
                )
                .is_empty()
        );
        for action in [
            SemanticAction::Focus,
            SemanticAction::Increment,
            SemanticAction::Decrement,
            SemanticAction::SetValue(80.0),
        ] {
            assert!(
                slider
                    .handle_event(
                        &InputEvent::SemanticAction {
                            target: NodeId(4),
                            action,
                        },
                        track,
                    )
                    .is_empty()
            );
        }
        assert_eq!(slider.value(), 40.0);

        // Re-enabling allows interaction again.
        assert!(slider.set_disabled(false).contains(&Effect::RequestRedraw));
        let inc = slider.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(4),
                action: SemanticAction::Increment,
            },
            track,
        );
        assert!(inc.contains(&Effect::ValueChanged {
            target: NodeId(4),
            value: 45.0,
        }));
        assert_eq!(slider.value(), 45.0);
    }

    #[test]
    fn slider_supports_semantic_actions_vertical_orientation_and_semantics_nodes() {
        use uicraft_behaviors::{
            Orientation, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
        };

        let track = Rect {
            x: 10.0,
            y: 20.0,
            width: 16.0,
            height: 200.0,
        };
        let mut slider =
            Slider::new(NodeId(7), 0.0, 100.0, 5.0, 25.0).with_orientation(Orientation::Vertical);
        assert_eq!(slider.orientation(), Orientation::Vertical);
        assert_eq!(slider.min(), 0.0);
        assert_eq!(slider.max(), 100.0);
        assert_eq!(slider.step(), 5.0);

        // Top of vertical track -> max (100), bottom -> min (0), middle -> 50.
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 18.0, y: 20.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(7)),
            },
            track,
        );
        assert_eq!(slider.value(), 100.0);

        slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 18.0, y: 220.0 },
                target: Some(NodeId(7)),
            },
            track,
        );
        assert_eq!(slider.value(), 0.0);

        slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 18.0, y: 120.0 },
                target: Some(NodeId(7)),
            },
            track,
        );
        assert_eq!(slider.value(), 50.0);

        // Blur cancels active drag cleanly.
        let blur = slider.set_focused(false);
        assert!(blur.contains(&Effect::ReleasePointer(NodeId(7))));
        assert!(blur.contains(&Effect::ClearFocus));
        assert!(!slider.is_dragging());
        assert_eq!(slider.value(), 25.0);

        // SemanticAction Focus / Increment / Decrement / SetValue.
        let focus = slider.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(7),
                action: SemanticAction::Focus,
            },
            track,
        );
        assert!(focus.contains(&Effect::SetFocus(NodeId(7))));
        assert!(slider.is_focused());

        slider.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(7),
                action: SemanticAction::Increment,
            },
            track,
        );
        assert_eq!(slider.value(), 30.0);

        slider.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(7),
                action: SemanticAction::Decrement,
            },
            track,
        );
        assert_eq!(slider.value(), 25.0);

        slider.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(7),
                action: SemanticAction::SetValue(83.0),
            },
            track,
        );
        assert_eq!(slider.value(), 85.0);

        // Non-finite values must not corrupt state.
        assert!(
            slider
                .handle_event(
                    &InputEvent::SemanticAction {
                        target: NodeId(7),
                        action: SemanticAction::SetValue(f64::NAN),
                    },
                    track,
                )
                .is_empty()
        );
        assert_eq!(slider.value(), 85.0);

        let node = slider.semantics_node("Gain", track);
        assert_eq!(node.role, Role::Slider);
        assert_eq!(node.orientation, Some(Orientation::Vertical));
        assert!(!node.disabled);
        assert_eq!(node.value, Some(85.0));

        let disabled_slider = Slider::new(NodeId(8), 0.0, 100.0, 10.0, 70.0).with_disabled(true);
        let node_with_text = disabled_slider.semantics_node_with_value_text("Limit", "70%", track);
        assert_eq!(node_with_text.value_text.as_deref(), Some("70%"));
        assert!(node_with_text.disabled);

        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(7)));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "App")
                .with_children([NodeId(7), NodeId(8)]),
        );
        tree.push(node);
        tree.push(node_with_text);
        assert!(audit_semantics_tree(&tree).is_empty());
    }
}
