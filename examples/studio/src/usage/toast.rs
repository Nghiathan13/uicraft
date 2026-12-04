use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    toast::mount_toast_stack,
    tokens::GeistTokens,
};

pub const ADD_LABEL: &str = "Show toast";
pub const ERROR_LABEL: &str = "Show error toast";
pub const INFO_TITLE: &str = "Changes saved";
pub const INFO_DESCRIPTION: &str = "Workspace settings synced.";
pub const INFO_ACTION_LABEL: &str = "Undo";
pub const ERROR_TITLE: &str = "Sync failed";
pub const ERROR_DESCRIPTION: &str = "Unable to reach server.";
pub const INFO_DURATION_MS: u64 = 5_000;
pub const ERROR_DURATION_MS: u64 = 6_000;
pub const MAX_VISIBLE_TOASTS: usize = 3;
pub const DYNAMIC_NODE_BASE: u64 = 70_000;
pub const DYNAMIC_TIMER_BASE: u64 = 100;

pub fn create_toasts(add_id: NodeId, error_id: NodeId) -> ([Button; 2], ToastQueue) {
    (
        [Button::new(add_id), Button::new(error_id)],
        ToastQueue::new(MAX_VISIBLE_TOASTS),
    )
}

pub fn status_text(queue: &ToastQueue, last_event: &str) -> String {
    format!(
        "Active toasts: {} · Last event: {last_event}",
        queue.items().len()
    )
}

pub fn measure_triggers(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> [Size; 2] {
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
    [ADD_LABEL, ERROR_LABEL].map(|label| {
        let width = engine
            .measure_text_aligned(label, style, align, None, scale)
            .width;
        let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
        Size {
            width: (width + 2.0 * f64::from(tokens.pad_x)).ceil(),
            height: f64::from(tokens.ctrl_height),
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn mount_controls(
    tree: &mut UnstyledTree,
    triggers: &[Button; 2],
    queue: &ToastQueue,
    status_id: NodeId,
    last_event: &str,
    area: Rect,
    sizes: [Size; 2],
    tokens: &GeistTokens,
) {
    let gap = f64::from(tokens.gap);
    let line = f64::from(tokens.line_height);
    let fit = ((area.width - gap).max(0.0) / (sizes[0].width + sizes[1].width).max(1.0)).min(1.0);
    let widths = [sizes[0].width * fit, sizes[1].width * fit];
    let row_w = widths[0] + gap + widths[1];
    let total_h = sizes[0].height + gap + line;
    let mut x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    for ((trigger, label), (width, size)) in triggers
        .iter()
        .zip([ADD_LABEL, ERROR_LABEL])
        .zip(widths.into_iter().zip(sizes))
    {
        let rect = Rect {
            x,
            y,
            width,
            height: size.height,
        };
        tree.add_overlay(
            button_part(trigger, label, tokens.control_layout(width as f32), tokens).z_index(1),
            rect,
        );
        x += width + gap;
    }

    let status_w = (area.width - 2.0 * f64::from(tokens.pad_x))
        .clamp(0.0, 420.0)
        .max(row_w.min(area.width));
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: y + sizes[0].height + gap,
        width: status_w,
        height: line,
    };
    let status = status_text(queue, last_event);
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status.clone(), status_style);
            }),
        status_rect,
    );
}

pub fn mount_toasts(
    tree: &mut UnstyledTree,
    queue: &ToastQueue,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_toast_stack(tree, queue, viewport, tokens);
}

pub fn push_toast(
    queue: &mut ToastQueue,
    next_seq: &mut u64,
    error: bool,
    now: Timestamp,
) -> Vec<Effect> {
    let seq = *next_seq;
    *next_seq += 1;
    let card_id = NodeId(DYNAMIC_NODE_BASE + seq * 3);
    let action_id = NodeId(DYNAMIC_NODE_BASE + seq * 3 + 1);
    let dismiss_id = NodeId(DYNAMIC_NODE_BASE + seq * 3 + 2);
    let timer_id = TimerId(DYNAMIC_TIMER_BASE + seq);

    let item = if error {
        ToastItem::new(card_id, timer_id, ERROR_TITLE, ERROR_DURATION_MS)
            .with_description(ERROR_DESCRIPTION)
            .with_tone(ToastTone::Error)
            .with_dismiss(dismiss_id)
    } else {
        ToastItem::new(card_id, timer_id, INFO_TITLE, INFO_DURATION_MS)
            .with_description(INFO_DESCRIPTION)
            .with_tone(ToastTone::Info)
            .with_action(action_id, INFO_ACTION_LABEL)
            .with_dismiss(dismiss_id)
    };
    queue.push_item(item, now)
}

pub fn handle_event(
    triggers: &mut [Button; 2],
    queue: &mut ToastQueue,
    next_seq: &mut u64,
    last_event: &mut String,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    for trigger in triggers.iter_mut() {
        effects.extend(trigger.handle_event(event));
    }

    let add_id = triggers[0].id();
    let error_id = triggers[1].id();
    if effects.contains(&Effect::Activated(add_id)) {
        *last_event = "Shown: Changes saved".to_owned();
        effects.extend(push_toast(queue, next_seq, false, now));
    } else if effects.contains(&Effect::Activated(error_id)) {
        *last_event = "Shown: Sync failed".to_owned();
        effects.extend(push_toast(queue, next_seq, true, now));
    }

    let expired_timer = matches!(event, InputEvent::TimerFired(id) if queue.items().iter().any(|t| t.timer_id == *id));
    let is_escape = matches!(
        event,
        InputEvent::KeyDown {
            key: Key::Escape,
            repeat: false,
            modifiers,
        } if !(modifiers.ctrl || modifiers.alt || modifiers.meta)
    );
    let action_ids: Vec<NodeId> = queue.items().iter().filter_map(|t| t.action_id).collect();
    let dismiss_ids: Vec<NodeId> = queue.items().iter().filter_map(|t| t.dismiss_id).collect();

    let toast_eff = queue.handle_event_at(event, now);
    if toast_eff
        .iter()
        .any(|eff| matches!(eff, Effect::Activated(id) if action_ids.contains(id)))
    {
        *last_event = "Undo".to_owned();
    } else if toast_eff
        .iter()
        .any(|eff| matches!(eff, Effect::Activated(id) if dismiss_ids.contains(id)))
        || (is_escape
            && toast_eff
                .iter()
                .any(|eff| matches!(eff, Effect::OpenChanged { open: false, .. })))
    {
        *last_event = "Dismissed".to_owned();
    } else if expired_timer
        && toast_eff
            .iter()
            .any(|eff| matches!(eff, Effect::OpenChanged { open: false, .. }))
    {
        *last_event = "Expired".to_owned();
    }
    effects.extend(toast_eff);
    effects
}
