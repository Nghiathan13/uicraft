//! Geist segmented radio group with content-sized 32px controls.
//! Install with `uicraft add segmented-control`.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn segmented_item_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted))
                .font_weight(500),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new()
                .bg(tokens.surface_pressed)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(tokens.surface_disabled)
                .text_color(GeistTokens::rgb(tokens.fg_disabled)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

fn text_style(style: &Style, tokens: &GeistTokens) -> TextStyle {
    let base = style.resolve(&PartState::new());
    let size = base.font_size.unwrap_or(tokens.font_size);
    TextStyle {
        size,
        weight: base.font_weight,
        family: base.font_family.unwrap_or_default(),
        bold: base.font_bold.unwrap_or(false),
        italic: base.font_italic.unwrap_or(false),
        line_height: Some(tokens.line_height / size.max(1.0)),
        overflow: TextOverflow::Ellipsis,
        rgb: base.text_color.unwrap_or(GeistTokens::rgb(tokens.fg_muted)),
        ..TextStyle::default()
    }
}

pub fn segmented_item_size(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let style = tokens.themed_only("segmented_control", segmented_item_style(tokens));
    let text = engine
        .measure_text(label, text_style(&style, tokens), None, scale)
        .width;
    Size {
        width: f64::from(text + 2.0 * tokens.pad_x + tokens.icon_size * 0.5 + tokens.gap).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

pub fn segmented_group_part(
    control: &SegmentedControl,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(control.group_id())
        .layout(layout)
        .semantics(control.group_semantics(label, Rect::default()))
        .style(
            Style::new().base(
                BoxStyle::new()
                    .bg(tokens.surface)
                    .radius(tokens.radius_ctrl),
            ),
        )
}

pub fn segmented_item_part(
    control: &SegmentedControl,
    item: &SegmentItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = control.is_selected(item.id);
    let style = tokens.themed_only("segmented_control", segmented_item_style(tokens));
    let text = text_style(&style, tokens);
    let foregrounds = style.clone();
    let padding = f64::from(tokens.pad_x);
    let dot = f64::from(tokens.icon_size) * 0.5;
    let gap = f64::from(tokens.gap);
    let line_height = f64::from(tokens.line_height);
    let indicator = tokens.fg;
    let label = item.label.clone();
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(true)
        .cursor(if item.disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::PRESSED, control.is_pressed(item.id))
                .with_flag(PartStateFlags::DISABLED, item.disabled),
        )
        .semantics(control.item_semantics(item, Rect::default()))
        .style(style)
        .render_slot(move |cx, rect, state| {
            if selected && rect.width >= padding + dot {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + padding,
                        y: rect.y + (rect.height - dot) * 0.5,
                        width: dot,
                        height: dot,
                    },
                    (dot * 0.5) as f32,
                    indicator,
                );
            }
            let label_left = padding + dot + gap;
            let height = line_height.min(rect.height);
            let text_bounds = Rect {
                x: rect.x + label_left,
                y: rect.y + (rect.height - height) * 0.5,
                width: (rect.width - label_left - padding).max(0.0),
                height,
            };
            let foreground = foregrounds.resolve(state).text_color.unwrap_or(text.rgb);
            cx.draw_text_left(
                text_bounds,
                &label,
                TextStyle {
                    rgb: foreground,
                    ..text
                },
            );
        })
}
