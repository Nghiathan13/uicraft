//! Neutral Calendar recipe — `32x32` day cells (`font=12 · r=8`).
//! Installed via `uicraft add calendar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn calendar_day_part(
    calendar: &Calendar,
    date: CalendarDate,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = calendar.is_date_selected(date);
    let focused = calendar.focused_date() == date;
    let id = date.to_node_id();
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::FOCUSED, focused),
        )
        .text(format!("{}", date.day))
        .semantics(
            SemanticsNode::new(
                id,
                Role::GridCell,
                format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
            )
            .with_selected(selected),
        )
        .style(
            Style::new()
                .base(
                    BoxStyle::new()
                        .bg(Color::TRANSPARENT)
                        .radius(tokens.radius_ctrl)
                        .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::HOVER,
                    BoxStyle::new().bg(tokens.surface_hover),
                )
                .when(
                    PartStateFlags::PRESSED,
                    BoxStyle::new().bg(tokens.surface_active),
                )
                .when(
                    PartStateFlags::SELECTED,
                    BoxStyle::new()
                        .bg(tokens.surface_active)
                        .border(1.0, tokens.border_active)
                        .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::FOCUS_VISIBLE,
                    BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}
