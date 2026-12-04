use uicraft::prelude::*;
use uicraft_components::{button::button_part, tokens::GeistTokens};

pub fn create_buttons(default_id: NodeId, disabled_id: NodeId) -> [Button; 2] {
    [
        Button::new(default_id),
        Button::new(disabled_id).with_disabled(true),
    ]
}

pub fn mount_buttons(
    tree: &mut UnstyledTree,
    default_button: &Button,
    disabled_button: &Button,
    default_bounds: Rect,
    disabled_bounds: Rect,
    tokens: &GeistTokens,
) {
    for (button, label, bounds) in [
        (default_button, BUTTON_DEFAULT, default_bounds),
        (disabled_button, BUTTON_DISABLED, disabled_bounds),
    ] {
        let layout = tokens.control_layout(bounds.width as f32);
        let part = button_part(button, label, layout, tokens).z_index(1);
        tree.add_overlay(part, bounds);
    }
}

// Forward input to Button::handle_event, then update the preview before computing layout.
pub fn update_button_label(tree: &mut UnstyledTree, button: &Button, hovered: Option<NodeId>) {
    let label = if button.is_pressed() {
        BUTTON_PRESSED
    } else if hovered == Some(button.id()) {
        BUTTON_HOVER
    } else if button.is_focused() && tree.focus_visible().is_focus_visible() {
        BUTTON_FOCUS
    } else {
        BUTTON_DEFAULT
    };
    tree.update_part_text(button.id(), Some(label.into()));
    tree.update_part_semantics(
        button.id(),
        Some(button.semantics_node(label, Rect::default())),
    );
}

pub const BUTTON_DEFAULT: &str = "Default";
pub const BUTTON_DISABLED: &str = "Disabled";
pub const BUTTON_HOVER: &str = "Hover";
pub const BUTTON_PRESSED: &str = "Pressed";
pub const BUTTON_FOCUS: &str = "Focus";
