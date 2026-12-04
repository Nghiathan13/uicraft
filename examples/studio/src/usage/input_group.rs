use uicraft::prelude::*;
use uicraft_components::{
    field::{field_description_part, field_error_part, field_label_part},
    input_group::{input_group_addon_part, input_group_container_part, input_group_input_part},
    tokens::GeistTokens,
};

const LABEL: &str = "Workspace name";
const DESCRIPTION: &str = "Full address is https://name.example.com.";
const PLACEHOLDER: &str = "my-workspace";

pub struct WorkspaceAddress {
    field: Field,
    input: TextInput,
}

impl WorkspaceAddress {
    pub fn new(
        [group, label, input, description, error]: [NodeId; 5],
        platform: PlatformProfile,
        caret_timer: TimerId,
    ) -> Self {
        Self {
            field: Field::new(group, label, input, LABEL)
                .with_description(description, DESCRIPTION)
                .with_error_slot(error),
            input: TextInput::single_line(input, "", platform)
                .with_blink_timer(caret_timer, CaretBlink::DEFAULT_INTERVAL_MS),
        }
    }

    pub fn is_focused(&self) -> bool {
        self.input.is_focused()
    }

    pub fn is_dragging(&self) -> bool {
        self.input.is_dragging()
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        let was_focused = self.is_focused();
        let mut effects = self.input.set_focused(focused);
        if was_focused && !focused {
            effects.extend(self.field.mark_blurred());
        }
        effects
    }

    pub fn handle_event(
        &mut self,
        tree: &UnstyledTree,
        event: &InputEvent,
        now: Timestamp,
    ) -> Vec<Effect> {
        let mut effects = self.field.handle_label_event(event);
        if effects.contains(&Effect::SetFocus(self.input.id())) {
            effects.extend(self.set_focused(true));
            return effects;
        }
        if matches!(event, InputEvent::PointerDown { target: Some(id), .. } if *id == self.field.label_id())
        {
            return effects;
        }
        let was_focused = self.is_focused();
        effects.extend(handle_text_input(&mut self.input, tree, event, now));
        if effects
            .iter()
            .any(|effect| matches!(effect, Effect::TextChanged { .. }))
        {
            effects.extend(self.field.mark_changed());
            effects.extend(self.validate());
        }
        if was_focused && !self.is_focused() {
            effects.extend(self.field.mark_blurred());
        }
        if effects.contains(&Effect::Activated(self.input.id())) && self.input.preedit().is_none() {
            effects.extend(self.field.mark_submitted());
        }
        effects
    }

    fn validate(&mut self) -> Vec<Effect> {
        let name = self.input.text().as_bytes();
        let alphanumeric = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        let valid = name.is_empty()
            || (name.first().is_some_and(alphanumeric)
                && name.last().is_some_and(alphanumeric)
                && name.iter().all(|byte| alphanumeric(byte) || *byte == b'-'));
        let error = if name.len() > 63 {
            Some("Use at most 63 characters.")
        } else if !valid {
            Some("Use lowercase letters, digits, or internal hyphens.")
        } else {
            None
        };
        self.field.set_error(error)
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &WorkspaceAddress,
    [prefix, suffix]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(328.0);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let control = f64::from(tokens.ctrl_height);
    let height = control + 3.0 * (line + gap);
    let label = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height: line,
    };
    let group = Rect {
        y: label.y + line + gap,
        height: control,
        ..label
    };
    let helper = Rect {
        y: group.y + control + gap,
        ..label
    };
    let field = &preview.field;
    let group_id = field.group_id();
    tree.add_overlay(
        field_label_part(field, Default::default(), tokens).z_index(1),
        label,
    );
    tree.add_overlay(
        input_group_container_part(
            group_id,
            "Workspace address",
            width as f32,
            preview.is_focused(),
            field.is_invalid(),
            tokens,
        )
        .z_index(1),
        group,
    );
    let prefix_width = 72.0_f64.min(width * 0.25);
    let suffix_width = 100.0_f64.min(width * 0.32);
    let text_width = (width - prefix_width - suffix_width).max(0.0);
    let description = field_description_part(field, Default::default(), tokens);
    let error = field_error_part(field, Default::default(), tokens);
    let messages = description.iter().chain(&error).map(|part| part.id);
    let mut input = input_group_input_part(
        &preview.input,
        LABEL,
        PLACEHOLDER,
        text_width as f32,
        tokens,
    );
    input.semantics = input
        .semantics
        .take()
        .map(|node| field.decorate_control_with_messages(node, messages));
    tree.add_overlay_child(
        group_id,
        input_group_addon_part(prefix, "https://", prefix_width as f32, true, tokens),
        Rect {
            width: prefix_width,
            ..group
        },
    );
    tree.add_overlay_child(
        group_id,
        input,
        Rect {
            x: group.x + prefix_width,
            width: text_width,
            ..group
        },
    );
    tree.add_overlay_child(
        group_id,
        input_group_addon_part(suffix, ".example.com", suffix_width as f32, false, tokens),
        Rect {
            x: group.x + prefix_width + text_width,
            width: suffix_width,
            ..group
        },
    );
    if let Some(part) = description {
        tree.add_overlay(part.z_index(1), helper);
    }
    if let Some(part) = error {
        tree.add_overlay(
            part.z_index(1),
            Rect {
                y: helper.y + line + gap,
                ..helper
            },
        );
    }
}
