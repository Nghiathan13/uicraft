//! Neutral AvatarGroup recipe — overlapping `32x32` circular avatars with canvas ring + `+N` overflow.
//! Installed via `uicraft add avatar-group`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn avatar_group_part(
    id: NodeId,
    initials: &[&str],
    max_visible: usize,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let cap = max_visible.max(1);
    let visible: Vec<String> = initials.iter().take(cap).map(|s| (*s).to_string()).collect();
    let overflow = initials.len().saturating_sub(cap);
    let slots = visible.len() + usize::from(overflow > 0);
    let d = tokens.ctrl_height;
    let step = d * 0.72;
    let total_w = if slots == 0 {
        0.0
    } else {
        d + (slots - 1) as f32 * step
    };
    let t = *tokens;

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(total_w),
                height: taffy::Dimension::length(d),
            },
            ..Default::default()
        })
        .semantics(SemanticsNode::new(id, Role::Group, aria_label))
        .render_slot(move |cx, rect, _| {
            let size = d as f64;
            let stride = step as f64;

            for (idx, label) in visible.iter().enumerate() {
                let circle = Rect {
                    x: rect.x + idx as f64 * stride,
                    y: rect.y,
                    width: size,
                    height: size,
                };
                cx.fill_rounded_rect(circle, 999.0, t.surface_elevated);
                cx.stroke_rounded_rect(circle, 999.0, 2.0, t.canvas);
                cx.stroke_rounded_rect(circle, 999.0, 1.0, t.border);
                cx.draw_text_centered(
                    circle,
                    label,
                    TextStyle::new(t.font_size, GeistTokens::rgb(t.fg)).weight(600),
                );
            }

            if overflow > 0 {
                let badge = Rect {
                    x: rect.x + visible.len() as f64 * stride,
                    y: rect.y,
                    width: size,
                    height: size,
                };
                let badge_text = format!("+{overflow}");
                cx.fill_rounded_rect(badge, 999.0, t.surface_hover);
                cx.stroke_rounded_rect(badge, 999.0, 2.0, t.canvas);
                cx.stroke_rounded_rect(badge, 999.0, 1.0, t.border_strong);
                cx.draw_text_centered(
                    badge,
                    &badge_text,
                    TextStyle::new(t.font_size - 1.0, GeistTokens::rgb(t.fg_muted)).weight(600),
                );
            }
        })
}
