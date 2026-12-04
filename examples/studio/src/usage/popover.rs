use uicraft::prelude::*;
use uicraft_components::{
    popover::{mount_popover, popover_trigger_part},
    tokens::{GeistTokens, ThemeRole},
};

pub const TRIGGER_LABEL: &str = "Notification settings";
pub const POPOVER_TITLE: &str = "Notification settings";
pub const POPOVER_DESCRIPTION: &str = "Pause or resume workspace alerts without leaving this view.";
pub const ACTION_PAUSE_LABEL: &str = "Pause alerts";
pub const ACTION_RESUME_LABEL: &str = "Resume alerts";
pub const CLOSE_LABEL: &str = "Done";
pub const POPOVER_WIDTH: f64 = 320.0;

pub const fn status_text(alerts_paused: bool) -> &'static str {
    if alerts_paused {
        "Alerts: Paused"
    } else {
        "Alerts: Active"
    }
}

pub const fn action_label(alerts_paused: bool) -> &'static str {
    if alerts_paused {
        ACTION_RESUME_LABEL
    } else {
        ACTION_PAUSE_LABEL
    }
}

pub fn create_popover(
    trigger_id: NodeId,
    content_id: NodeId,
    action_id: NodeId,
    close_id: NodeId,
) -> Popover {
    Popover::new(trigger_id, content_id, [action_id, close_id])
}

pub fn measure_trigger(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> Size {
    let resolved = tokens
        .role_style(ThemeRole::Control)
        .resolve(&PartState::new());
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
    popover: &Popover,
    status_id: NodeId,
    alerts_paused: bool,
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
    let trigger_part = popover_trigger_part(
        popover,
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
    let status = status_text(alerts_paused);
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status).with_live(LiveRegion::Polite),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status, status_style);
            }),
        status_bounds,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn mount_popover_overlay(
    tree: &mut UnstyledTree,
    popover: &Popover,
    [title_id, description_id]: [NodeId; 2],
    action: &Button,
    close: &Button,
    alerts_paused: bool,
    viewport: Size,
    tokens: &GeistTokens,
) {
    let Some(anchor) = tree.bounds_of(popover.trigger_id()) else {
        return;
    };
    mount_popover(
        tree,
        popover,
        title_id,
        description_id,
        action,
        close,
        POPOVER_TITLE,
        POPOVER_DESCRIPTION,
        action_label(alerts_paused),
        CLOSE_LABEL,
        anchor,
        POPOVER_WIDTH,
        viewport,
        tokens,
    );
}

// Non-modal: keep background clickable, keep popover open on action clicks, and restore trigger focus on Escape or Done.
pub fn handle_event(
    popover: &mut Popover,
    action: &mut Button,
    close: &mut Button,
    alerts_paused: &mut bool,
    event: &InputEvent,
) -> Vec<Effect> {
    let was_open = popover.is_open();
    let mut effects = popover.handle_event(event);
    if !was_open && popover.is_open() {
        let mut focused = action.set_focused(true);
        if focused.is_empty() {
            focused = close.set_focused(true);
        }
        effects.extend(focused);
        return effects;
    }
    if was_open && !popover.is_open() {
        let _ = action.set_focused(false);
        let _ = close.set_focused(false);
        return effects;
    }
    if popover.is_open() {
        let action_eff = action.handle_event(event);
        let close_eff = close.handle_event(event);
        if close_eff.contains(&Effect::SetFocus(close.id())) {
            let _ = action.set_focused(false);
        } else if action_eff.contains(&Effect::SetFocus(action.id())) {
            let _ = close.set_focused(false);
        }
        if action_eff.contains(&Effect::Activated(action.id())) {
            *alerts_paused = !*alerts_paused;
        }
        effects.extend(action_eff);
        effects.extend(close_eff);
        if effects.contains(&Effect::Activated(close.id())) {
            let _ = action.set_focused(false);
            let _ = close.set_focused(false);
            effects.extend(popover.close(true));
        }
    }
    effects
}
