use uicraft::prelude::*;
use uicraft_components::{
    alert::{AlertPriority, alert_part_with_priority},
    button::button_part,
    tokens::GeistTokens,
};

const EXAMPLES: [(&str, &str, AlertPriority); 2] = [
    ("Simulate save", "Draft saved.", AlertPriority::Polite),
    (
        "Simulate disconnect",
        "Connection lost. Changes are unsaved.",
        AlertPriority::Assertive,
    ),
];

pub struct AlertPreview {
    controls: [Button; 2],
    active: Option<usize>,
}

impl AlertPreview {
    pub fn new(ids: [NodeId; 2]) -> Self {
        Self {
            controls: ids.map(Button::new),
            active: None,
        }
    }

    pub fn reset(&mut self) {
        self.active = None;
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let mut effects: Vec<_> = self
            .controls
            .iter_mut()
            .filter(|control| Some(control.id()) != target)
            .flat_map(|control| control.set_focused(false))
            .collect();
        if let Some(control) = self
            .controls
            .iter_mut()
            .find(|control| Some(control.id()) == target)
        {
            effects.extend(control.set_focused(true));
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let control = match event {
            InputEvent::PointerDown {
                target: Some(target),
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::SemanticAction { target, .. } => self
                .controls
                .iter()
                .position(|control| control.id() == *target),
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::WindowFocused(false) => self.controls.iter().position(Button::is_pressed),
            InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } => {
                self.controls.iter().position(Button::is_focused)
            }
            _ => None,
        };
        let Some(index) = control else {
            return Vec::new();
        };
        let button = &mut self.controls[index];
        let effects = button.handle_event(event);
        if effects.contains(&Effect::Activated(button.id())) {
            self.active = Some(index);
        }
        effects
    }
}

// The host forwards button events and applies the effects. Both live regions
// stay mounted so their text can change after the user's action.
pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &AlertPreview,
    messages: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(328.0);
    let control_height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let height = control_height * 2.0 + gap;
    let frame = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height: control_height,
    };
    let widths = [108.0, 156.0];
    let fit = ((width - gap) / widths.iter().sum::<f64>()).clamp(0.0, 1.0);
    let mut x = frame.x;
    for ((control, (label, _, _)), preferred) in preview.controls.iter().zip(EXAMPLES).zip(widths) {
        let button_width = preferred * fit;
        tree.add_overlay(
            button_part(
                control,
                label,
                tokens.control_layout(button_width as f32),
                tokens,
            )
            .z_index(1),
            Rect {
                x,
                width: button_width,
                ..frame
            },
        );
        x += button_width + gap;
    }
    for (index, (id, (_, message, priority))) in messages.into_iter().zip(EXAMPLES).enumerate() {
        let active = preview.active == Some(index);
        tree.add_overlay(
            alert_part_with_priority(
                id,
                if active { message } else { "" },
                priority,
                Default::default(),
                tokens,
            )
            .z_index(1),
            Rect {
                y: frame.y + control_height + gap,
                height: if active { control_height } else { 0.0 },
                ..frame
            },
        );
    }
}
