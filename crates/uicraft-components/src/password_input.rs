//! Neutral PasswordInput recipe — `h=32 · font=12 · lh=16 · pad=8x8 · r=8 · icon=16`,
//! crisp vector eye/eye-off reveal toggle, and always-on `.with_secret()` guardrail.
//! Installed via `uicraft add password-input`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

pub fn password_input_style(tokens: &GeistTokens) -> Style {
    tokens.themed("password_input", ThemeRole::Input)
}

pub fn password_reveal_button_style(tokens: &GeistTokens) -> Style {
    tokens.themed("password_reveal_button", ThemeRole::Control)
}

pub fn password_input_part(
    pw: &PasswordInput,
    aria_label: impl Into<Cow<'static, str>>,
    placeholder: &str,
    invalid: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut semantics = pw.semantics_node(aria_label, Rect::default());
    if !placeholder.is_empty() {
        semantics = semantics.with_placeholder(placeholder);
    }
    if invalid {
        semantics = semantics.with_invalid(InvalidState::True);
    }
    let disabled = semantics.disabled;
    let readonly = semantics.read_only;
    let color = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let placeholder_color = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg_muted
    };
    let line_height = tokens.line_height / tokens.font_size.max(1.0);
    let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(color)).line_height(line_height);
    let placeholder_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(placeholder_color))
        .line_height(line_height);
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let text = TextPart::editor(
        pw.display_text(),
        TextEditPaintStyle::new(style, selection, color),
        pw.display_selection_range(),
        TextPartEditor {
            cursor: pw.display_cursor(),
            preedit: pw.display_preedit(),
            focused: pw.is_input_focused(),
            caret_visible: pw.is_caret_visible(),
            multiline: false,
            placeholder: placeholder.to_owned(),
            placeholder_style,
            scroll_offset: Point::default(),
        },
    )
    .with_insets(0.0, f64::from(tokens.pad_x), 0.0, f64::from(tokens.pad_x));

    PartSpec::new(pw.input_id())
        .layout(layout)
        .interactive(true)
        .text_input(!disabled)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Text
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::INVALID, invalid)
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::READ_ONLY, readonly),
        )
        .text_part(text)
        .semantics(semantics)
        .style(password_input_style(tokens))
}

pub fn password_reveal_button_part(
    pw: &PasswordInput,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = pw.is_disabled();
    let icon = Some(
        if pw.is_revealed() {
            LucideIcon::EyeOff
        } else {
            LucideIcon::Eye
        }
        .icon(),
    );
    let icon_sz = f64::from(tokens.icon_size);
    let fg_enabled = tokens.fg;
    let fg_disabled = tokens.fg_disabled;

    PartSpec::new(pw.reveal_btn_id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, pw.is_reveal_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(pw.reveal_semantics_node(Rect::default()))
        .style(password_reveal_button_style(tokens))
        .render_slot(move |cx, rect, state| {
            let fg = if disabled || state.is_disabled() {
                fg_disabled
            } else {
                fg_enabled
            };
            let size = icon_sz.min(rect.width).min(rect.height);
            if size > 0.0
                && let Some(svg) = &icon
            {
                cx.draw_svg(
                    Rect {
                        x: rect.x + ((rect.width - size) * 0.5).round(),
                        y: rect.y + ((rect.height - size) * 0.5).round(),
                        width: size,
                        height: size,
                    },
                    svg.clone(),
                    fg,
                );
            }
        })
}

/// Route pointer selection through the masked or revealed display geometry.
pub fn handle_password_input(
    pw: &mut PasswordInput,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    if pw.is_disabled() {
        return pw.handle_event(event, now);
    }
    match event {
        InputEvent::PointerDown {
            position,
            target: Some(id),
            button: PointerButton::Primary,
        } if *id == pw.input_id() => {
            if let Some(index) = tree.text_index_at(*id, *position) {
                return pw.pointer_down_at_display_index(index, *position, false, now);
            }
        }
        InputEvent::PointerMoved { position, .. } if pw.is_dragging() => {
            if let Some(index) = tree.text_index_at(pw.input_id(), *position) {
                return pw.pointer_move_to_display_index(index);
            }
        }
        _ => {}
    }
    pw.handle_event(event, now)
}
