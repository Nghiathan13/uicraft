//! Neutral EmptyState recipe — centered zero-data placeholder (`icon + title + description`).
//! Pair with a standard `button_part` below for the primary recovery action.
//! Installed via `uicraft add empty-state`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn empty_state_part(
    id: NodeId,
    title: impl Into<String>,
    description: impl Into<String>,
    icon_svg: Option<&'static str>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let title_str = title.into();
    let desc_str = description.into();
    let icon = icon_svg.and_then(|src| SvgIcon::parse(src).ok());
    let t = *tokens;

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Region, title_str.clone()))
        .style(tokens.surface_style())
        .render_slot(move |cx, rect, _| {
            let icon_box = t.ctrl_height as f64;
            let gap = t.gap as f64;
            let title_h = (t.line_height + 4.0) as f64;
            let desc_h = (t.line_height * 2.0) as f64;
            let total_h = (if icon.is_some() { icon_box + gap } else { 0.0 })
                + title_h
                + if desc_str.is_empty() {
                    0.0
                } else {
                    gap * 0.5 + desc_h
                };

            let mut cur_y = rect.y + ((rect.height - total_h) * 0.5).max(t.pad_y as f64);

            if let Some(svg) = &icon {
                let badge_rect = Rect {
                    x: rect.x + ((rect.width - icon_box) * 0.5).round(),
                    y: cur_y,
                    width: icon_box,
                    height: icon_box,
                };
                cx.fill_rounded_rect(badge_rect, t.radius_ctrl, t.surface_elevated);
                cx.stroke_rounded_rect(badge_rect, t.radius_ctrl, 1.0, t.border);
                let icon_sz = t.icon_size as f64;
                cx.draw_svg(
                    Rect {
                        x: badge_rect.x + ((icon_box - icon_sz) * 0.5).round(),
                        y: badge_rect.y + ((icon_box - icon_sz) * 0.5).round(),
                        width: icon_sz,
                        height: icon_sz,
                    },
                    svg.clone(),
                    t.fg_muted,
                );
                cur_y += icon_box + gap;
            }

            let content_w = (rect.width - t.pad_x as f64 * 2.0).max(0.0);
            cx.draw_text_centered(
                Rect {
                    x: rect.x + t.pad_x as f64,
                    y: cur_y,
                    width: content_w,
                    height: title_h,
                },
                &title_str,
                TextStyle::new(t.font_size + 2.0, GeistTokens::rgb(t.fg)).weight(600),
            );
            cur_y += title_h + gap * 0.5;

            if !desc_str.is_empty() {
                cx.draw_text_centered(
                    Rect {
                        x: rect.x + t.pad_x as f64,
                        y: cur_y,
                        width: content_w,
                        height: desc_h,
                    },
                    &desc_str,
                    TextStyle::new(t.font_size, GeistTokens::rgb(t.fg_muted)),
                );
            }
        })
}
