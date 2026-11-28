//! Neutral OtpInput recipe — `32x32` square digit slots (`font=12 · r=8`).
//! Installed via `uicraft add otp-input`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn otp_slot_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().border(1.0, tokens.border_hover),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .border(1.0, tokens.ring)
                .focus_ring(2.0, 2.0, tokens.ring),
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
    PartSpec::new(slot_id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .text_input(true)
        .state(PartState::new().with_flag(PartStateFlags::FOCUSED, focused))
        .text(ch)
        .style(otp_slot_style(tokens))
}
