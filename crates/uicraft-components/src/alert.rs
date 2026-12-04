//! Geist in-place notice with static, polite, or urgent announcements.
//! Installed via `uicraft add alert`.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertPriority {
    Static,
    Polite,
    Assertive,
}

/// A routine status update, such as a successful save.
pub fn alert_part(
    id: NodeId,
    message: impl Into<String>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    alert_part_with_priority(id, message, AlertPriority::Polite, layout, tokens)
}

/// An inline notice that leaves focus with the action that triggered it.
pub fn alert_part_with_priority(
    id: NodeId,
    message: impl Into<String>,
    priority: AlertPriority,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (role, live) = match priority {
        AlertPriority::Static => (Role::Label, LiveRegion::Off),
        AlertPriority::Polite => (Role::Status, LiveRegion::Polite),
        AlertPriority::Assertive => (Role::Alert, LiveRegion::Assertive),
    };
    let message = message.into();
    let border = if priority == AlertPriority::Assertive {
        tokens.danger
    } else {
        tokens.border
    };
    let style = tokens.themed_only(
        "alert",
        Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, border)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        ),
    );
    let resolved = style.resolve(&PartState::new());
    let default_text = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    let text = TextStyle {
        rgb: resolved.text_color.unwrap_or(default_text.rgb),
        size: resolved.font_size.unwrap_or(default_text.size),
        ..default_text
    };
    let padding = f64::from(tokens.pad_x);

    PartSpec::new(id)
        .layout(layout)
        .semantics(
            SemanticsNode::new(id, role, message.clone())
                .with_live(live)
                .with_live_atomic(live != LiveRegion::Off),
        )
        .style(style)
        .static_text(
            tokens
                .selectable_text(message, text, TextAlign::Left)
                .with_insets(0.0, padding, 0.0, padding),
        )
}
