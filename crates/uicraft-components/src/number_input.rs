//! Neutral NumberInput recipe — spin input + step buttons (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add number-input`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::icons::{LucideIcon, with_centered_icon};
use super::tokens::{GeistTokens, ThemeRole};

pub fn number_input_field_part(
    num: &NumberInput,
    input_id: NodeId,
    aria_label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut semantics = num.semantics_node(aria_label, Rect::default());
    semantics.id = input_id;
    let invalid = semantics.invalid.is_some();
    let text = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let part = editor_text_part(
        num.editor(),
        "",
        text,
        TextEditPaintStyle::new(text, selection, tokens.fg),
    )
    .with_insets(0.0, f64::from(tokens.pad_x), 0.0, f64::from(tokens.pad_x));
    PartSpec::new(input_id)
        .layout(layout)
        .interactive(true)
        .text_input(true)
        .state(PartState::new().with_flag(PartStateFlags::INVALID, invalid))
        .text_part(part)
        .semantics(semantics)
        .style(tokens.themed("number_input", ThemeRole::Input))
}

pub fn number_step_button_part(
    id: NodeId,
    symbol: &'static str,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let part = PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .semantics(SemanticsNode::new(id, Role::Button, aria_label));
    let style = tokens.role_style(ThemeRole::Control);
    match symbol {
        "-" | "−" => with_centered_icon(part, LucideIcon::Minus.icon(), style, tokens),
        "+" => with_centered_icon(part, LucideIcon::Plus.icon(), style, tokens),
        _ => part.text(symbol).style(style),
    }
}

/// A named pointer/AT step button. The number field owns sequential focus.
pub fn number_input_step_part(
    num: &NumberInput,
    id: NodeId,
    symbol: &'static str,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = !num.is_step_enabled(id);
    number_step_button_part(id, symbol, aria_label, tokens)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, num.is_step_pressed(id))
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(
            SemanticsNode::new(id, Role::Button, aria_label)
                .with_controls([num.input_id()])
                .with_disabled(disabled),
        )
}

/// Use the painted text geometry for pointer selection and delegate editing to the primitive.
pub fn handle_number_input(
    num: &mut NumberInput,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    match event {
        InputEvent::PointerDown {
            position,
            target: Some(id),
            button: PointerButton::Primary,
        } if *id == num.input_id() => {
            if let Some(index) = tree.text_index_at(*id, *position) {
                return num.pointer_down_at_index(index, *position, now);
            }
        }
        InputEvent::PointerMoved { position, .. } if num.editor().is_dragging() => {
            if let Some(index) = tree.text_index_at(num.input_id(), *position) {
                return num.pointer_move_to_index(index);
            }
        }
        _ => {}
    }
    num.handle_event_at(event, now)
}
