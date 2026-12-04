use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft::primitives::calendar::{CalendarNavigationMode, CalendarNavigationPart};
use uicraft_components::{
    button::button_part,
    calendar::{CalendarIds, calendar_size, mount_calendar},
    tokens::GeistTokens,
};

pub const INITIAL_DATE: CalendarDate = CalendarDate {
    year: 2026,
    month: 11,
    day: 25,
};
pub const MIN_DATE: CalendarDate = CalendarDate {
    year: 1900,
    month: 1,
    day: 1,
};
pub const MAX_DATE: CalendarDate = CalendarDate {
    year: 2100,
    month: 12,
    day: 31,
};
pub const TODAY: CalendarDate = INITIAL_DATE;

pub struct CalendarControls {
    pub prev: Button,
    pub next: Button,
    pub today: Button,
}

impl CalendarControls {
    pub fn button(&self, id: NodeId) -> Option<&Button> {
        [&self.prev, &self.next, &self.today]
            .into_iter()
            .find(|button| button.id() == id)
    }

    pub fn is_pressed(&self) -> bool {
        [&self.prev, &self.next, &self.today]
            .into_iter()
            .any(Button::is_pressed)
    }
}

pub fn create_calendar([prev_id, next_id, today_id]: [NodeId; 3]) -> (Calendar, CalendarControls) {
    let calendar = Calendar::new(INITIAL_DATE, CalendarSelectionMode::Single)
        .with_min_date(MIN_DATE)
        .with_max_date(MAX_DATE)
        .with_today(TODAY)
        .with_navigation();
    let controls = CalendarControls {
        prev: Button::new(prev_id).with_disabled(!calendar.can_prev_month()),
        next: Button::new(next_id).with_disabled(!calendar.can_next_month()),
        today: Button::new(today_id),
    };
    (calendar, controls)
}

pub fn tab_order(calendar: &Calendar, controls: &CalendarControls) -> Vec<NodeId> {
    let mut stops = Vec::with_capacity(4);
    append_grid_stops(&mut stops, calendar, &controls.prev, &controls.next);
    if !controls.today.is_disabled() {
        stops.push(controls.today.id());
    }
    stops
}

pub fn append_grid_stops(
    stops: &mut Vec<NodeId>,
    calendar: &Calendar,
    prev: &Button,
    next: &Button,
) {
    let mode = calendar.navigation_mode();
    if matches!(mode, Some(mode) if mode != CalendarNavigationMode::Days) {
        stops.extend(calendar.navigation_tab_order());
        return;
    }
    if !prev.is_disabled() {
        stops.push(prev.id());
    }
    if mode.is_some() {
        stops.push(calendar.navigation_id(CalendarNavigationPart::Toggle));
    }
    if !next.is_disabled() {
        stops.push(next.id());
    }
    if !calendar.is_date_disabled(calendar.focused_date()) {
        stops.push(calendar.focus_stop());
    }
}

pub fn contains(calendar: &Calendar, controls: &CalendarControls, id: NodeId) -> bool {
    calendar.contains_date_id(id)
        || controls.button(id).is_some()
        || calendar.navigation_part(id).is_some()
}

pub fn sync_buttons(calendar: &Calendar, controls: &mut CalendarControls) -> Vec<Effect> {
    let mut effects = controls.prev.set_disabled(!calendar.can_prev_month());
    effects.extend(controls.next.set_disabled(!calendar.can_next_month()));
    effects.extend(
        controls.today.set_disabled(
            calendar
                .today()
                .is_none_or(|date| calendar.is_date_disabled(date)),
        ),
    );
    effects
}

pub fn set_focused(
    calendar: &mut Calendar,
    controls: &mut CalendarControls,
    target: Option<NodeId>,
) -> Vec<Effect> {
    if target.is_none_or(|id| calendar.navigation_part(id).is_none()) {
        calendar.reset_navigation();
    }
    calendar.set_navigation_focus(target);
    let mut effects = Vec::new();
    for button in [&mut controls.prev, &mut controls.next, &mut controls.today] {
        effects.extend(button.set_focused(target == Some(button.id())));
    }
    if let Some(id) = target
        && let Some(date) = calendar.date_for_node(id)
        && !calendar.is_date_disabled(date)
    {
        effects.extend(calendar.set_focused_date(date));
        effects.extend(calendar.set_grid_focused(true));
    } else {
        effects.extend(calendar.set_grid_focused(false));
    }
    effects
}

pub fn handle_event(
    calendar: &mut Calendar,
    controls: &mut CalendarControls,
    event: &InputEvent,
) -> Vec<Effect> {
    let [prev, next, today] = [&mut controls.prev, &mut controls.next, &mut controls.today];
    let mut effects = match event {
        InputEvent::PointerDown { .. }
        | InputEvent::PointerUp { .. }
        | InputEvent::WindowFocused(false) => {
            let mut out = calendar.handle_event(event);
            out.extend(prev.handle_event(event));
            out.extend(next.handle_event(event));
            out.extend(today.handle_event(event));
            out
        }
        InputEvent::SemanticAction { target, .. } if *target == prev.id() => {
            prev.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if *target == next.id() => {
            next.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if *target == today.id() => {
            today.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if calendar.contains_date_id(*target) => {
            calendar.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if prev.is_focused() => {
            prev.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if next.is_focused() => {
            next.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if today.is_focused() => {
            today.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if calendar.is_grid_focused() => {
            calendar.handle_event(event)
        }
        _ => Vec::new(),
    };

    if effects.contains(&Effect::Activated(prev.id())) {
        effects.extend(calendar.prev_month());
    } else if effects.contains(&Effect::Activated(next.id())) {
        effects.extend(calendar.next_month());
    } else if effects.contains(&Effect::Activated(today.id())) {
        effects.extend(calendar.go_to_today());
    }
    effects.extend(sync_buttons(calendar, controls));
    effects
}

pub fn status_text(calendar: &Calendar) -> String {
    match calendar.selected_range() {
        Some((start, end)) if start != end => format!(
            "Selected: {} – {}",
            calendar.day_label(start),
            calendar.day_label(end)
        ),
        Some((date, _)) => format!("Selected: {}", calendar.day_label(date)),
        None => "No date selected".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_calendar_preview(
    tree: &mut UnstyledTree,
    calendar: &Calendar,
    ids: CalendarIds,
    controls: &CalendarControls,
    status_id: NodeId,
    area: Rect,
    tokens: &GeistTokens,
) {
    let cal_size = calendar_size(tokens);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let ctrl_h = f64::from(tokens.ctrl_height);
    let total_h = cal_size.height + 2.0 * gap + ctrl_h + line;
    let cal_x = area.x + ((area.width - cal_size.width) * 0.5).max(0.0);
    let cal_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let panel_rect = mount_calendar(
        tree,
        calendar,
        ids,
        &controls.prev,
        &controls.next,
        Point { x: cal_x, y: cal_y },
        tokens,
    );

    let today_width = 88.0_f64.min(panel_rect.width);
    let today_rect = Rect {
        x: panel_rect.x + (panel_rect.width - today_width) * 0.5,
        y: panel_rect.y + panel_rect.height + gap,
        width: today_width,
        height: ctrl_h,
    };
    tree.add_overlay(
        button_part(
            &controls.today,
            calendar.locale().today,
            tokens.control_layout(today_width as f32),
            tokens,
        ),
        today_rect,
    );

    let status = status_text(calendar);
    let max_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(panel_rect.width);
    let status_w = panel_rect.width.max(320.0).min(max_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: today_rect.y + today_rect.height + gap,
        width: status_w,
        height: line,
    };
    let status_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, Cow::Owned(status.clone()), status_style);
            }),
        status_rect,
    );
}
