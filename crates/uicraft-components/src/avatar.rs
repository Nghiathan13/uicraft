//! Neutral Avatar recipe — `32x32` circular initials / image fallback (`font=12 · r=999`).
//! Installed via `uicraft add avatar`. Override `.style(tokens.themed_only("avatar", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn avatar_part(avatar: &Avatar, tokens: &GeistTokens) -> PartSpec {
    avatar_part_with_image(avatar, None, tokens)
}

/// Supply a decoded image after reporting a successful load to the primitive.
pub fn avatar_part_with_image(
    avatar: &Avatar,
    image: Option<&ImageData>,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut part = PartSpec::new(avatar.id())
        .layout(tokens.icon_control_layout())
        .style(
            tokens.themed_only(
                "avatar",
                Style::new().base(
                    BoxStyle::new()
                        .bg(tokens.surface_elevated)
                        .border(1.0, tokens.border)
                        .radius(999.0)
                        .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
                ),
            ),
        );
    part.semantics = avatar.informative_semantics(Rect::default());
    if let Some(image) = image.filter(|_| avatar.shows_image()).cloned() {
        part.render_slot(move |cx, rect, _| {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return;
            }
            let image_width = f64::from(image.width());
            let image_height = f64::from(image.height());
            let scale = (rect.width / image_width).max(rect.height / image_height);
            let width = image_width * scale;
            let height = image_height * scale;
            let cover = Rect {
                x: rect.x + (rect.width - width) * 0.5,
                y: rect.y + (rect.height - height) * 0.5,
                width,
                height,
            };
            let radius = (rect.width.min(rect.height) * 0.5) as f32;
            cx.push_rounded_clip(rect, radius);
            cx.draw_image(cover, image.clone(), 0.0, Color::from_rgb8(255, 255, 255));
            cx.pop_clip();
        })
    } else {
        part.text(avatar.initials())
    }
}
