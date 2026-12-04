use std::borrow::Cow;

use uicraft::behaviors::PopupOptions;
use uicraft::prelude::*;
use uicraft_components::{
    calendar::{
        CalendarIds, calendar_date_bounds, calendar_navigation_bounds, calendar_popup_bounds,
        calendar_size,
    },
    date_picker::{
        date_picker_trigger_part_labelled, measure_date_picker_trigger_width,
        mount_date_picker_popup_in_viewport,
    },
    tokens::GeistTokens,
};

use crate::calendar_usage::{MAX_DATE, MIN_DATE, append_grid_stops};

pub fn date_control_top(area: Rect, options: PopupOptions, tokens: &GeistTokens) -> f64 {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let trigger_end = line + gap + f64::from(tokens.ctrl_height);
    let centered = (area.height - trigger_end - gap - line) * 0.5;
    let room_for_calendar =
        area.height - trigger_end - options.offset - calendar_size(tokens).height;
    area.y + centered.min(room_for_calendar).max(0.0)
}

pub struct CalendarPopupView {
    pub scroll: ScrollModel,
    pub popup_id: Option<NodeId>,
    focus: Option<NodeId>,
}

impl CalendarPopupView {
    pub fn new(scrollbar_id: NodeId) -> Self {
        Self {
            scroll: ScrollModel::new(scrollbar_id, Size::default(), Size::default()),
            popup_id: None,
            focus: None,
        }
    }

    pub fn scrollbar_track(bounds: Rect) -> Rect {
        Rect {
            y: bounds.y + 4.0,
            width: (bounds.width - 4.0).max(0.0),
            height: (bounds.height - 8.0).max(0.0),
            ..bounds
        }
    }

    pub fn prepare(
        &mut self,
        popup_id: NodeId,
        calendar: &Calendar,
        ids: CalendarIds,
        bounds: Rect,
        focus: Option<NodeId>,
        tokens: &GeistTokens,
    ) -> Point {
        let opened = self.popup_id != Some(popup_id);
        let viewport = Size {
            width: bounds.width,
            height: bounds.height,
        };
        let resized = self.scroll.viewport() != viewport;
        let content = calendar_size(tokens);
        let _ = self.scroll.set_sizes(viewport, content);
        if opened {
            let _ = self.scroll.scroll_to(0.0, 0.0);
        }
        if opened || resized || self.focus != focus {
            if let Some(part) = focus.and_then(|id| calendar.navigation_part(id)) {
                let _ = self
                    .scroll
                    .scroll_into_view(calendar_navigation_bounds(part, tokens));
            } else if let Some(date) = focus.and_then(|id| calendar.date_for_node(id))
                && let Some(rect) = calendar_date_bounds(calendar, date, tokens)
            {
                let _ = self.scroll.scroll_into_view(rect);
            } else if matches!(focus, Some(id) if id == ids.prev_id || id == ids.next_id) {
                let button = f64::from(tokens.ctrl_height);
                let x = if focus == Some(ids.next_id) {
                    content.width - button
                } else {
                    0.0
                };
                let _ = self.scroll.scroll_into_view(Rect {
                    x,
                    width: button,
                    ..Rect::default()
                });
            }
        }
        self.popup_id = Some(popup_id);
        self.focus = focus;
        Point {
            x: self.scroll.offset_x(),
            y: self.scroll.offset_y(),
        }
    }
}

pub const LABEL: &str = "Release date";
pub const PLACEHOLDER: &str = "Pick a date";
pub const INITIAL_DATE: CalendarDate = CalendarDate {
    year: 2026,
    month: 11,
    day: 25,
};
pub const TODAY: CalendarDate = INITIAL_DATE;

pub fn create_date_picker(
    trigger_id: NodeId,
    popup_id: NodeId,
    ids: CalendarIds,
) -> (DatePicker, Button, Button) {
    let mut picker = DatePicker::new(trigger_id, popup_id, INITIAL_DATE)
        .with_min_date(MIN_DATE)
        .with_max_date(MAX_DATE)
        .with_today(TODAY)
        .with_month_nav_ids(ids.prev_id, ids.next_id)
        .with_inner_ids(
            [ids.panel_id, ids.heading_id, ids.grid_id]
                .into_iter()
                .chain(ids.weekday_ids)
                .chain([crate::preview_state::ID_DATE_POP_SCROLLBAR]),
        );
    picker.calendar_mut().set_navigation_enabled(true);
    let prev = Button::new(ids.prev_id).with_disabled(!picker.calendar().can_prev_month());
    let next = Button::new(ids.next_id).with_disabled(!picker.calendar().can_next_month());
    (picker, prev, next)
}

pub fn measure_trigger_width(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> f64 {
    measure_date_picker_trigger_width(PLACEHOLDER, tokens, engine, scale).max(180.0)
}

pub fn tab_order(picker: &DatePicker, prev: &Button, next: &Button) -> Vec<NodeId> {
    if picker.is_disabled() {
        return Vec::new();
    }
    if !picker.is_open() {
        return vec![picker.trigger_id()];
    }
    let mut stops = Vec::with_capacity(4);
    stops.push(picker.trigger_id());
    append_grid_stops(&mut stops, picker.calendar(), prev, next);
    stops
}

pub fn sync_buttons(picker: &DatePicker, prev: &mut Button, next: &mut Button) -> Vec<Effect> {
    let mut effects = prev.set_disabled(!picker.calendar().can_prev_month());
    effects.extend(next.set_disabled(!picker.calendar().can_next_month()));
    effects
}

pub fn set_focused(
    picker: &mut DatePicker,
    prev: &mut Button,
    next: &mut Button,
    target: Option<NodeId>,
) -> Vec<Effect> {
    picker.calendar_mut().set_navigation_focus(target);
    let mut effects = prev.set_focused(target == Some(prev.id()));
    effects.extend(next.set_focused(target == Some(next.id())));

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
        effects.extend(picker.close_popup(false));
    } else {
        effects.extend(picker.set_trigger_focused(false));
        effects.extend(picker.calendar_mut().set_grid_focused(false));
    }

    effects.extend(sync_buttons(picker, prev, next));
    effects
}

pub fn handle_event(
    picker: &mut DatePicker,
    prev: &mut Button,
    next: &mut Button,
    event: &InputEvent,
) -> Vec<Effect> {
    if picker.is_disabled() {
        let mut effects = if matches!(event, InputEvent::WindowFocused(false)) {
            let mut out = prev.handle_event(event);
            out.extend(next.handle_event(event));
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

    let mut effects = match event {
        InputEvent::WindowFocused(false) => {
            let mut out = picker.handle_event(event);
            out.extend(prev.handle_event(event));
            out.extend(next.handle_event(event));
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
        InputEvent::SemanticAction { target, .. } if picker.is_open() && *target == prev.id() => {
            prev.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if picker.is_open() && *target == next.id() => {
            next.handle_event(event)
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
        _ => {
            let out = picker.handle_event(event);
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
    }
    effects.extend(sync_buttons(picker, prev, next));
    effects
}

pub fn status_text(picker: &DatePicker) -> String {
    match picker.selected_date() {
        Some(date) => format!("Selected: {}", date.accessible_label()),
        None => "No date selected".to_owned(),
    }
}

pub fn mount_date_picker_preview(
    tree: &mut UnstyledTree,
    picker: &DatePicker,
    [label_id, status_id]: [NodeId; 2],
    area: Rect,
    trigger_width: f64,
    tokens: &GeistTokens,
) {
    let line_h = f64::from(tokens.line_height);
    let ctrl_h = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let trig_w = trigger_width.min(area.width).max(0.0);

    let x = area.x + ((area.width - trig_w) * 0.5).max(0.0);
    let start_y = date_control_top(area, picker.popup_options(), tokens);

    let label_rect = Rect {
        x,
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
        x,
        y: label_rect.y + line_h + gap,
        width: trig_w,
        height: ctrl_h,
    };
    let trigger_part = date_picker_trigger_part_labelled(
        picker,
        LABEL,
        Some(label_id),
        PLACEHOLDER,
        tokens.control_layout(trig_w as f32),
        tokens,
    )
    .z_index(1);
    tree.add_overlay(trigger_part, trig_rect);

    let status = status_text(picker);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(trig_w);
    let status_w = trig_w.max(320.0).min(max_status_w);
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
    picker: &DatePicker,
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
    mount_date_picker_popup_in_viewport(tree, picker, ids, prev, next, bounds, offset, tokens)
}
