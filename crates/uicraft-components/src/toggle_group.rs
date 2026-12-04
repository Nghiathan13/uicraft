//! Neutral ToggleGroup recipe — `h=32 · font=12 · lh=16 · pad=8x8 · r=8 · gap=8`.
//! Installed via `uicraft add toggle-group`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn toggle_group_container_style(tokens: &GeistTokens) -> Style {
    tokens.part("toggle_group_container").unwrap_or_else(|| {
        Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl + 2.0),
        )
    })
}

pub fn toggle_group_container_part(
    group: &ToggleGroup,
    aria_label: impl Into<Cow<'static, str>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(group.id())
        .layout(layout)
        .semantics(
            SemanticsNode::new(group.id(), Role::Group, aria_label)
                .with_orientation(group.orientation())
                .with_children(group.items().iter().map(|item| item.id)),
        )
        .style(toggle_group_container_style(tokens))
}

pub fn toggle_group_item_style(tokens: &GeistTokens) -> Style {
    tokens.part("toggle_group").unwrap_or_else(|| {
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

/// Natural width for a toggle group item, covering resting, toggled-on, and disabled label widths.
pub fn measure_toggle_group_item_width(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = toggle_group_item_style(tokens);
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

pub fn toggle_group_item_part(
    group: &ToggleGroup,
    id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = group.is_item_disabled(id);
    let toggled = group.is_pressed(id);
    let active_press = group.is_item_active_press(id);
    PartSpec::new(id)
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
                .with_flag(PartStateFlags::PRESSED, active_press)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label)
        .semantics(
            SemanticsNode::new(id, Role::Button, label)
                .with_pressed(if toggled {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                })
                .with_disabled(disabled),
        )
        .style(toggle_group_item_style(tokens))
}
