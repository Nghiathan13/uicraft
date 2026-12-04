use uicraft::prelude::*;
use uicraft_components::{
    button_group::{ButtonGroupPosition, button_group_container_part, button_group_item_part},
    tokens::GeistTokens,
};

const LABELS: [&str; 3] = ["Rotate left", "Reset", "Rotate right"];

pub struct ButtonGroupPreview {
    buttons: [Button; 3],
    turns: u8,
}

impl ButtonGroupPreview {
    pub fn new(ids: [NodeId; 3]) -> Self {
        Self {
            buttons: ids.map(Button::new),
            turns: 0,
        }
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.buttons.iter().map(Button::id)
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let mut effects: Vec<_> = self
            .buttons
            .iter_mut()
            .filter(|button| Some(button.id()) != target)
            .flat_map(|button| button.set_focused(false))
            .collect();
        if let Some(button) = self
            .buttons
            .iter_mut()
            .find(|button| Some(button.id()) == target)
        {
            effects.extend(button.set_focused(true));
        }
        effects
    }

    // Tab is managed by the host. Each button uses its own press state.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let index = match event {
            InputEvent::PointerDown {
                target: Some(id),
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::SemanticAction { target: id, .. } => {
                self.buttons.iter().position(|button| button.id() == *id)
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::WindowFocused(false) => self.buttons.iter().position(Button::is_pressed),
            InputEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            }
            | InputEvent::KeyUp { key: Key::Space } => {
                self.buttons.iter().position(Button::is_focused)
            }
            _ => None,
        };
        let Some(index) = index else {
            return Vec::new();
        };
        let button = &mut self.buttons[index];
        let effects = button.handle_event(event);
        if effects.contains(&Effect::Activated(button.id())) {
            self.turns = match index {
                0 => (self.turns + 3) % 4,
                1 => 0,
                _ => (self.turns + 1) % 4,
            };
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &ButtonGroupPreview,
    [group, arrow, status]: [NodeId; 3],
    area: Rect,
    tokens: &GeistTokens,
) {
    let wanted = [94.0, 64.0, 104.0];
    let preferred: f64 = wanted.iter().sum();
    let fit = (area.width / preferred).clamp(0.0, 1.0);
    let width = preferred * fit;
    let control = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let arrow_height = 48.0;
    let height = arrow_height + line + control + 2.0 * gap;
    let frame = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height: arrow_height,
    };
    let turns = preview.turns;
    let fill = tokens.fg;
    tree.add_overlay(
        PartSpec::new(arrow)
            .z_index(1)
            .render_slot(move |cx, rect, _| {
                let center_x = (rect.x + rect.width * 0.5) as f32;
                let center_y = (rect.y + rect.height * 0.5) as f32;
                let points = [
                    (0.0, -16.0),
                    (12.0, -4.0),
                    (4.0, -4.0),
                    (4.0, 14.0),
                    (-4.0, 14.0),
                    (-4.0, -4.0),
                    (-12.0, -4.0),
                ];
                let mut path = VectorPath::builder();
                for (index, (x, y)) in points.into_iter().enumerate() {
                    let (x, y) = match turns {
                        1 => (-y, x),
                        2 => (-x, -y),
                        3 => (y, -x),
                        _ => (x, y),
                    };
                    if index == 0 {
                        path.move_to(center_x + x, center_y + y);
                    } else {
                        path.line_to(center_x + x, center_y + y);
                    }
                }
                path.close();
                cx.fill_path(path.build(), PathFillRule::NonZero, fill);
            }),
        frame,
    );
    let readout = Rect {
        y: frame.y + frame.height + gap,
        height: line,
        ..frame
    };
    let caption = format!("Rotation {}°", u16::from(turns) * 90);
    let style = tokens.control_text(tokens.fg_muted);
    tree.add_overlay(
        PartSpec::new(status)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status, Role::Status, caption.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_centered(rect, &caption, style)),
        readout,
    );
    let strip = Rect {
        y: readout.y + line + gap,
        height: control,
        ..frame
    };
    tree.add_overlay(
        button_group_container_part(group, "Sample rotation", tokens).z_index(1),
        strip,
    );
    let mut x = strip.x;
    for (index, (button, position)) in preview
        .buttons
        .iter()
        .zip([
            ButtonGroupPosition::First,
            ButtonGroupPosition::Middle,
            ButtonGroupPosition::Last,
        ])
        .enumerate()
    {
        let width = wanted[index] * fit;
        let mut part =
            button_group_item_part(button, LABELS[index], position, false, width as f32, tokens);
        if let Some(semantics) = &mut part.semantics {
            semantics.controls.push(status);
        }
        tree.add_overlay_child(group, part, Rect { x, width, ..strip });
        x += width;
    }
}
