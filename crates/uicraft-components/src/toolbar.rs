//! Neutral Toolbar recipe — roving-focus action buttons (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add toolbar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn toolbar_container_part(toolbar: &Toolbar, id: NodeId, label: &'static str) -> PartSpec {
    PartSpec::new(id).semantics(toolbar.container_semantics(id, label, Rect::default()))
}

pub fn toolbar_button_width(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = tokens
        .themed("toolbar", ThemeRole::Control)
        .resolve(&PartState::new());
    let text = TextStyle {
        size: style.font_size.unwrap_or(tokens.font_size),
        bold: style.font_bold.unwrap_or(false),
        weight: style.font_weight,
        family: style.font_family.unwrap_or_default(),
        italic: style.font_italic.unwrap_or(false),
        ..tokens.control_text(tokens.fg)
    };
    let metrics = engine.measure_text(label, text, None, scale);
    f64::from(metrics.width + 2.0 * tokens.pad_x).ceil()
}

pub fn toolbar_button_part(
    toolbar: &Toolbar,
    id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = toolbar.is_disabled(id);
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
                .with_flag(PartStateFlags::PRESSED, toolbar.is_pressed(id))
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label)
        .semantics(toolbar.button_semantics(id, label, Rect::default()))
        .style(tokens.themed("toolbar", ThemeRole::Control))
}
