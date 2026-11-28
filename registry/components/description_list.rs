//! Neutral DescriptionList / Property Inspector recipe — 2-column desktop `Key : Value` rows.
//! Spec: `row h=32 · font=12 · lh=16 · pad=8x12 · r=12` outer surface.
//! Installed via `uicraft add description-list`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn description_list_container_part(
    id: NodeId,
    aria_label: &'static str,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_col(0.0);
    layout.size.width = taffy::Dimension::length(width);

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Region, aria_label))
        .style(tokens.surface_style())
}

pub fn description_list_row_part(
    id: NodeId,
    key: impl Into<String>,
    value: impl Into<String>,
    key_width: f32,
    total_width: f32,
    show_divider: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let key_str = key.into();
    let val_str = value.into();
    let t = *tokens;

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(total_width),
                height: taffy::Dimension::length(tokens.ctrl_height),
            },
            ..Default::default()
        })
        .semantics(SemanticsNode::new(id, Role::Group, format!("{key_str}: {val_str}")))
        .render_slot(move |cx, rect, _| {
            let pad_x = t.pad_x as f64;
            let lh = t.line_height as f64;
            let text_y = rect.y + ((rect.height - lh) * 0.5).round();
            let kw = (key_width as f64).min((rect.width - pad_x * 2.0).max(0.0));

            cx.draw_text_left(
                Rect {
                    x: rect.x + pad_x,
                    y: text_y,
                    width: kw,
                    height: lh,
                },
                &key_str,
                TextStyle::new(t.font_size, GeistTokens::rgb(t.fg_muted)),
            );

            let val_x = rect.x + pad_x + kw + t.gap as f64;
            let val_w = (rect.x + rect.width - val_x - pad_x).max(0.0);
            cx.draw_text_right(
                Rect {
                    x: val_x,
                    y: text_y,
                    width: val_w,
                    height: lh,
                },
                &val_str,
                TextStyle::new(t.font_size, GeistTokens::rgb(t.fg)).weight(500),
            );

            if show_divider {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + pad_x,
                        y: rect.y + rect.height - 1.0,
                        width: (rect.width - pad_x * 2.0).max(0.0),
                        height: 1.0,
                    },
                    0.0,
                    t.border,
                );
            }
        })
}
