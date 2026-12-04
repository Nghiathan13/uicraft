//! Geist inline editable with a preview button and the shared text editor.
//! Install with `uicraft add editable`.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn editable_part(
    editable: &Editable,
    aria_label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let semantics = editable.semantics_node(aria_label, Rect::default());
    let style = tokens.themed("editable", ThemeRole::Control);
    let base = style.resolve(&PartState::new());
    let size = base.font_size.unwrap_or(tokens.font_size);
    let text = TextStyle {
        size,
        rgb: GeistTokens::rgb(tokens.fg),
        weight: base.font_weight,
        family: base.font_family.unwrap_or_default(),
        bold: base.font_bold.unwrap_or(false),
        italic: base.font_italic.unwrap_or(false),
        line_height: Some(tokens.line_height / size.max(1.0)),
        ..TextStyle::default()
    };
    let pad = f64::from(tokens.pad_x);
    if editable.is_editing() {
        let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
        let editor = editor_text_part(
            editable.editor(),
            "",
            text,
            TextEditPaintStyle::new(text, selection, tokens.fg),
        )
        .with_insets(0.0, pad, 0.0, pad);
        return PartSpec::new(editable.id())
            .layout(layout)
            .interactive(true)
            .text_input(true)
            .cursor(CursorIcon::Text)
            .text_part(editor)
            .semantics(semantics)
            .style(tokens.role_style(ThemeRole::Input));
    }

    let title = if editable.value().is_empty() {
        aria_label
    } else {
        editable.value()
    }
    .to_owned();
    let line_height = f64::from(tokens.line_height);
    let foreground = style.clone();
    let interactive = !editable.is_disabled() && !editable.is_read_only();
    PartSpec::new(editable.id())
        .layout(layout)
        .interactive(interactive)
        .cursor(if interactive {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, editable.is_pressed())
                .with_flag(PartStateFlags::DISABLED, editable.is_disabled())
                .with_flag(PartStateFlags::READ_ONLY, editable.is_read_only()),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let height = line_height.min(rect.height);
            let line = Rect {
                x: rect.x + pad,
                y: rect.y + (rect.height - height) * 0.5,
                width: (rect.width - pad * 2.0).max(0.0),
                height,
            };
            let rgb = foreground.resolve(state).text_color.unwrap_or(text.rgb);
            cx.draw_text_left(
                line,
                &title,
                TextStyle { rgb, ..text }.overflow(TextOverflow::Ellipsis),
            );
        })
}

/// Use the prepared editor geometry for pointer selection and delegate other events to Editable.
pub fn handle_editable(
    editable: &mut Editable,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    handle_editable_with_modifiers(editable, tree, event, Modifiers::default(), now)
}

/// Route pointer events with the current modifiers from the runtime.
pub fn handle_editable_with_modifiers(
    editable: &mut Editable,
    tree: &UnstyledTree,
    event: &InputEvent,
    modifiers: Modifiers,
    now: Timestamp,
) -> Vec<Effect> {
    match event {
        InputEvent::PointerDown {
            position,
            target: Some(id),
            button: PointerButton::Primary,
        } if editable.is_editing() && *id == editable.id() => {
            if let Some(index) = tree.text_index_at(*id, *position) {
                return editable.pointer_down_at_position(index, *position, modifiers.shift, now);
            }
        }
        InputEvent::PointerMoved { position, .. } if editable.is_dragging() => {
            if let Some(index) = tree.text_index_at(editable.id(), *position) {
                return editable.pointer_move_to_index(index);
            }
        }
        InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
            ..
        } if editable.has_outside_press() => {
            // The other control may own pointer capture, so inspect the actual release point.
            return editable.handle_event(
                &InputEvent::PointerUp {
                    position: *position,
                    button: PointerButton::Primary,
                    target: tree.hit_test(*position),
                },
                now,
            );
        }
        _ => {}
    }
    editable.handle_event(event, now)
}
