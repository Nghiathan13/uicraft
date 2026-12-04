use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    dialog::mount_dialog_overlay_with_title,
    tokens::GeistTokens,
};

pub const TRIGGER_LABEL: &str = "Open dialog";
pub const DIALOG_TITLE: &str = "Apply tuning profile?";

pub fn measure_trigger(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> Size {
    let resolved = button_style(tokens).resolve(&PartState::new());
    let style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..TextStyle::default()
    };
    let align = resolved.text_align.unwrap_or(TextAlign::Center);
    let width = engine
        .measure_text_aligned(TRIGGER_LABEL, style, align, None, scale)
        .width;
    Size {
        width: f64::from(width + 2.0 * tokens.pad_x).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

pub fn mount_trigger(
    tree: &mut UnstyledTree,
    trigger: &Button,
    area: Rect,
    size: Size,
    tokens: &GeistTokens,
) {
    let bounds = Rect {
        x: area.x + (area.width - size.width).max(0.0) * 0.5,
        y: area.y + (area.height - size.height).max(0.0) * 0.5,
        width: size.width,
        height: size.height,
    };
    let trigger = button_part(
        trigger,
        TRIGGER_LABEL,
        tokens.control_layout(size.width as f32),
        tokens,
    );
    tree.add_overlay(trigger.z_index(1), bounds);
}

pub fn mount_dialog(
    tree: &mut UnstyledTree,
    dialog: &Dialog,
    ids: [NodeId; 4],
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_dialog_overlay_with_title(tree, dialog, ids, DIALOG_TITLE, viewport, tokens);
}

// While open, route input only to the dialog and apply its focus effects.
pub fn handle_event(trigger: &mut Button, dialog: &mut Dialog, event: &InputEvent) -> Vec<Effect> {
    if dialog.is_open() {
        return dialog.handle_event(event);
    }
    let mut effects = trigger.handle_event(event);
    if effects.contains(&Effect::Activated(trigger.id())) {
        effects.extend(dialog.open(Some(trigger.id())));
    }
    effects
}
