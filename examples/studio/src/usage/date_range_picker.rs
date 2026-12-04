use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    calendar::{CalendarIds, calendar_popup_bounds},
    date_range_picker::{
        date_range_trigger_part_labelled, measure_date_range_trigger_width,
        mount_date_range_popup_in_viewport,
    },
    tokens::GeistTokens,
};

use crate::calendar_usage::{MAX_DATE, MIN_DATE, append_grid_stops};
use crate::date_picker_usage::{CalendarPopupView, date_control_top};

pub const LABEL: &str = "Sprint window";
pub const PLACEHOLDER: &str = "Select date range";
pub const PRESET_LABEL: &str = "Next 7 days";
pub const INITIAL_MONTH: CalendarDate = CalendarDate {
    year: 2026,
    month: 11,
    day: 25,
};
pub const TODAY: CalendarDate = INITIAL_MONTH;
pub const INITIAL_START: CalendarDate = CalendarDate {
    year: 2026,
    month: 11,
    day: 10,
};
pub const INITIAL_END: CalendarDate = CalendarDate {
    year: 2026,
    month: 11,
    day: 18,
};

#[derive(Debug, Clone, Copy)]
pub struct DateRangeWidths {
    pub trigger: f64,
    pub preset: f64,
}

pub fn create_date_range_picker(
    trigger_id: NodeId,
    popup_id: NodeId,
    preset_id: NodeId,
    ids: CalendarIds,
) -> (DateRangePicker, Button, Button, Button) {
    let mut picker = DateRangePicker::new(trigger_id, popup_id, INITIAL_MONTH)
        .with_today(TODAY)
        .with_min_date(MIN_DATE)
        .with_max_date(MAX_DATE)
        .with_month_nav_ids(ids.prev_id, ids.next_id)
        .with_inner_ids(
            [ids.panel_id, ids.heading_id, ids.grid_id]
                .into_iter()
                .chain(ids.weekday_ids)
                .chain([crate::preview_state::ID_DATE_POP_SCROLLBAR]),
        );
    picker.calendar_mut().set_navigation_enabled(true);
    let _ = picker.apply_preset(INITIAL_START, INITIAL_END);
    let prev = Button::new(ids.prev_id).with_disabled(!picker.calendar().can_prev_month());
    let next = Button::new(ids.next_id).with_disabled(!picker.calendar().can_next_month());
    let preset = Button::new(preset_id);
    (picker, prev, next, preset)
}

pub fn measure_widths(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> DateRangeWidths {
    let trigger = measure_date_range_trigger_width(PLACEHOLDER, tokens, engine, scale).max(220.0);

    let btn_style = button_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let preset_text_w = [
        PartStateFlags::NONE,
        PartStateFlags::HOVER,
        PartStateFlags::PRESSED,
    ]
    .into_iter()
    .map(|flags| {
        let resolved = btn_style.resolve(&PartState::new().with_flag(flags, true));
        let text = TextStyle {
            size: resolved.font_size.unwrap_or(tokens.font_size),
            bold: resolved.font_bold.unwrap_or(false),
            family: resolved.font_family.unwrap_or_default(),
            weight: resolved.font_weight,
            italic: resolved.font_italic.unwrap_or(false),
            ..TextStyle::default()
        };
        let metrics = engine.measure_text_aligned(
            PRESET_LABEL,
            text,
            resolved.text_align.unwrap_or(TextAlign::Center),
            None,
            scale,
        );
        (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
    })
    .fold(0.0, f64::max);
    let preset = (preset_text_w + 2.0 * f64::from(tokens.pad_x)).ceil();

    DateRangeWidths { trigger, preset }
}

pub fn contains(picker: &DateRangePicker, preset: &Button, id: NodeId) -> bool {
    picker.contains(id) || id == preset.id()
}

pub fn tab_order(
    picker: &DateRangePicker,
    prev: &Button,
    next: &Button,
    preset: &Button,
) -> Vec<NodeId> {
    if picker.is_disabled() {
        return Vec::new();
    }
    if !picker.is_open() {
        let mut stops = vec![picker.trigger_id()];
        if !preset.is_disabled() {
            stops.push(preset.id());
        }
        return stops;
    }
    let mut stops = Vec::with_capacity(4);
    stops.push(picker.trigger_id());
    append_grid_stops(&mut stops, picker.calendar(), prev, next);
    stops
}

pub fn sync_buttons(picker: &DateRangePicker, prev: &mut Button, next: &mut Button) -> Vec<Effect> {
    let mut effects = prev.set_disabled(!picker.calendar().can_prev_month());
    effects.extend(next.set_disabled(!picker.calendar().can_next_month()));
    effects
}

pub fn set_focused(
    picker: &mut DateRangePicker,
    prev: &mut Button,
    next: &mut Button,
    preset: &mut Button,
    target: Option<NodeId>,
) -> Vec<Effect> {
    picker.calendar_mut().set_navigation_focus(target);
    let mut effects = prev.set_focused(target == Some(prev.id()));
    effects.extend(next.set_focused(target == Some(next.id())));
    effects.extend(preset.set_focused(target == Some(preset.id())));

    if target == Some(picker.trigger_id()) {
        let _ = picker.calendar_mut().set_grid_focused(false);
        effects.extend(picker.set_trigger_focused(true));
    } else if let Some(id) = target
        && let Some(date) = picker.calendar().date_for_node(id)
        && !picker.calendar().is_date_disabled(date)
    {
        let _ = picker.set_trigger_focused(false);
        effects.extend(picker.calendar_mut().set_focused_date(date));
        effects.extend(picker.calendar_mut().set_grid_focused(true));
    } else if target.is_some_and(|id| picker.contains(id)) {
        let _ = picker.set_trigger_focused(false);
        let _ = picker.calendar_mut().set_grid_focused(false);
    } else if picker.is_open() {
        effects.extend(picker.close(false));
    } else {
        effects.extend(picker.set_trigger_focused(false));
        effects.extend(picker.calendar_mut().set_grid_focused(false));
    }

    effects.extend(sync_buttons(picker, prev, next));
    effects
}

pub fn handle_event(
    picker: &mut DateRangePicker,
    prev: &mut Button,
    next: &mut Button,
    preset: &mut Button,
    event: &InputEvent,
) -> Vec<Effect> {
    if picker.is_disabled() {
        let mut effects = if matches!(event, InputEvent::WindowFocused(false)) {
            let mut out = prev.handle_event(event);
            out.extend(next.handle_event(event));
            out.extend(preset.handle_event(event));
            out
        } else {
            Vec::new()
        };
        effects.extend(picker.handle_event(event));
        return effects;
    }

    let is_nav_pointer = match event {
        InputEvent::PointerDown {
            button: PointerButton::Primary,
            target: Some(id),
            ..
        } if picker.is_open() => *id == prev.id() || *id == next.id(),
        InputEvent::PointerUp { .. } if prev.is_pressed() || next.is_pressed() => true,
        _ => false,
    };

    let is_preset_pointer = match event {
        InputEvent::PointerDown {
            button: PointerButton::Primary,
            target: Some(id),
            ..
        } => *id == preset.id(),
        InputEvent::PointerUp { .. } if preset.is_pressed() => true,
        _ => false,
    };

    let mut effects = match event {
        InputEvent::WindowFocused(false) => {
            let mut out = picker.handle_event(event);
            out.extend(prev.handle_event(event));
            out.extend(next.handle_event(event));
            out.extend(preset.handle_event(event));
            out
        }
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers,
            ..
        } if picker.is_open() && !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
            let _ = prev.set_focused(false);
            let _ = next.set_focused(false);
            picker.handle_event(event)
        }
        _ if is_nav_pointer => {
            let mut out = prev.handle_event(event);
            out.extend(next.handle_event(event));
            if out.contains(&Effect::SetFocus(prev.id()))
                || out.contains(&Effect::SetFocus(next.id()))
            {
                let _ = picker.calendar_mut().set_grid_focused(false);
            }
            out
        }
        _ if is_preset_pointer => {
            let mut out = if matches!(event, InputEvent::PointerDown { .. }) && picker.is_open() {
                picker.close(false)
            } else {
                Vec::new()
            };
            out.extend(preset.handle_event(event));
            out
        }
        InputEvent::SemanticAction { target, .. } if picker.is_open() && *target == prev.id() => {
            prev.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if picker.is_open() && *target == next.id() => {
            next.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if *target == preset.id() => {
            preset.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. }
            if picker.is_open() && prev.is_focused() =>
        {
            prev.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. }
            if picker.is_open() && next.is_focused() =>
        {
            next.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if preset.is_focused() => {
            preset.handle_event(event)
        }
        _ => {
            let mut out = picker.handle_event(event);
            if matches!(
                event,
                InputEvent::PointerDown {
                    button: PointerButton::Primary,
                    ..
                }
            ) {
                out.extend(preset.handle_event(event));
            }
            if !picker.is_open() {
                let _ = prev.set_focused(false);
                let _ = next.set_focused(false);
            }
            out
        }
    };

    if effects.contains(&Effect::Activated(prev.id())) {
        effects.extend(picker.calendar_mut().prev_month());
    } else if effects.contains(&Effect::Activated(next.id())) {
        effects.extend(picker.calendar_mut().next_month());
    } else if effects.contains(&Effect::Activated(preset.id())) {
        effects.extend(picker.apply_preset(TODAY, TODAY.add_days(6)));
    }
    effects.extend(sync_buttons(picker, prev, next));
    effects
}

pub fn status_text(picker: &DateRangePicker) -> String {
    if !picker.is_open()
        && let Some(error) = picker.calendar().selection_error_label()
    {
        return error;
    }
    if picker.is_selecting_end()
        && let Some((start, _)) = picker.calendar().selected_range()
    {
        return format!("Picking end date from {}...", start.format_iso());
    }
    match picker.selected_range() {
        Some((start, end)) => {
            let days = start.days_until(end) + 1;
            let unit = if days == 1 { "day" } else { "days" };
            format!(
                "Selected range: {} → {} ({days} {unit})",
                start.format_iso(),
                end.format_iso()
            )
        }
        None => "No date range selected".to_owned(),
    }
}

pub fn mount_date_range_preview(
    tree: &mut UnstyledTree,
    picker: &DateRangePicker,
    preset: &Button,
    [label_id, status_id]: [NodeId; 2],
    area: Rect,
    widths: DateRangeWidths,
    tokens: &GeistTokens,
) {
    let line_h = f64::from(tokens.line_height);
    let ctrl_h = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let max_row_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(0.0);
    let preset_w = widths.preset.min(max_row_w);
    let trig_w = widths
        .trigger
        .min((max_row_w - preset_w - gap).max(0.0))
        .max(0.0);
    let row_w = trig_w + gap + preset_w;

    let row_x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let start_y = date_control_top(area, picker.popup_options(), tokens);

    let label_rect = Rect {
        x: row_x,
        y: start_y,
        width: trig_w,
        height: line_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let trig_rect = Rect {
        x: row_x,
        y: label_rect.y + line_h + gap,
        width: trig_w,
        height: ctrl_h,
    };
    let trigger_part = date_range_trigger_part_labelled(
        picker,
        LABEL,
        Some(label_id),
        PLACEHOLDER,
        tokens.control_layout(trig_w as f32),
        tokens,
    )
    .z_index(1);
    tree.add_overlay(trigger_part, trig_rect);

    let preset_rect = Rect {
        x: trig_rect.x + trig_w + gap,
        y: trig_rect.y,
        width: preset_w,
        height: ctrl_h,
    };
    let preset_part = button_part(
        preset,
        PRESET_LABEL,
        tokens.control_layout(preset_w as f32),
        tokens,
    )
    .z_index(1);
    tree.add_overlay(preset_part, preset_rect);

    let status = status_text(picker);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(row_w);
    let status_w = row_w.max(340.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: trig_rect.y + ctrl_h + gap,
        width: status_w,
        height: line_h,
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

#[allow(clippy::too_many_arguments)]
pub fn mount_popup(
    tree: &mut UnstyledTree,
    picker: &DateRangePicker,
    ids: CalendarIds,
    prev: &Button,
    next: &Button,
    viewport: Size,
    view: &mut CalendarPopupView,
    focus: Option<NodeId>,
    tokens: &GeistTokens,
) -> Option<Rect> {
    let anchor = tree.bounds_of(picker.trigger_id())?;
    let bounds = calendar_popup_bounds(anchor, viewport, picker.popup_options(), tokens);
    let offset = view.prepare(
        picker.popup_id(),
        picker.calendar(),
        ids,
        bounds,
        focus,
        tokens,
    );
    mount_date_range_popup_in_viewport(tree, picker, ids, prev, next, bounds, offset, tokens)
}
