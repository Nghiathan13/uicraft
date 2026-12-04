use uicraft::prelude::*;
use uicraft_components::{
    field::{field_description_part, field_error_part, field_label_part},
    input::input_part,
    tokens::GeistTokens,
};

pub const LABEL: &str = "Email";
pub const DESCRIPTION: &str = "* Required. Example: name@example.com.";
pub const REQUIRED_ERROR: &str = "Enter your email address.";
pub const FORMAT_ERROR: &str = "Enter an email like name@example.com.";

pub struct EmailField {
    field: Field,
    input: TextInput,
}

impl EmailField {
    pub fn new(
        [group, label, input, description, error]: [NodeId; 5],
        platform: PlatformProfile,
        blink: TimerId,
    ) -> Self {
        Self {
            field: Field::new(group, label, input, LABEL)
                .with_required(true)
                .with_description(description, DESCRIPTION)
                .with_error_slot(error),
            input: TextInput::single_line(input, "", platform)
                .with_blink_timer(blink, CaretBlink::DEFAULT_INTERVAL_MS),
        }
    }

    pub fn is_focused(&self) -> bool {
        self.input.is_focused()
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        let was_focused = self.is_focused();
        let mut effects = self.input.set_focused(focused);
        if was_focused && !self.is_focused() {
            effects.extend(self.validate());
            effects.extend(self.field.mark_blurred());
        }
        effects
    }

    pub fn is_dragging(&self) -> bool {
        self.input.is_dragging()
    }

    pub fn handle_event(
        &mut self,
        tree: &UnstyledTree,
        event: &InputEvent,
        now: Timestamp,
    ) -> Vec<Effect> {
        let mut effects = self.field.handle_label_event(event);
        let input_id = self.input.id();
        if effects.contains(&Effect::SetFocus(input_id)) {
            effects.extend(self.set_focused(true));
            return effects;
        }
        if matches!(
            event,
            InputEvent::PointerDown { target: Some(id), .. }
                | InputEvent::PointerUp { target: Some(id), .. } if *id == self.field.label_id()
        ) {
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
            effects.extend(self.validate());
            effects.extend(self.field.mark_blurred());
        }
        if effects.contains(&Effect::Activated(input_id)) && self.input.preedit().is_none() {
            effects.extend(self.validate());
            effects.extend(self.field.mark_submitted());
        }
        effects
    }

    fn validate(&mut self) -> Vec<Effect> {
        let email = self.input.text().trim();
        let message = if email.is_empty() {
            self.field.is_required().then_some(REQUIRED_ERROR)
        } else if !is_email(email) {
            Some(FORMAT_ERROR)
        } else {
            None
        };
        self.field.set_error(message)
    }
}

fn is_email(email: &str) -> bool {
    email.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_alphanumeric() || ".!#$%&'*+-/=?^_`{|}~".contains(ch))
            && domain.split('.').all(|part| {
                !part.is_empty()
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part.chars().all(|ch| ch.is_alphanumeric() || ch == '-')
            })
    })
}

pub fn mount_email_field(
    tree: &mut UnstyledTree,
    preview: &EmailField,
    area: Rect,
    tokens: &GeistTokens,
) {
    let field = &preview.field;
    let width = area.width.min(300.0);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let control_height = f64::from(tokens.ctrl_height);
    let height = control_height + 3.0 * (line + gap);
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height,
    };
    let group = field.group_id();
    tree.add_overlay(
        PartSpec::new(group)
            .z_index(1)
            .semantics(SemanticsNode::new(group, Role::Group, "")),
        bounds,
    );

    let label = Rect {
        height: line,
        ..bounds
    };
    let input = Rect {
        y: label.y + line + gap,
        height: control_height,
        ..label
    };
    let helper = Rect {
        y: input.y + control_height + gap,
        ..label
    };
    let error = Rect {
        y: helper.y + line + gap,
        ..helper
    };
    let line_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(width as f32),
            height: taffy::Dimension::length(line as f32),
        },
        ..Default::default()
    };
    let helper_part = field_description_part(field, line_layout.clone(), tokens);
    let error_part = field_error_part(field, line_layout.clone(), tokens);
    let message_ids = helper_part.iter().chain(&error_part).map(|part| part.id);
    let mut control = input_part(
        &preview.input,
        "",
        "",
        field.is_invalid(),
        tokens.control_layout(width as f32),
        tokens,
    );
    control.semantics = control
        .semantics
        .take()
        .map(|node| field.decorate_control_with_messages(node, message_ids));

    tree.add_overlay_child(group, field_label_part(field, line_layout, tokens), label);
    tree.add_overlay_child(group, control, input);
    if let Some(part) = helper_part {
        tree.add_overlay_child(group, part, helper);
    }
    if let Some(part) = error_part {
        tree.add_overlay_child(group, part, error);
    }
}
