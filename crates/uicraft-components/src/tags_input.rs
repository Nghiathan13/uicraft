//! Neutral TagsInput recipe — chip pills + inline input (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add tags-input`. Override `.style(...)` freely whenever needed.
//! Mount [`tags_input_status_part`] alongside the field for feedback on removal and validation.

use uicraft::{prelude::*, primitives::TagRejection};

use super::icons::{LucideIcon, with_trailing_icon};
use super::tokens::{GeistTokens, ThemeRole};

pub fn tag_chip_style(tokens: &GeistTokens) -> Style {
    tokens.role_style(ThemeRole::Control)
}

pub fn tag_chip_part(tag: &TagItem, layout: taffy::Style, tokens: &GeistTokens) -> PartSpec {
    let part = PartSpec::new(tag.remove_id)
        .layout(layout)
        .interactive(true)
        .semantics(SemanticsNode::new(
            tag.remove_id,
            Role::Button,
            format!("Remove {}", tag.value),
        ));
    with_trailing_icon(
        part,
        tag.value.clone().into(),
        LucideIcon::X,
        tag_chip_style(tokens),
        tokens,
    )
}

fn chip_label_style(tokens: &GeistTokens) -> TextStyle {
    let resolved = tag_chip_style(tokens).resolve(&PartState::new());
    let size = resolved.font_size.unwrap_or(tokens.font_size);
    TextStyle {
        size,
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        rgb: resolved
            .text_color
            .unwrap_or_else(|| GeistTokens::rgb(tokens.fg)),
        line_height: Some(tokens.line_height / size.max(1.0)),
        overflow: TextOverflow::Ellipsis,
        ..TextStyle::default()
    }
}

pub fn tag_chip_size(
    tag: &TagItem,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let width = engine
        .measure_text(&tag.value, chip_label_style(tokens), None, scale)
        .width;
    Size {
        width: f64::from(width + 2.0 * tokens.pad_x + tokens.gap + tokens.icon_size).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

/// A remove button with the current press state and room for its remove mark.
pub fn tag_remove_part(
    tags: &TagsInput,
    tag: &TagItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let semantics = tags.remove_semantics(tag, Rect::default());
    let disabled = semantics.disabled;
    let highlighted = tags
        .highlighted_tag()
        .and_then(|index| tags.tags().get(index))
        == Some(tag);
    let mut text = chip_label_style(tokens);
    if disabled {
        text.rgb = GeistTokens::rgb(tokens.fg_disabled);
    }
    let label = tag.value.clone();
    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let icon = f64::from(tokens.icon_size);
    let close = LucideIcon::X.icon();
    let line_height = f64::from(tokens.line_height);
    PartSpec::new(tag.remove_id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(
                    PartStateFlags::PRESSED,
                    tags.is_remove_pressed(tag.remove_id),
                )
                .with_flag(PartStateFlags::SELECTED, highlighted),
        )
        .semantics(semantics)
        .style(tag_chip_style(tokens).when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(tokens.surface_active),
        ))
        .render_slot(move |cx, rect, _| {
            let line = Rect {
                y: rect.y + (rect.height - line_height).max(0.0) * 0.5,
                height: line_height.min(rect.height),
                ..rect
            };
            let width = (rect.width - 2.0 * pad).max(0.0);
            let icon_width = icon.min(width);
            let label_width = (width - icon_width - gap).max(0.0);
            cx.draw_text_left(
                Rect {
                    x: rect.x + pad,
                    width: label_width,
                    ..line
                },
                &label,
                text,
            );
            let size = icon_width.min(rect.height);
            let (r, g, b) = text.rgb;
            if size > 0.0 {
                cx.draw_svg(
                    Rect {
                        x: rect.x + pad + width - icon_width,
                        y: rect.y + (rect.height - size) * 0.5,
                        width: size,
                        height: size,
                    },
                    close.clone(),
                    Color::from_rgb8(r, g, b),
                );
            }
        })
}

pub fn tags_input_part(
    tags: &TagsInput,
    input_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut semantics = tags.input_semantics(Rect::default());
    semantics.id = input_id;
    if !placeholder.is_empty() {
        semantics = semantics.with_placeholder(placeholder);
    }
    let disabled = tags.is_disabled();
    let invalid = semantics.invalid == Some(InvalidState::True);
    let text = tokens.control_text(if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    });
    let hint = tokens.control_text(if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg_muted
    });
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let part = editor_text_part(
        tags.editor(),
        placeholder,
        hint,
        TextEditPaintStyle::new(text, selection, tokens.fg),
    )
    .with_insets(0.0, f64::from(tokens.pad_x), 0.0, f64::from(tokens.pad_x));
    PartSpec::new(input_id)
        .layout(layout)
        .interactive(true)
        .text_input(!disabled)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Text
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::INVALID, invalid)
                .with_flag(PartStateFlags::READ_ONLY, tags.is_read_only()),
        )
        .text_part(part)
        .semantics(semantics)
        .style(tokens.themed("tags_input", ThemeRole::Input))
}

/// Announce the tag marked for removal or the reason an attempted tag was rejected.
pub fn tags_input_status_part(tags: &TagsInput, id: NodeId, tokens: &GeistTokens) -> PartSpec {
    let duplicate = tags.rejections().iter().find_map(|reason| match reason {
        TagRejection::Duplicate(value) => Some(value.as_str()),
        _ => None,
    });
    let limit = tags.rejections().iter().find_map(|reason| match reason {
        TagRejection::LimitReached(limit) => Some(*limit),
        _ => None,
    });
    let message = match (duplicate, limit) {
        (Some(_), Some(limit)) => format!("Duplicate tags skipped. Limit: {limit} tags."),
        (Some(value), None) => format!("Tag already exists: {value}"),
        (None, Some(limit)) => format!("Tag limit reached. Up to {limit} allowed."),
        (None, None) => tags
            .highlighted_tag()
            .and_then(|index| tags.tags().get(index))
            .map(|tag| format!("Backspace or Delete to remove: {}", tag.value))
            .unwrap_or_default(),
    };
    let color = if tags.rejections().is_empty() {
        tokens.fg_muted
    } else {
        tokens.danger
    };
    let style = tokens.control_text(color).overflow(TextOverflow::Ellipsis);
    PartSpec::new(id)
        .semantics(
            SemanticsNode::new(id, Role::Status, message.clone())
                .with_live(LiveRegion::Polite)
                .with_live_atomic(true),
        )
        .render_slot(move |cx, rect, _| {
            if !message.is_empty() {
                cx.draw_text_left(rect, &message, style);
            }
        })
}

pub fn handle_tags_input(
    tags: &mut TagsInput,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    match event {
        InputEvent::PointerDown {
            position,
            target: Some(id),
            button: PointerButton::Primary,
        } if *id == tags.input_id() => {
            if let Some(index) = tree.text_index_at(*id, *position) {
                return tags.pointer_down_at_index(index, *position, now);
            }
        }
        InputEvent::PointerMoved { position, .. } if tags.editor().is_dragging() => {
            if let Some(index) = tree.text_index_at(tags.input_id(), *position) {
                return tags.pointer_move_to_index(index);
            }
        }
        _ => {}
    }
    tags.handle_event(event, now)
}
