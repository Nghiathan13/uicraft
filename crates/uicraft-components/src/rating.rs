//! Geist rating slider with equal hit cells and whole or half-filled vector stars.
//! Install with `uicraft add rating`.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn rating_size(rating: &RatingGroup, tokens: &GeistTokens) -> Size {
    let height = f64::from(tokens.ctrl_height);
    Size {
        width: f64::from(rating.max_stars()) * height,
        height,
    }
}

pub fn rating_part(
    rating: &RatingGroup,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let value = rating.display_value();
    let max = rating.max_stars();
    let icon_size = f64::from(tokens.icon_size);
    let disabled = rating.is_disabled();
    let read_only = rating.is_read_only();
    let empty = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg_muted
    };
    let filled = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    PartSpec::new(rating.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if read_only {
            CursorIcon::Default
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::READ_ONLY, read_only)
                .with_flag(PartStateFlags::PRESSED, rating.is_pressed()),
        )
        .semantics(rating.semantics_node(label, Rect::default()))
        .style(tokens.themed("rating", ThemeRole::Control))
        .render_slot(move |cx, bounds, _| {
            let cell_width = bounds.width / f64::from(max);
            let size = icon_size.min(cell_width).min(bounds.height);
            if size <= 0.0 {
                return;
            }
            let stroke = StrokeStyle::new(1.5).with_join(LineJoin::Round);
            for index in 0..max {
                let center_x = bounds.x + cell_width * (f64::from(index) + 0.5);
                let icon = Rect {
                    x: center_x - size * 0.5,
                    y: bounds.y + (bounds.height - size) * 0.5,
                    width: size,
                    height: size,
                };
                let path = star_path(icon);
                let fraction = (value - f64::from(index)).clamp(0.0, 1.0);
                if fraction == 1.0 {
                    cx.fill_path(path.clone(), PathFillRule::NonZero, filled);
                } else if fraction > 0.0 {
                    cx.push_clip(Rect {
                        width: icon.width * fraction,
                        ..icon
                    });
                    cx.fill_path(path.clone(), PathFillRule::NonZero, filled);
                    cx.pop_clip();
                }
                cx.stroke_path(
                    path,
                    stroke.clone(),
                    if fraction == 1.0 { filled } else { empty },
                );
            }
        })
}

fn star_path(rect: Rect) -> VectorPath {
    const POINTS: [(f64, f64); 10] = [
        (0.50, 0.06),
        (0.63, 0.35),
        (0.96, 0.38),
        (0.71, 0.61),
        (0.79, 0.92),
        (0.50, 0.75),
        (0.21, 0.92),
        (0.29, 0.61),
        (0.04, 0.38),
        (0.37, 0.35),
    ];
    let coordinates = |(x, y)| {
        (
            (rect.x + x * rect.width) as f32,
            (rect.y + y * rect.height) as f32,
        )
    };
    let mut path = VectorPathBuilder::with_capacity(11);
    let (x, y) = coordinates(POINTS[0]);
    path.move_to(x, y);
    for point in POINTS.into_iter().skip(1) {
        let (x, y) = coordinates(point);
        path.line_to(x, y);
    }
    path.close();
    path.build()
}
