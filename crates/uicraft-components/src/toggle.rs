//! Neutral ToggleButton recipe — `h=32 · font=12 · lh=16 · pad=8x8 · r=8`.
//! Installed via `uicraft add toggle`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn toggle_style(tokens: &GeistTokens) -> Style {
    tokens.part("toggle").unwrap_or_else(|| {
        let (checked_fg, checked_hover, checked_pressed) = tokens.primary_action_colors();
        let disabled_fg = GeistTokens::rgb(tokens.fg_disabled);
        tokens
            .role_style(ThemeRole::Control)
            .when(
                PartStateFlags::CHECKED,
                BoxStyle::new()
                    .bg(tokens.primary_bg)
                    .text_color(GeistTokens::rgb(checked_fg)),
            )
            .when(
                PartStateFlags::CHECKED | PartStateFlags::HOVER,
                BoxStyle::new().bg(checked_hover),
            )
            .when(
                PartStateFlags::CHECKED | PartStateFlags::PRESSED,
                BoxStyle::new().bg(checked_pressed),
            )
            .when(
                PartStateFlags::DISABLED,
                BoxStyle::new()
                    .bg(tokens.surface_disabled)
                    .border(1.0, tokens.border_disabled)
                    .text(tokens.font_size, false, disabled_fg),
            )
    })
}

/// Natural width for a toggle button, covering both resting and toggled-on label widths.
pub fn measure_toggle_width(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = toggle_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let max_text_width = [
        PartStateFlags::NONE,
        PartStateFlags::CHECKED,
        PartStateFlags::DISABLED,
    ]
    .into_iter()
    .map(|flags| {
        let resolved = style.resolve(&PartState::new().with_flag(flags, true));
        let text = TextStyle {
            size: resolved.font_size.unwrap_or(tokens.font_size),
            bold: resolved.font_bold.unwrap_or(false),
            family: resolved.font_family.unwrap_or_default(),
            weight: resolved.font_weight,
            italic: resolved.font_italic.unwrap_or(false),
            ..TextStyle::default()
        };
        let metrics = engine.measure_text_aligned(
            label,
            text,
            resolved.text_align.unwrap_or(TextAlign::Center),
            None,
            scale,
        );
        (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
    })
    .fold(0.0, f64::max);
    (max_text_width + 2.0 * f64::from(tokens.pad_x)).ceil()
}

pub fn toggle_part(
    toggle: &ToggleButton,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = toggle.is_disabled();
    let toggled = toggle.is_toggled();
    PartSpec::new(toggle.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::CHECKED, toggled)
                .with_flag(PartStateFlags::SELECTED, toggled)
                .with_flag(PartStateFlags::PRESSED, toggle.is_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label)
        .semantics(toggle.semantics_node(label, Rect::default()))
        .style(toggle_style(tokens))
}
