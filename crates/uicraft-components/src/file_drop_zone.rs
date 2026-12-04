//! Geist file drop surface and named picker/attachment buttons.
//! Installed via `uicraft add file-drop-zone`.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

fn frame_part(
    zone: &FileDropZone,
    id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let style = tokens
        .role_style(ThemeRole::Surface)
        .when(
            PartStateFlags::NONE,
            BoxStyle::new().text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::HIGHLIGHTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.ring)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new().text_color(GeistTokens::rgb(tokens.fg_disabled)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        );
    PartSpec::new(id)
        .layout(layout)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::HIGHLIGHTED, zone.is_drag_over())
                .with_flag(PartStateFlags::DISABLED, zone.is_disabled()),
        )
        .style(tokens.themed_only("file_drop_zone", style))
}

/// Standalone surface for hosts that provide their own picker trigger and attachments.
pub fn file_drop_zone_part(
    zone: &FileDropZone,
    zone_id: NodeId,
    prompt: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let count = zone.accepted().len();
    let caption = if count == 0 {
        prompt.to_owned()
    } else {
        format!("{count} file(s) attached")
    };
    frame_part(zone, zone_id, layout, tokens)
        .interactive(true)
        .cursor(if zone.is_disabled() {
            CursorIcon::NotAllowed
        } else if zone.is_drag_over() {
            CursorIcon::Copy
        } else {
            CursorIcon::Pointer
        })
        .text(caption)
        .semantics(
            SemanticsNode::new(zone_id, Role::Region, prompt.to_owned())
                .with_disabled(zone.is_disabled()),
        )
}

pub fn file_drop_surface_part(zone: &FileDropZone, label: &str, tokens: &GeistTokens) -> PartSpec {
    frame_part(zone, zone.id(), taffy::Style::default(), tokens)
        .semantics(zone.region_semantics(label.to_owned(), Rect::default()))
}

pub fn file_drop_trigger_part(
    zone: &FileDropZone,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let semantics = zone.trigger_semantics(label, Rect::default());
    control_part(zone, semantics, layout, tokens)
}

pub fn file_drop_remove_part(
    zone: &FileDropZone,
    file: &AcceptedFile,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let semantics = zone.remove_semantics(file, Rect::default());
    control_part(zone, semantics, layout, tokens)
}

fn control_part(
    zone: &FileDropZone,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let id = semantics.id;
    let disabled = semantics.disabled;
    let label = semantics.label.clone();
    let style = tokens.themed("file_drop_zone_button", ThemeRole::Control);
    let text_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg)
    };
    let text_color = style.clone();
    let pad = f64::from(tokens.pad_x);
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, zone.pressed() == Some(id))
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .style(style)
        .semantics(semantics)
        .render_slot(move |cx, rect, state| {
            let text_style = TextStyle {
                rgb: text_color
                    .resolve(state)
                    .text_color
                    .unwrap_or(text_style.rgb),
                ..text_style
            };
            let caption = Rect {
                x: rect.x + pad,
                width: (rect.width - 2.0 * pad).max(0.0),
                ..rect
            };
            cx.draw_text_centered_cow(caption, label.clone(), text_style);
        })
}
