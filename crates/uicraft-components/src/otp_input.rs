//! Neutral OtpInput recipe — `32x32` square digit slots (`font=12 · r=8`).
//! Installed via `uicraft add otp-input`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn otp_slot_style(tokens: &GeistTokens) -> Style {
    tokens.themed("otp_input", ThemeRole::Input).when(
        PartStateFlags::NONE,
        BoxStyle::new().text_align(TextAlign::Center),
    )
}

pub fn otp_slot_part(
    otp: &OtpInput,
    slot_id: NodeId,
    index: usize,
    tokens: &GeistTokens,
) -> PartSpec {
    let ch = otp
        .display_slot(index)
        .map(|c| c.to_string())
        .unwrap_or_default();
    let focused = otp.focused_slot() == Some(slot_id);
    let state = PartState::new().with_flag(PartStateFlags::FOCUSED, focused);
    let style = otp_slot_style(tokens);
    let resolved = style.resolve(&state);
    let size = resolved.font_size.unwrap_or(tokens.font_size);
    let rgb = resolved
        .text_color
        .unwrap_or_else(|| GeistTokens::rgb(tokens.fg));
    let text = TextStyle {
        size,
        bold: resolved.font_bold.unwrap_or(false),
        weight: resolved.font_weight,
        family: resolved.font_family.unwrap_or_default(),
        italic: resolved.font_italic.unwrap_or(false),
        rgb,
        ..TextStyle::default()
    }
    .line_height(tokens.line_height / size.max(1.0));
    let caret = Color::from_rgb8(rgb.0, rgb.1, rgb.2);
    let text = TextPart::editor(
        ch.clone(),
        TextEditPaintStyle::new(text, Color::TRANSPARENT, caret),
        None,
        TextPartEditor {
            cursor: ch.len(),
            preedit: None,
            focused,
            caret_visible: focused && otp.is_caret_visible(),
            multiline: false,
            placeholder: String::new(),
            placeholder_style: text,
            scroll_offset: Point::default(),
        },
    )
    .with_alignment(TextAlign::Center);
    let mut part = PartSpec::new(slot_id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .text_input(true)
        .state(state)
        .text_part(text)
        .style(style);
    if let Some(mut semantics) = otp.slot_semantics(index, Rect::default()) {
        semantics.id = slot_id;
        part = part.semantics(semantics);
    }
    part
}
