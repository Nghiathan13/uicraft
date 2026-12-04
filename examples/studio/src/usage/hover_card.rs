use uicraft::prelude::*;
use uicraft_components::{
    hover_card::{hover_card_trigger_part, mount_hover_card},
    tokens::{GeistTokens, ThemeRole},
};

pub const TRIGGER_LABEL: &str = "@uicraft";
pub const CARD_MONOGRAM: &str = "UC";
pub const CARD_TITLE: &str = "UICraft";
pub const CARD_HANDLE: &str = "@uicraft";
pub const CARD_DESCRIPTION: &str =
    "Headless Rust UI primitives with WAI-ARIA 1.2 semantics and GPU rendering.";
pub const ACTION_FOLLOW_LABEL: &str = "Follow";
pub const ACTION_FOLLOWING_LABEL: &str = "Following";
pub const CARD_WIDTH: f64 = 320.0;
pub const OPEN_DELAY_MS: u64 = 250;
pub const CLOSE_DELAY_MS: u64 = 150;

pub const fn status_text(following: bool) -> &'static str {
    if following {
        "Following: Yes"
    } else {
        "Following: No"
    }
}

pub const fn action_label(following: bool) -> &'static str {
    if following {
        ACTION_FOLLOWING_LABEL
    } else {
        ACTION_FOLLOW_LABEL
    }
}

pub fn create_hover_card(
    trigger_id: NodeId,
    card_id: NodeId,
    action_id: NodeId,
    timer_id: TimerId,
) -> (Button, HoverCard, Button) {
    (
        Button::new(trigger_id),
        HoverCard::new(trigger_id, card_id, timer_id).with_delays(OPEN_DELAY_MS, CLOSE_DELAY_MS),
        Button::new(action_id),
    )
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

#[allow(clippy::too_many_arguments)]
pub fn mount_trigger(
    tree: &mut UnstyledTree,
    card: &HoverCard,
    trigger: &Button,
    status_id: NodeId,
    following: bool,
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
    let trigger_part = hover_card_trigger_part(
        card,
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
    let status = status_text(following);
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

pub fn mount_hover_card_overlay(
    tree: &mut UnstyledTree,
    card: &mut HoverCard,
    [title_id, description_id]: [NodeId; 2],
    action: &Button,
    following: bool,
    viewport: Size,
    tokens: &GeistTokens,
) {
    let Some(anchor) = tree.bounds_of(card.trigger_id()) else {
        return;
    };
    let heights = mount_hover_card(
        tree,
        card,
        title_id,
        description_id,
        action,
        CARD_MONOGRAM,
        CARD_TITLE,
        CARD_HANDLE,
        CARD_DESCRIPTION,
        action_label(following),
        anchor,
        CARD_WIDTH,
        viewport,
        tokens,
    );
    card.set_content_heights(heights.viewport, heights.content);
}

// Keep the background interactive and route trigger and card events.
#[allow(clippy::too_many_arguments)]
pub fn handle_event(
    trigger: &mut Button,
    card: &mut HoverCard,
    action: &mut Button,
    following: &mut bool,
    trigger_rect: Rect,
    card_rect: Option<Rect>,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    let was_open = card.is_open();
    let mut effects = match event {
        InputEvent::PointerMoved { .. }
        | InputEvent::PointerWheel { .. }
        | InputEvent::TimerFired(_) => card.handle_event(event, now, trigger_rect, card_rect),
        InputEvent::PointerDown {
            button: PointerButton::Primary,
            target,
            ..
        } => {
            let mut eff = trigger.handle_event(event);
            if (was_open && *target == Some(action.id()))
                || action.is_focused()
                || action.is_pressed()
            {
                eff.extend(action.handle_event(event));
            }
            eff.extend(card.handle_event(event, now, trigger_rect, card_rect));
            eff
        }
        InputEvent::PointerUp { .. } => {
            let mut eff = trigger.handle_event(event);
            if was_open || action.is_pressed() {
                let action_eff = action.handle_event(event);
                if action_eff.contains(&Effect::Activated(action.id())) {
                    *following = !*following;
                }
                eff.extend(action_eff);
            }
            eff
        }
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers,
            ..
        } if (was_open || card.is_opening())
            && !modifiers.ctrl
            && !modifiers.alt
            && !modifiers.meta =>
        {
            let eff = if was_open && action.is_focused() {
                card.close(true)
            } else {
                card.handle_event(event, now, trigger_rect, card_rect)
            };
            if !card.is_open() {
                let _ = action.set_focused(false);
                if eff.contains(&Effect::SetFocus(trigger.id())) {
                    let _ = trigger.set_focused(true);
                }
            }
            eff
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } => {
            let mut eff = trigger.handle_event(event);
            eff.extend(card.handle_event(event, now, trigger_rect, card_rect));
            if was_open {
                let action_eff = action.handle_event(event);
                if action_eff.contains(&Effect::Activated(action.id())) {
                    *following = !*following;
                }
                eff.extend(action_eff);
            }
            eff
        }
        InputEvent::SemanticAction { target, .. } => {
            let mut eff = Vec::new();
            if *target == trigger.id() {
                eff.extend(trigger.handle_event(event));
            } else if was_open && *target == action.id() {
                let action_eff = action.handle_event(event);
                if action_eff.contains(&Effect::Activated(action.id())) {
                    *following = !*following;
                }
                eff.extend(action_eff);
            }
            eff
        }
        InputEvent::WindowFocused(false) => {
            let mut eff = trigger.handle_event(event);
            eff.extend(action.handle_event(event));
            eff.extend(card.handle_event(event, now, trigger_rect, card_rect));
            eff
        }
        _ => Vec::new(),
    };

    if effects.contains(&Effect::Activated(trigger.id())) {
        effects.extend(card.open());
    }
    if was_open && !card.is_open() {
        if action.is_focused() {
            let _ = action.set_focused(false);
        }
        if action.is_pressed() {
            let _ = action.handle_event(&InputEvent::WindowFocused(false));
        }
        if !card.is_trigger_focused() && trigger.is_focused() {
            let _ = trigger.set_focused(false);
        }
    }
    effects
}
