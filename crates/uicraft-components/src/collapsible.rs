//! Geist disclosure with a 32px trigger and an optional inline panel.
//! Install with `uicraft add collapsible`.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

// https://lucide.dev/icons/chevron-right and https://lucide.dev/icons/chevron-down

pub fn collapsible_trigger_part(
    collapsible: &Collapsible,
    trigger_id: NodeId,
    title: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let open = collapsible.is_open();
    let disabled = collapsible.is_disabled();
    let chevron = Some(
        if open {
            LucideIcon::ChevronDown
        } else {
            LucideIcon::ChevronRight
        }
        .icon(),
    );
    let style = tokens.themed("collapsible", ThemeRole::Control);
    let foreground = style.clone();
    let label = tokens.control_text(if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    });
    let padding = f64::from(tokens.pad_x);
    let icon_size = f64::from(tokens.icon_size);
    let gap = f64::from(tokens.gap);
    let mut semantics = collapsible.trigger_semantics(title, Rect::default());
    semantics.id = trigger_id;
    semantics.controls.clear();
    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, open)
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::PRESSED, collapsible.is_pressed()),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let text = TextStyle {
                rgb: foreground.resolve(state).text_color.unwrap_or(label.rgb),
                overflow: TextOverflow::Ellipsis,
                ..label
            };
            let content_width = (rect.width - 2.0 * padding).max(0.0);
            let size = icon_size.min(content_width).min(rect.height);
            let center_y = rect.y + rect.height * 0.5;
            let content_x = rect.x + padding;
            if let Some(icon) = &chevron
                && size > 0.0
            {
                let (r, g, b) = text.rgb;
                cx.draw_svg(
                    Rect {
                        x: content_x,
                        y: center_y - size * 0.5,
                        width: size,
                        height: size,
                    },
                    icon.clone(),
                    Color::from_rgb8(r, g, b),
                );
            }
            cx.draw_text_line(
                Rect {
                    x: content_x + size + gap,
                    width: content_width - size - gap,
                    ..rect
                },
                title,
                text,
                TextAlign::Left,
            );
        })
}

/// Link the trigger to the panel mounted by the host while expanded.
pub fn collapsible_trigger_for_panel_part(
    collapsible: &Collapsible,
    title: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    collapsible_trigger_part(collapsible, collapsible.trigger_id(), title, layout, tokens)
        .semantics(collapsible.trigger_semantics(title, Rect::default()))
}

pub fn collapsible_panel_part(collapsible: &Collapsible, tokens: &GeistTokens) -> Option<PartSpec> {
    let node = collapsible.content_semantics("", Rect::default(), [])?;
    Some(
        PartSpec::new(node.id)
            .semantics(node)
            .style(tokens.themed("collapsible.panel", ThemeRole::Surface)),
    )
}
