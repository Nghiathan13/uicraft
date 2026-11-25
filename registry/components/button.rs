//! Geist Button recipe — Primary, Secondary, Ghost, and Destructive variants.
//! Installed via `uicraft add button`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Ghost,
    Destructive,
}

pub fn button_style(tokens: &GeistTokens, variant: ButtonVariant) -> Style {
    let (bg, fg, hover_bg, border) = match variant {
        ButtonVariant::Primary => (
            tokens.primary_bg,
            GeistTokens::rgb(tokens.primary_fg),
            tokens.primary_hover,
            None,
        ),
        ButtonVariant::Secondary => (
            tokens.surface_elevated,
            GeistTokens::rgb(tokens.fg),
            tokens.surface_hover,
            Some(tokens.border_strong),
        ),
        ButtonVariant::Ghost => (
            Color::TRANSPARENT,
            GeistTokens::rgb(tokens.fg),
            tokens.surface_hover,
            None,
        ),
        ButtonVariant::Destructive => (
            tokens.danger,
            (255, 255, 255),
            Color::from_rgb8(220, 38, 38),
            None,
        ),
    };

    let mut base = BoxStyle::new()
        .bg(bg)
        .radius(tokens.radius_ctrl)
        .text(14.0, true, fg);
    if let Some(bc) = border {
        base = base.border(1.0, bc);
    }

    Style::new()
        .base(base)
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(hover_bg))
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn button_part(
    button: &Button,
    label: &'static str,
    variant: ButtonVariant,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(button.id())
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, button.is_pressed()))
        .text(label)
        .semantics(button.semantics_node(label, Rect::default()))
        .style(button_style(tokens, variant))
}
