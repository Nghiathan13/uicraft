//! Flat Geist accordion with 32px headers, shared dividers, and named content panels.
//! Install with `uicraft add accordion`.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::GeistTokens;

pub fn accordion_heading_part(
    accordion: &Accordion,
    heading_id: NodeId,
    trigger_id: NodeId,
    level: usize,
) -> Option<PartSpec> {
    let node = accordion.heading_semantics(heading_id, trigger_id, level, Rect::default())?;
    Some(PartSpec::new(heading_id).semantics(node))
}

fn accordion_trigger_style(tokens: &GeistTokens) -> Style {
    tokens.themed_only(
        "accordion",
        Style::new()
            .base(BoxStyle::new().radius(tokens.radius_ctrl))
            .when(
                PartStateFlags::OPEN,
                BoxStyle::new().bg(tokens.surface_active),
            )
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new().bg(tokens.surface_hover),
            )
            .when(
                PartStateFlags::PRESSED,
                BoxStyle::new().bg(tokens.surface_pressed),
            )
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
            ),
    )
}

pub fn accordion_trigger_part(
    accordion: &Accordion,
    trigger_id: NodeId,
    title: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let open = accordion.is_open(trigger_id);
    let disabled = accordion.is_disabled(trigger_id);
    let locked = accordion.is_locked(trigger_id);
    let chevron = if open {
        LucideIcon::ChevronDown
    } else {
        LucideIcon::ChevronRight
    }
    .icon();
    let style = accordion_trigger_style(tokens);
    let divider = tokens.border;
    let foreground = style.clone();
    let label = tokens.control_text(if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    });
    let padding = f64::from(tokens.pad_x);
    let icon = f64::from(tokens.icon_size);
    let offset = padding + icon + f64::from(tokens.gap);
    let semantics = accordion.trigger_semantics(trigger_id, title, Rect::default());
    let has_divider = semantics.is_some()
        && accordion
            .sections()
            .first()
            .is_some_and(|first| first.trigger_id != trigger_id);
    let semantics = semantics
        .unwrap_or_else(|| SemanticsNode::new(trigger_id, Role::Button, title).with_expanded(open));
    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if locked {
            CursorIcon::Default
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, open)
                .with_flag(
                    PartStateFlags::PRESSED,
                    accordion.pressed() == Some(trigger_id),
                )
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            if has_divider && rect.width > 0.0 && rect.height > 0.0 {
                cx.fill_rounded_rect(
                    Rect {
                        height: rect.height.min(1.0),
                        ..rect
                    },
                    0.0,
                    divider,
                );
            }
            let text = TextStyle {
                rgb: foreground.resolve(state).text_color.unwrap_or(label.rgb),
                overflow: TextOverflow::Ellipsis,
                ..label
            };
            let size = icon
                .min(rect.height)
                .min((rect.width - 2.0 * padding).max(0.0));
            let (r, g, b) = text.rgb;
            if size > 0.0 {
                cx.draw_svg(
                    Rect {
                        x: rect.x + padding,
                        y: rect.y + (rect.height - size) * 0.5,
                        width: size,
                        height: size,
                    },
                    chevron.clone(),
                    Color::from_rgb8(r, g, b),
                );
            }
            cx.draw_text_line(
                Rect {
                    x: rect.x + offset,
                    width: (rect.width - offset - padding).max(0.0),
                    ..rect
                },
                title,
                text,
                TextAlign::Left,
            );
        })
}

pub fn accordion_panel_part(
    accordion: &Accordion,
    trigger_id: NodeId,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    let node = accordion.panel_semantics(trigger_id, Rect::default())?;
    Some(
        PartSpec::new(node.id)
            .semantics(node)
            .style(tokens.themed_only("accordion.panel", Style::new())),
    )
}
