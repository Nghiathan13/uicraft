use uicraft::prelude::*;
use uicraft_components::{avatar::avatar_part_with_image, tokens::GeistTokens};

pub const CAPTIONS: [&str; 3] = ["Portrait", "Bảo Trần", "Image unavailable"];

pub struct AvatarPreview {
    pub examples: [Avatar; 3],
    photo: Option<ImageData>,
}

impl AvatarPreview {
    pub fn new([portrait, initials, failed]: [NodeId; 3]) -> Self {
        let source = "studio-portrait.rgba";
        let broken = "incomplete-portrait.rgba";
        let mut portrait = Avatar::new(portrait, "An Nguyễn", Some(source));
        let initials = Avatar::new(initials, CAPTIONS[1], None::<String>).with_decorative(true);
        let mut failed = Avatar::new(failed, "Chi Lê", Some(broken));
        let photo = portrait_fixture();
        if photo.is_some() {
            portrait.mark_loaded_for(source);
        } else {
            portrait.mark_error_for(source);
        }
        if ImageData::from_rgba8(40, 32, vec![0; 4]).is_none() {
            failed.mark_error_for(broken);
        }
        Self {
            examples: [portrait, initials, failed],
            photo,
        }
    }
}

// A small built-in portrait. The host can supply its own decoded RGBA image in the same way.
fn portrait_fixture() -> Option<ImageData> {
    let mut rgba = Vec::with_capacity(40 * 32 * 4);
    for y in 0i32..32 {
        for x in 0i32..40 {
            let dx = x - 20;
            let pixel = if y >= 25 && dx * dx + (y - 35).pow(2) < 13 * 13 {
                [31, 83, 112, 255]
            } else if (14..=16).contains(&y) && matches!(dx, -3 | 3) {
                [57, 38, 37, 255]
            } else if dx * dx * 4 + (y - 15).pow(2) * 3 < 185 && y >= 10 + dx.abs() / 3 {
                [221, 166, 128, 255]
            } else if dx * dx * 3 + (y - 13).pow(2) * 3 < 220 {
                [58, 42, 39, 255]
            } else {
                [191, 215, 229, 255]
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    ImageData::from_rgba8(40, 32, rgba)
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &AvatarPreview,
    captions: [NodeId; 3],
    area: Rect,
    tokens: &GeistTokens,
) {
    let count = preview.examples.len() as f64;
    let width = area.width.min(320.0);
    let cell = width / count;
    let size = f64::from(tokens.ctrl_height).min(cell);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let start = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - size - line - gap) * 0.5).max(0.0);
    let style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    for (index, (avatar, (caption_id, caption))) in preview
        .examples
        .iter()
        .zip(captions.into_iter().zip(CAPTIONS))
        .enumerate()
    {
        let x = start + index as f64 * cell;
        let image = if index == 0 {
            preview.photo.as_ref()
        } else {
            None
        };
        tree.add_overlay(
            avatar_part_with_image(avatar, image, tokens).z_index(1),
            Rect {
                x: x + (cell - size) * 0.5,
                y,
                width: size,
                height: size,
            },
        );
        tree.add_overlay(
            PartSpec::new(caption_id)
                .z_index(1)
                .semantics(SemanticsNode::new(caption_id, Role::Label, caption))
                .render_slot(move |cx, rect, _| cx.draw_text_centered_cow(rect, caption, style)),
            Rect {
                x,
                y: y + size + gap,
                width: cell,
                height: line,
            },
        );
    }
}
