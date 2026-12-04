//! Neutral TextInput recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add input`. Prepare text parts after tree layout
//! and route input events with `handle_text_input` for pointer selection.
//! Use `TextInput::search` with the same recipe for a search field.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

pub fn input_style(tokens: &GeistTokens) -> Style {
    tokens.themed("input", ThemeRole::Input)
}

pub fn input_part(
    input: &TextInput,
    aria_label: &'static str,
    placeholder: &str,
    invalid: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    // Lỗi chỉ được công bố sau khi app gọi `validate()` (tránh tô đỏ field còn trống).
    let invalid = invalid || input.visible_validation() != ValidationState::Valid;
    let mut semantics = input.semantics_node(aria_label, Rect::default());
    if !placeholder.is_empty() {
        semantics = semantics.with_placeholder(placeholder);
    }
    if invalid {
        semantics = semantics.with_invalid(InvalidState::True);
    }
    let disabled = semantics.disabled;
    let is_search = semantics.role == Role::SearchBox;
    let color = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let padding = f64::from(tokens.pad_x);
    let icon_size = f64::from(tokens.icon_size);
    let left = if is_search {
        padding + icon_size + f64::from(tokens.gap)
    } else {
        padding
    };
    let text = editor_text_part(
        input,
        placeholder,
        TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
            .line_height(tokens.line_height / tokens.font_size.max(1.0)),
        TextEditPaintStyle::new(style, selection, color),
    )
    .with_insets(0.0, padding, 0.0, left);

    let part = PartSpec::new(input.id())
        .layout(layout)
        .interactive(!disabled)
        .text_input(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::INVALID, invalid)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text_part(text)
        .semantics(semantics)
        .style(input_style(tokens));
    if is_search {
        let icon = LucideIcon::Search.icon();
        let tint = if disabled {
            tokens.fg_disabled
        } else {
            tokens.fg_muted
        };
        part.render_slot(move |cx, rect, _| {
            let size = icon_size
                .min(rect.height)
                .min((rect.width - 2.0 * padding).max(0.0));
            if size > 0.0 {
                cx.draw_svg(
                    Rect {
                        x: rect.x + padding,
                        y: rect.y + (rect.height - size) * 0.5,
                        width: size,
                        height: size,
                    },
                    icon.clone(),
                    tint,
                );
            }
        })
    } else {
        part
    }
}
