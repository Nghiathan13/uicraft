use uicraft::prelude::*;
use uicraft_components::{
    button::button_part,
    status_bar::{
        STATUS_BAR_HEIGHT, status_bar_container_part, status_bar_item_part,
        status_bar_message_part, status_bar_separator_part,
    },
    tokens::GeistTokens,
};

pub struct StatusBarPreview {
    pub action: Button,
    saved: bool,
}

impl StatusBarPreview {
    pub fn new(action: NodeId) -> Self {
        Self {
            action: Button::new(action),
            saved: false,
        }
    }

    // This example changes an in-memory draft state.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let effects = self.action.handle_event(event);
        if effects.contains(&Effect::Activated(self.action.id())) {
            self.saved = !self.saved;
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &StatusBarPreview,
    [container, message, caret, encoding]: [NodeId; 4],
    separators: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(348.0);
    let control = f64::from(tokens.ctrl_height);
    let height = f64::from(STATUS_BAR_HEIGHT);
    let pad_x = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let x = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - control - gap - height) * 0.5).max(0.0);
    let action_width = width.min(120.0);
    let mut action = button_part(
        &preview.action,
        if preview.saved {
            "Simulate edit"
        } else {
            "Save draft"
        },
        tokens.control_layout(action_width as f32),
        tokens,
    );
    if let Some(node) = &mut action.semantics {
        node.controls.push(message);
    }
    tree.add_overlay(
        action.z_index(1),
        Rect {
            x,
            y,
            width: action_width,
            height: control,
        },
    );

    let bar = Rect {
        x,
        y: y + control + gap,
        width,
        height,
    };
    tree.add_overlay(
        status_bar_container_part(container, width as f32, "Editor status", tokens).z_index(1),
        bar,
    );
    let available = (width - 2.0 * pad_x - 4.0 * gap - 2.0).max(0.0);
    let widths = [0.46, 0.33, 0.21].map(|fraction| available * fraction);
    let segments = [
        status_bar_message_part(
            message,
            if preview.saved {
                "Draft saved"
            } else {
                "Unsaved edits"
            },
            widths[0] as f32,
            tokens,
        ),
        status_bar_item_part(caret, "Ln 8, Col 14", widths[1] as f32, false, tokens)
            .semantics(SemanticsNode::new(caret, Role::Label, "Line 8, column 14")),
        status_bar_item_part(encoding, "UTF-8", widths[2] as f32, false, tokens),
    ];
    let mut item_x = bar.x + pad_x;
    for (index, (part, width)) in segments.into_iter().zip(widths).enumerate() {
        if index > 0 {
            tree.add_overlay_child(
                container,
                status_bar_separator_part(separators[index - 1], tokens),
                Rect {
                    x: item_x + gap,
                    y: bar.y + (height - 12.0) * 0.5,
                    width: 1.0,
                    height: 12.0,
                },
            );
            item_x += 2.0 * gap + 1.0;
        }
        tree.add_overlay_child(
            container,
            part,
            Rect {
                x: item_x,
                y: bar.y + 2.0,
                width,
                height: height - 4.0,
            },
        );
        item_x += width;
    }
}
