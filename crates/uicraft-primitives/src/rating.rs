//! A discrete rating slider with whole-star or half-star steps.
//!
//! Spec: W3C WAI-ARIA APG Slider Pattern (Discrete Rating)

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, Orientation, Point, PointerButton, PressBehavior, Rect, Role,
    SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone)]
pub struct RatingGroup {
    id: NodeId,
    max_stars: u8,
    allow_half: bool,
    requested_value: f64,
    value: f64,
    hover_preview: Option<f64>,
    press: PressBehavior,
    focused: bool,
    disabled: bool,
    read_only: bool,
}

impl RatingGroup {
    pub fn new(id: NodeId, max_stars: u8, initial: f64) -> Self {
        let max_stars = max_stars.max(1);
        let requested_value = if initial.is_finite() {
            initial.clamp(0.0, f64::from(max_stars))
        } else {
            0.0
        };
        Self {
            id,
            max_stars,
            allow_half: false,
            requested_value,
            value: requested_value.round().abs(),
            hover_preview: None,
            press: PressBehavior::new(),
            focused: false,
            disabled: false,
            read_only: false,
        }
    }

    pub fn with_allow_half(mut self, allow_half: bool) -> Self {
        self.allow_half = allow_half;
        self.value = self.snap(self.requested_value);
        self.hover_preview = None;
        self.press = PressBehavior::new();
        self
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.focused = false;
            self.hover_preview = None;
            self.press = PressBehavior::new();
        }
        self
    }

    pub const fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        if read_only {
            self.hover_preview = None;
            self.press = PressBehavior::new();
        }
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn max_stars(&self) -> u8 {
        self.max_stars
    }

    pub const fn step(&self) -> f64 {
        if self.allow_half { 0.5 } else { 1.0 }
    }

    pub const fn value(&self) -> f64 {
        self.value
    }

    /// The committed value, expressed as a rating out of the maximum for assistive technology.
    pub fn value_text(&self) -> String {
        let unit = if self.max_stars == 1 { "star" } else { "stars" };
        format!("{} out of {} {unit}", self.value, self.max_stars)
    }

    /// The value for painting, including a temporary pointer preview.
    pub const fn display_value(&self) -> f64 {
        match self.hover_preview {
            Some(v) => v,
            None => self.value,
        }
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_pressed(self.id)
    }

    fn snap(&self, raw: f64) -> f64 {
        let step = self.step();
        let clamped = raw.clamp(0.0, f64::from(self.max_stars));
        (clamped / step).round().abs() * step
    }

    fn value_from_point(&self, pos: Point, bounds: Rect) -> f64 {
        let step = self.step();
        let offset = (pos.x - bounds.x) / bounds.width;
        let raw = offset * f64::from(self.max_stars);
        // Each equal cell has one or two choices, with its right edge selecting a full star.
        ((raw / step).ceil() * step).clamp(step, f64::from(self.max_stars))
    }

    fn preview_at(&self, position: Point, target: Option<NodeId>, bounds: Rect) -> Option<f64> {
        (target == Some(self.id)
            && bounds.width.is_finite()
            && bounds.width > 0.0
            && bounds.height > 0.0
            && bounds.contains(position))
        .then(|| self.value_from_point(position, bounds))
        .filter(|value| value.is_finite())
    }

    fn update_preview(&mut self, next: Option<f64>, effects: &mut Vec<Effect>) {
        let shown = self.display_value();
        self.hover_preview = next;
        if shown != self.display_value() && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
    }

    /// Cancel an in-progress press and discard its hover preview.
    pub fn cancel_pointer(&mut self) -> Vec<Effect> {
        let mut effects = self.press.cancel();
        self.update_preview(None, &mut effects);
        effects
    }

    pub fn set_value(&mut self, next: f64) -> Vec<Effect> {
        if self.disabled || self.read_only || !next.is_finite() {
            return Vec::new();
        }
        let mut effects = self.cancel_pointer();
        self.commit_value(next, &mut effects);
        effects
    }

    fn commit_value(&mut self, next: f64, effects: &mut Vec<Effect>) {
        let snapped = self.snap(next);
        self.requested_value = snapped;
        if snapped != self.value {
            self.value = snapped;
            effects.push(Effect::ValueChanged {
                target: self.id,
                value: snapped,
            });
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
        }
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        let mut effects = self.cancel_pointer();
        effects.push(if focused {
            Effect::SetFocus(self.id)
        } else {
            Effect::ClearFocus
        });
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent, bounds: Rect) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerMoved { position, target } if !self.read_only => {
                let preview = self.preview_at(*position, *target, bounds);
                let mut effects = Vec::new();
                self.update_preview(preview, &mut effects);
                effects
            }
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                target,
            } => {
                let preview = self.preview_at(*position, *target, bounds);
                if preview.is_none() {
                    let mut effects = self.set_focused(false);
                    if effects.is_empty() {
                        effects = self.cancel_pointer();
                    }
                    return effects;
                }
                let mut effects = self.set_focused(true);
                if !self.read_only {
                    self.press
                        .pointer_down_into(PointerButton::Primary, *target, &mut effects);
                    self.update_preview(preview, &mut effects);
                }
                effects
            }
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
                target,
            } if self.is_pressed() => {
                let preview = self.preview_at(*position, *target, bounds);
                let mut effects = self
                    .press
                    .pointer_up(PointerButton::Primary, preview.map(|_| self.id));
                self.update_preview(None, &mut effects);
                if let Some(value) = preview
                    && effects.contains(&Effect::Activated(self.id))
                {
                    effects.retain(|effect| *effect != Effect::Activated(self.id));
                    self.commit_value(value, &mut effects);
                }
                effects
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if self.focused && !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
            {
                let page = (f64::from(self.max_stars) / 5.0).max(2.0 * self.step());
                let next = match key {
                    Key::ArrowRight | Key::ArrowUp => Some(self.value + self.step()),
                    Key::ArrowLeft | Key::ArrowDown => Some(self.value - self.step()),
                    Key::PageUp => Some(self.value + page),
                    Key::PageDown => Some(self.value - page),
                    Key::Home => Some(0.0),
                    Key::End => Some(f64::from(self.max_stars)),
                    Key::Character(digit) => digit
                        .chars()
                        .next()
                        .and_then(|ch| ch.to_digit(10))
                        .map(f64::from),
                    _ => None,
                };
                next.map_or_else(Vec::new, |value| self.set_value(value))
            }
            InputEvent::WindowFocused(false) => self.cancel_pointer(),
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus if self.focused => self.cancel_pointer(),
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::Increment => self.set_value(self.value + self.step()),
                SemanticAction::Decrement => self.set_value(self.value - self.step()),
                SemanticAction::SetValue(value) => self.set_value(*value),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::Slider, label)
            .with_bounds(bounds)
            .with_orientation(Orientation::Horizontal)
            .with_disabled(self.disabled)
            .with_read_only(self.read_only)
            .with_numeric(self.value, 0.0, f64::from(self.max_stars), self.step())
            .with_value_text(self.value_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_half_steps_preserve_initial_value_and_ignore_non_finite_updates() {
        let id = NodeId(1);
        assert_eq!(RatingGroup::new(id, 5, 4.5).value(), 5.0);
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(RatingGroup::new(id, 5, invalid).value(), 0.0);
        }
        let mut rating = RatingGroup::new(id, 5, 4.5).with_allow_half(true);
        assert_eq!(rating.value(), 4.5);
        assert_eq!(rating.step(), 0.5);
        let bounds = Rect::default();
        assert!(rating.set_value(f64::NAN).is_empty());
        assert!(
            rating
                .handle_event(
                    &InputEvent::SemanticAction {
                        target: id,
                        action: SemanticAction::SetValue(f64::INFINITY)
                    },
                    bounds,
                )
                .is_empty()
        );
        assert_eq!(rating.semantics_node("Rating", bounds).value, Some(4.5));
        assert_eq!(rating.value_text(), "4.5 out of 5 stars");
    }

    #[test]
    fn rating_previews_equal_half_cells_and_commits_on_primary_release_inside() {
        let id = NodeId(1);
        let mut rating = RatingGroup::new(id, 5, 4.5).with_allow_half(true);
        let bounds = Rect {
            x: 10.0,
            y: 14.0,
            width: 160.0,
            height: 32.0,
        };
        let center = |half| Point {
            x: bounds.x + 8.0 + f64::from(half) * 16.0,
            y: 30.0,
        };
        for half in 0..10 {
            let effects = rating.handle_event(
                &InputEvent::PointerMoved {
                    position: center(half),
                    target: Some(id),
                },
                bounds,
            );
            assert_eq!(rating.display_value(), f64::from(half + 1) * 0.5);
            assert_eq!(rating.value(), 4.5);
            assert!(
                !effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::ValueChanged { .. }))
            );
        }
        let down = InputEvent::PointerDown {
            position: center(0),
            button: PointerButton::Primary,
            target: Some(id),
        };
        let up = |position, button| InputEvent::PointerUp {
            position,
            button,
            target: Some(id),
        };
        let effects = rating.handle_event(&down, bounds);
        assert!(rating.is_pressed());
        assert!(effects.contains(&Effect::SetFocus(id)));
        assert_eq!(rating.display_value(), 0.5);
        assert_eq!(rating.value(), 4.5);
        rating.handle_event(&up(center(1), PointerButton::Secondary), bounds);
        assert!(rating.is_pressed());
        rating.handle_event(
            &up(
                Point {
                    x: bounds.x - 1.0,
                    y: 30.0,
                },
                PointerButton::Primary,
            ),
            bounds,
        );
        assert!(!rating.is_pressed());
        assert_eq!(rating.display_value(), 4.5);

        rating.handle_event(&down, bounds);
        let effects = rating.handle_event(&up(center(2), PointerButton::Primary), bounds);
        assert!(effects.contains(&Effect::ValueChanged {
            target: id,
            value: 1.5
        }));
        assert_eq!(rating.display_value(), 1.5);
        rating.handle_event(&down, bounds);
        rating.handle_event(&InputEvent::WindowFocused(false), bounds);
        assert!(!rating.is_pressed());
        assert_eq!(rating.display_value(), 1.5);
    }
}
