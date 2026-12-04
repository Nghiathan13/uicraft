use uicraft::prelude::*;
use uicraft_components::{
    alert_dialog::mount_alert_dialog,
    button::{button_part, button_style},
    tokens::GeistTokens,
};

pub const TRIGGER_LABEL: &str = "Delete project";
pub const DIALOG_TITLE: &str = "Delete project?";
pub const DIALOG_DESCRIPTION: &str =
    "This permanently removes the project and its build history. This action cannot be undone.";
pub const CANCEL_LABEL: &str = "Cancel";
pub const CONFIRM_LABEL: &str = "Delete";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertDialogStatus {
    #[default]
    Active,
    Cancelled,
    Deleted,
}

impl AlertDialogStatus {
    pub const fn text(self) -> &'static str {
        match self {
            Self::Active => "Status: Active",
            Self::Cancelled => "Status: Cancelled",
            Self::Deleted => "Status: Deleted",
        }
    }
}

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
    let pixel_scale = f64::from(scale.max(0.01));
    let width = engine
        .measure_text_aligned(TRIGGER_LABEL, style, align, None, scale)
        .width;
    let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
    Size {
        width: (width + 2.0 * f64::from(tokens.pad_x)).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

pub fn mount_trigger(
    tree: &mut UnstyledTree,
    trigger: &Button,
    status_id: NodeId,
    status: AlertDialogStatus,
    area: Rect,
    size: Size,
    tokens: &GeistTokens,
) {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let total_h = size.height + gap + line;
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    let trigger_bounds = Rect {
        x: area.x + (area.width - size.width).max(0.0) * 0.5,
        y: top_y,
        width: size.width,
        height: size.height,
    };
    let trigger_part = button_part(
        trigger,
        TRIGGER_LABEL,
        tokens.control_layout(size.width as f32),
        tokens,
    );
    tree.add_overlay(trigger_part.z_index(1), trigger_bounds);

    let status_w = (area.width - 2.0 * f64::from(tokens.pad_x))
        .clamp(0.0, 240.0)
        .max(size.width.min(area.width));
    let status_bounds = Rect {
        x: area.x + (area.width - status_w).max(0.0) * 0.5,
        y: trigger_bounds.y + size.height + gap,
        width: status_w,
        height: line,
    };
    let status_text = status.text();
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status_text)
                    .with_live(LiveRegion::Polite),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status_text, status_style);
            }),
        status_bounds,
    );
}

pub fn mount_dialog(
    tree: &mut UnstyledTree,
    dialog: &AlertDialog,
    [backdrop, title, description]: [NodeId; 3],
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_alert_dialog(
        tree,
        dialog,
        backdrop,
        title,
        description,
        DIALOG_TITLE,
        DIALOG_DESCRIPTION,
        CANCEL_LABEL,
        CONFIRM_LABEL,
        viewport,
        tokens,
    );
}

// While open, route input only to the alert dialog and record the user's explicit choice.
pub fn handle_event(
    trigger: &mut Button,
    dialog: &mut AlertDialog,
    status: &mut AlertDialogStatus,
    event: &InputEvent,
) -> Vec<Effect> {
    if dialog.is_open() {
        let effects = dialog.handle_event(event);
        if effects.contains(&Effect::Activated(dialog.cancel_id())) {
            *status = AlertDialogStatus::Cancelled;
        } else if effects.contains(&Effect::Activated(dialog.confirm_id())) {
            *status = AlertDialogStatus::Deleted;
        }
        return effects;
    }
    let mut effects = trigger.handle_event(event);
    if effects.contains(&Effect::Activated(trigger.id())) {
        effects.extend(dialog.open(Some(trigger.id())));
    }
    effects
}
