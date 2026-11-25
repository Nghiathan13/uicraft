//! Geist Badge recipe — compact status pill with semantic tone presets.
//! Installed via `uicraft add badge`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BadgeTone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

pub fn badge_style(tokens: &GeistTokens, tone: BadgeTone) -> Style {
    let (bg, border, fg) = match tone {
        BadgeTone::Neutral => (
            tokens.surface_elevated,
            tokens.border_strong,
            GeistTokens::rgb(tokens.fg_muted),
        ),
        BadgeTone::Accent => (
            Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 40),
            tokens.accent,
            GeistTokens::rgb(tokens.fg),
        ),
        BadgeTone::Success => (
            Color::from_rgba8(tokens.success.r, tokens.success.g, tokens.success.b, 40),
            tokens.success,
            GeistTokens::rgb(tokens.fg),
        ),
        BadgeTone::Warning => (
            Color::from_rgba8(tokens.warning.r, tokens.warning.g, tokens.warning.b, 40),
            tokens.warning,
            GeistTokens::rgb(tokens.fg),
        ),
        BadgeTone::Danger => (
            Color::from_rgba8(tokens.danger.r, tokens.danger.g, tokens.danger.b, 40),
            tokens.danger,
            GeistTokens::rgb(tokens.fg),
        ),
    };

    Style::new().base(
        BoxStyle::new()
            .bg(bg)
            .border(1.0, border)
            .radius(999.0)
            .text(12.0, true, fg),
    )
}

pub fn badge_part(
    id: NodeId,
    label: impl Into<String>,
    tone: BadgeTone,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(layout)
        .text(label.into())
        .style(badge_style(tokens, tone))
}
