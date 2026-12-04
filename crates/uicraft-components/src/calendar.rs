//! Neutral Calendar recipe — month header, weekday columns & `32x32` day grid (`font=12 · r=8`).
//! Installed via `uicraft add calendar`. Override `[parts.calendar]` / `[parts.calendar_nav]` /
//! `[parts.calendar_day]` / `[parts.calendar_range_middle]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft::primitives::calendar::{
    CalendarNavigationMode, CalendarNavigationPart, NAVIGATION_COLUMNS,
};

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

const CHEVRON_LEFT_SVG: &str = LucideIcon::ChevronLeft.svg();
const CHEVRON_RIGHT_SVG: &str = LucideIcon::ChevronRight.svg();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarIds {
    pub panel_id: NodeId,
    pub heading_id: NodeId,
    pub prev_id: NodeId,
    pub next_id: NodeId,
    pub grid_id: NodeId,
    pub weekday_ids: [NodeId; 7],
}

fn verified_fg(preferred: Color, bg: Color, tokens: &GeistTokens) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else if meets_wcag(tokens.fg, bg, WcagLevel::AaNormal) {
        tokens.fg
    } else if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
        tokens.primary_fg
    } else {
        tokens.fg
    }
}

fn contrast_ring(tokens: &GeistTokens, bg: Color) -> Color {
    if meets_wcag(tokens.ring, tokens.canvas, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, tokens.surface, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, bg, WcagLevel::UiComponent)
    {
        tokens.ring
    } else {
        tokens.fg
    }
}

fn calendar_metrics(tokens: &GeistTokens) -> (f64, f64, f64, f64, f64) {
    let cell = f64::from(tokens.ctrl_height);
    let cell_gap = (f64::from(tokens.gap) * 0.5).max(2.0);
    let panel_pad = (f64::from(tokens.pad_x) * 1.5).max(12.0);
    let section_gap = f64::from(tokens.gap);
    let weekday_h = f64::from(tokens.line_height).max(20.0);
    (cell, cell_gap, panel_pad, section_gap, weekday_h)
}

pub fn calendar_panel_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("calendar", ThemeRole::Surface);
    if tokens.part("calendar").is_some() {
        return base;
    }
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    resolved = resolved
        .bg(bg)
        .radius(resolved.radius.unwrap_or(tokens.radius_card))
        .text(
            resolved.font_size.unwrap_or(tokens.font_size),
            resolved.font_bold.unwrap_or(false),
            resolved
                .text_color
                .unwrap_or_else(|| GeistTokens::rgb(verified_fg(tokens.fg, bg, tokens))),
        );
    base.base(resolved)
}

pub fn calendar_nav_button_style(tokens: &GeistTokens) -> Style {
    calendar_control_style(tokens, "calendar_nav", TextAlign::Center, -1.0)
}

pub(crate) fn calendar_control_style(
    tokens: &GeistTokens,
    part: &str,
    text_align: TextAlign,
    ring_offset: f32,
) -> Style {
    if let Some(custom) = tokens.part(part) {
        return custom;
    }
    let base = tokens.interactive_style();
    let resting = base.resolve(&PartState::new());
    let resting_bg = match resting.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface_elevated,
    };
    let resting_fg = verified_fg(
        resting
            .text_color
            .map_or(tokens.fg, |(r, g, b)| Color::from_rgb8(r, g, b)),
        resting_bg,
        tokens,
    );
    let states = [
        (PartStateFlags::HOVER, tokens.surface_hover),
        (PartStateFlags::OPEN, tokens.surface_active),
        (PartStateFlags::PRESSED, tokens.surface_pressed),
    ];
    let ring = contrast_ring(tokens, tokens.surface_pressed);
    let mut style = base.base(
        resting
            .bg(resting_bg)
            .radius(resting.radius.unwrap_or(tokens.radius_ctrl))
            .text_align(text_align)
            .text(tokens.font_size, false, GeistTokens::rgb(resting_fg)),
    );
    for (state, fill) in states {
        style = style.when(
            state,
            BoxStyle::new()
                .bg(fill)
                .text_color(GeistTokens::rgb(verified_fg(tokens.fg, fill, tokens))),
        );
    }
    style
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, ring_offset, ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(tokens.surface_disabled)
                .border(1.0, tokens.border_disabled)
                .text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_disabled),
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        )
}

pub fn calendar_day_style(tokens: &GeistTokens) -> Style {
    let selected_fg = verified_fg(tokens.primary_fg, tokens.primary_bg, tokens);
    let selected_hover_bg = if meets_wcag(selected_fg, tokens.primary_hover, WcagLevel::AaNormal) {
        tokens.primary_hover
    } else {
        tokens.primary_bg
    };
    let rest_ring = contrast_ring(tokens, tokens.surface);
    let selected_ring = contrast_ring(tokens, tokens.surface);
    let selected_pressed_bg =
        if meets_wcag(selected_fg, tokens.primary_pressed, WcagLevel::AaNormal) {
            tokens.primary_pressed
        } else {
            tokens.primary_bg
        };

    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(tokens.primary_bg).text(
                tokens.font_size,
                true,
                GeistTokens::rgb(selected_fg),
            ),
        )
        .when(
            PartStateFlags::SELECTED | PartStateFlags::HOVER,
            BoxStyle::new().bg(selected_hover_bg).text(
                tokens.font_size,
                true,
                GeistTokens::rgb(selected_fg),
            ),
        )
        .when(
            PartStateFlags::SELECTED | PartStateFlags::PRESSED,
            BoxStyle::new().bg(selected_pressed_bg).text(
                tokens.font_size,
                true,
                GeistTokens::rgb(selected_fg),
            ),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, rest_ring),
        )
        .when(
            PartStateFlags::SELECTED | PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 1.0, selected_ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_disabled),
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        )
        .when(
            PartStateFlags::DISABLED | PartStateFlags::READ_ONLY,
            BoxStyle::new().text(
                tokens.font_size,
                false,
                GeistTokens::rgb(verified_fg(tokens.fg_muted, tokens.surface, tokens)),
            ),
        )
        .when(
            PartStateFlags::DISABLED | PartStateFlags::READ_ONLY | PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, rest_ring),
        );
    tokens.themed_only("calendar_day", default)
}

pub fn calendar_range_middle_style(tokens: &GeistTokens) -> Style {
    let fg = verified_fg(tokens.fg, tokens.surface_active, tokens);
    let ring = contrast_ring(tokens, tokens.surface_active);

    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_active)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new()
                .bg(tokens.surface_pressed)
                .text_color(GeistTokens::rgb(verified_fg(
                    tokens.fg,
                    tokens.surface_pressed,
                    tokens,
                ))),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_disabled),
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        );
    tokens.themed_only("calendar_range_middle", default)
}

pub fn calendar_day_part(
    calendar: &Calendar,
    date: CalendarDate,
    tokens: &GeistTokens,
) -> PartSpec {
    calendar_day_part_for_range(calendar, date, calendar.selected_range(), tokens)
}

pub(crate) fn calendar_day_part_for_range(
    calendar: &Calendar,
    date: CalendarDate,
    range: Option<(CalendarDate, CalendarDate)>,
    tokens: &GeistTokens,
) -> PartSpec {
    let outside_bounds = calendar.is_date_disabled(date);
    let unavailable = calendar.is_date_unavailable(date);
    let disabled = outside_bounds || unavailable;
    let (selected, is_endpoint) = match range {
        Some((s, e)) => (date >= s && date <= e, date == s || date == e),
        None => (false, false),
    };
    let range_middle = selected && !is_endpoint && !disabled;
    let focused = !outside_bounds && calendar.is_grid_focused() && calendar.focused_date() == date;
    let is_today = calendar.today() == Some(date);
    let id = calendar.day_id(date);
    let style = if range_middle {
        calendar_range_middle_style(tokens)
    } else {
        calendar_day_style(tokens)
    };
    let dot_color = if disabled {
        tokens.fg_disabled
    } else if selected && is_endpoint {
        verified_fg(tokens.primary_fg, tokens.primary_bg, tokens)
    } else {
        tokens.fg
    };

    let mut spec = PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected && !disabled)
                .with_flag(PartStateFlags::FOCUSED, focused)
                .with_flag(
                    PartStateFlags::PRESSED,
                    !disabled && calendar.is_day_pressed(date),
                )
                .with_flag(PartStateFlags::READ_ONLY, unavailable && !outside_bounds)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(format!("{}", date.day))
        .semantics(calendar.day_semantics(date, Rect::default()))
        .style(style);

    if is_today {
        spec = spec.render_slot(move |cx, rect, _| {
            let dot = 3.5;
            if rect.width >= dot && rect.height >= dot + 4.0 {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + (rect.width - dot) * 0.5,
                        y: rect.y + rect.height - 5.5,
                        width: dot,
                        height: dot,
                    },
                    (dot * 0.5) as f32,
                    dot_color,
                );
            }
        });
    }
    spec
}

pub fn calendar_size(tokens: &GeistTokens) -> Size {
    let (cell, cell_gap, panel_pad, section_gap, weekday_h) = calendar_metrics(tokens);
    let grid_w = 7.0 * cell + 6.0 * cell_gap;
    let days_h = 6.0 * cell + 5.0 * cell_gap;
    Size {
        width: grid_w + 2.0 * panel_pad,
        height: 2.0 * panel_pad
            + cell
            + 2.0 * section_gap
            + weekday_h
            + cell_gap
            + days_h
            + 2.0 * f64::from(tokens.line_height),
    }
}

/// Fit an anchored calendar viewport without moving it over the trigger.
/// The caller can scroll the natural calendar inside the returned bounds.
pub fn calendar_popup_bounds(
    anchor: Rect,
    viewport: Size,
    options: uicraft::behaviors::PopupOptions,
    tokens: &GeistTokens,
) -> Rect {
    use uicraft::behaviors::{PopupSide, compute_popup_position};

    let mut size = calendar_size(tokens);
    let side = compute_popup_position(anchor, size, viewport, options).side;
    let room = match side {
        PopupSide::Bottom => {
            viewport.height - options.viewport_padding - (anchor.y + anchor.height)
        }
        PopupSide::Top => anchor.y - options.viewport_padding,
    } - options.offset;
    size.width = size
        .width
        .min((viewport.width - 2.0 * options.viewport_padding).max(0.0));
    size.height = size.height.min(room.max(0.0));
    compute_popup_position(anchor, size, viewport, options.with_side(side)).rect
}

/// Bounds of a visible month's date in calendar-local coordinates.
pub fn calendar_date_bounds(
    calendar: &Calendar,
    date: CalendarDate,
    tokens: &GeistTokens,
) -> Option<Rect> {
    let (_, row, col) = calendar
        .month_cells()
        .into_iter()
        .find(|&(day, _, _)| day == date)?;
    let (cell, cell_gap, panel_pad, section_gap, weekday_h) = calendar_metrics(tokens);
    Some(Rect {
        x: panel_pad + col as f64 * (cell + cell_gap),
        y: panel_pad + cell + section_gap + weekday_h + cell_gap + row as f64 * (cell + cell_gap),
        width: cell,
        height: cell,
    })
}

/// Bounds of the optional header and month/year controls in calendar-local coordinates.
pub fn calendar_navigation_bounds(part: CalendarNavigationPart, tokens: &GeistTokens) -> Rect {
    use CalendarNavigationPart::*;
    let (cell, gap, pad, section_gap, _) = calendar_metrics(tokens);
    let content_width = calendar_size(tokens).width - 2.0 * pad;
    let width =
        (content_width - f64::from(NAVIGATION_COLUMNS - 1) * gap) / f64::from(NAVIGATION_COLUMNS);
    let x = pad;
    let y = pad;
    match part {
        Previous => Rect {
            x,
            y,
            width: cell,
            height: cell,
        },
        Next => Rect {
            x: x + content_width - cell,
            y,
            width: cell,
            height: cell,
        },
        Toggle => Rect {
            x: x + cell + gap,
            y,
            width: content_width - 2.0 * (cell + gap),
            height: cell,
        },
        Group => Rect {
            x,
            y: y + cell + section_gap,
            width: content_width,
            height: 4.0 * cell + 3.0 * gap,
        },
        Option(index) => Rect {
            x: x + f64::from(index % NAVIGATION_COLUMNS) * (width + gap),
            y: y + cell + section_gap + f64::from(index / NAVIGATION_COLUMNS) * (cell + gap),
            width,
            height: cell,
        },
    }
}

pub fn calendar_period_style(tokens: &GeistTokens) -> Style {
    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, contrast_ring(tokens, tokens.surface_pressed)),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .text_color(GeistTokens::rgb(tokens.fg_disabled)),
        );
    tokens.themed_only("calendar_period", default)
}

fn calendar_navigation_title(calendar: &Calendar, mode: CalendarNavigationMode) -> String {
    match mode {
        CalendarNavigationMode::Days => calendar.month_year_label(),
        CalendarNavigationMode::Months { year } => year.to_string(),
        CalendarNavigationMode::Years { decade, .. } => format!("{decade}–{}", decade + 9),
    }
}

fn mount_calendar_navigation(
    tree: &mut UnstyledTree,
    calendar: &Calendar,
    panel_id: NodeId,
    origin: Point,
    mode: CalendarNavigationMode,
    tokens: &GeistTokens,
) {
    use CalendarNavigationMode::*;
    use CalendarNavigationPart::*;
    let bounds = |part| {
        let rect = calendar_navigation_bounds(part, tokens);
        Rect {
            x: origin.x + rect.x,
            y: origin.y + rect.y,
            ..rect
        }
    };
    let title = calendar_navigation_title(calendar, mode);
    let label = match mode {
        Days => format!("{title}, choose month and year"),
        Months { .. } => format!("{title}, choose year"),
        Years { .. } => format!("{title}, return to months"),
    };
    let id = calendar.navigation_id(Toggle);
    let title_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg).bold(true)
    };
    let icon = Some(LucideIcon::ChevronDown.icon());
    let icon_size = f64::from(tokens.icon_size);
    let pad = f64::from(tokens.pad_x);
    let fg = tokens.fg;
    let group_id = calendar.navigation_id(Group);
    let mut semantics = SemanticsNode::new(id, Role::Button, label).with_expanded(mode != Days);
    if mode != Days {
        semantics = semantics.with_controls([group_id]);
    }
    tree.add_overlay_child(
        panel_id,
        PartSpec::new(id)
            .interactive(true)
            .cursor(CursorIcon::Pointer)
            .state(
                PartState::new()
                    .with_flag(PartStateFlags::OPEN, mode != Days)
                    .with_flag(PartStateFlags::PRESSED, calendar.navigation_is_pressed(id)),
            )
            .semantics(semantics)
            .style(calendar_nav_button_style(tokens))
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(
                    Rect {
                        width: (rect.width - icon_size - pad).max(0.0),
                        ..rect
                    },
                    Cow::Owned(title.clone()),
                    title_style,
                );
                if let Some(icon) = &icon {
                    cx.draw_svg(
                        Rect {
                            x: rect.x + rect.width - icon_size - pad,
                            y: rect.y + (rect.height - icon_size) * 0.5,
                            width: icon_size,
                            height: icon_size,
                        },
                        icon.clone(),
                        fg,
                    );
                }
            }),
        bounds(Toggle),
    );
    let (previous, next, group) = match mode {
        Days => return,
        Months { .. } => ("Previous year", "Next year", "Choose month"),
        Years { .. } => ("Previous decade", "Next decade", "Choose year"),
    };
    for (part, label, svg) in [
        (Previous, previous, CHEVRON_LEFT_SVG),
        (Next, next, CHEVRON_RIGHT_SVG),
    ] {
        let id = calendar.navigation_id(part);
        tree.add_overlay_child(
            panel_id,
            nav_button_part(
                id,
                label,
                svg,
                !calendar.navigation_is_enabled(part),
                calendar.navigation_is_pressed(id),
                tokens,
            ),
            bounds(part),
        );
    }
    tree.add_overlay_child(
        panel_id,
        PartSpec::new(group_id).semantics(SemanticsNode::new(group_id, Role::Group, group)),
        bounds(Group),
    );
    for index in 0..calendar.navigation_option_count() {
        let part = Option(index);
        let id = calendar.navigation_id(part);
        let label = calendar.navigation_option_label(index).unwrap_or_default();
        let disabled = !calendar.navigation_is_enabled(part);
        let current = calendar.navigation_option_is_current(index);
        tree.add_overlay_child(
            group_id,
            PartSpec::new(id)
                .layout(tokens.icon_control_layout())
                .interactive(true)
                .cursor(if disabled {
                    CursorIcon::NotAllowed
                } else {
                    CursorIcon::Pointer
                })
                .state(
                    PartState::new()
                        .with_flag(PartStateFlags::DISABLED, disabled)
                        .with_flag(PartStateFlags::PRESSED, calendar.navigation_is_pressed(id))
                        .with_flag(PartStateFlags::SELECTED, current),
                )
                .text(label.clone())
                .semantics(SemanticsNode::new(id, Role::Button, label).with_disabled(disabled))
                .style(calendar_period_style(tokens)),
            bounds(part),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn mount_calendar_dialog(
    tree: &mut UnstyledTree,
    dialog: SemanticsNode,
    calendar: &Calendar,
    ids: CalendarIds,
    prev: &Button,
    next: &Button,
    bounds: Rect,
    scroll_offset: Point,
    highlighted_range: Option<(CalendarDate, CalendarDate)>,
    tokens: &GeistTokens,
) {
    let style = tokens.overlay_style();
    let radius = style
        .resolve(&PartState::new())
        .radius
        .unwrap_or(tokens.radius_card);
    tree.add_overlay(
        PartSpec::new(dialog.id)
            .z_index(26)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(
                dialog
                    .with_modal(false)
                    .with_labelled_by([ids.heading_id])
                    .with_children([ids.panel_id]),
            )
            .style(style),
        bounds,
    );
    tree.with_rounded_overlay_clip(bounds, radius, |tree| {
        mount_calendar_with_range_and_z_index(
            tree,
            calendar,
            ids,
            prev,
            next,
            Point {
                x: bounds.x - scroll_offset.x,
                y: bounds.y - scroll_offset.y,
            },
            27,
            highlighted_range,
            Style::new(),
            tokens,
        );
    });
}

fn nav_button_part(
    id: NodeId,
    label: &'static str,
    svg: &'static str,
    disabled: bool,
    pressed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let style = calendar_nav_button_style(tokens);
    let style_for_paint = style.clone();
    let icon = SvgIcon::parse(svg).ok();
    let icon_size = f64::from(tokens.icon_size);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;

    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, !disabled && pressed)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(SemanticsNode::new(id, Role::Button, label).with_disabled(disabled))
        .style(style)
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let resolved = style_for_paint.resolve(state);
            let color = if is_disabled {
                fg_disabled
            } else {
                resolved
                    .text_color
                    .map_or(fg, |(r, g, b)| Color::from_rgb8(r, g, b))
            };
            let sz = icon_size.min(rect.width).min(rect.height);
            if sz > 0.0
                && let Some(svg_icon) = &icon
            {
                cx.draw_svg(
                    Rect {
                        x: rect.x + (rect.width - sz) * 0.5,
                        y: rect.y + (rect.height - sz) * 0.5,
                        width: sz,
                        height: sz,
                    },
                    svg_icon.clone(),
                    color,
                );
            }
        })
}

pub fn mount_calendar(
    tree: &mut UnstyledTree,
    calendar: &Calendar,
    ids: CalendarIds,
    prev_btn: &Button,
    next_btn: &Button,
    origin: Point,
    tokens: &GeistTokens,
) -> Rect {
    mount_calendar_with_z_index(tree, calendar, ids, prev_btn, next_btn, origin, 1, tokens)
}

#[allow(clippy::too_many_arguments)]
pub fn mount_calendar_with_z_index(
    tree: &mut UnstyledTree,
    calendar: &Calendar,
    ids: CalendarIds,
    prev_btn: &Button,
    next_btn: &Button,
    origin: Point,
    z_index: i32,
    tokens: &GeistTokens,
) -> Rect {
    mount_calendar_with_range_and_z_index(
        tree,
        calendar,
        ids,
        prev_btn,
        next_btn,
        origin,
        z_index,
        calendar.selected_range(),
        calendar_panel_style(tokens),
        tokens,
    )
}

#[allow(clippy::too_many_arguments)]
fn mount_calendar_with_range_and_z_index(
    tree: &mut UnstyledTree,
    calendar: &Calendar,
    ids: CalendarIds,
    prev_btn: &Button,
    next_btn: &Button,
    origin: Point,
    z_index: i32,
    highlighted_range: Option<(CalendarDate, CalendarDate)>,
    panel_style: Style,
    tokens: &GeistTokens,
) -> Rect {
    let (cell, cell_gap, panel_pad, section_gap, weekday_h) = calendar_metrics(tokens);
    let size = calendar_size(tokens);
    let panel_rect = Rect {
        x: origin.x,
        y: origin.y,
        width: size.width,
        height: size.height,
    };

    let month_label = calendar.month_year_label();
    tree.add_overlay(
        PartSpec::new(ids.panel_id)
            .z_index(z_index.max(1))
            .semantics(
                SemanticsNode::new(ids.panel_id, Role::Group, "Calendar")
                    .with_labelled_by([ids.heading_id]),
            )
            .style(panel_style),
        panel_rect,
    );

    let header_y = origin.y + panel_pad;
    let prev_rect = Rect {
        x: origin.x + panel_pad,
        y: header_y,
        width: cell,
        height: cell,
    };
    let next_rect = Rect {
        x: origin.x + size.width - panel_pad - cell,
        y: header_y,
        width: cell,
        height: cell,
    };
    let heading_x = prev_rect.x + cell + cell_gap;
    let heading_rect = Rect {
        x: heading_x,
        y: header_y,
        width: (next_rect.x - cell_gap - heading_x).max(0.0),
        height: cell,
    };

    let navigation_mode = calendar.navigation_mode();
    let heading_label = match navigation_mode {
        Some(
            mode @ (CalendarNavigationMode::Months { .. } | CalendarNavigationMode::Years { .. }),
        ) => calendar_navigation_title(calendar, mode),
        _ => month_label.clone(),
    };
    let mut heading = PartSpec::new(ids.heading_id).semantics(
        SemanticsNode::new(ids.heading_id, Role::Heading, heading_label)
            .with_level(2)
            .with_live(LiveRegion::Polite)
            .with_live_atomic(true),
    );
    if navigation_mode.is_none() {
        let heading_text = month_label.clone();
        let heading_style = TextStyle {
            overflow: TextOverflow::Ellipsis,
            ..tokens.control_text(tokens.fg).bold(true)
        };
        heading = heading.static_text(tokens.selectable_text(
            heading_text,
            heading_style,
            TextAlign::Center,
        ));
    }
    tree.add_overlay_child(ids.panel_id, heading, heading_rect);

    if let Some(mode) = navigation_mode {
        mount_calendar_navigation(tree, calendar, ids.panel_id, origin, mode, tokens);
        if mode != CalendarNavigationMode::Days {
            return panel_rect;
        }
    }

    let prev_disabled = prev_btn.is_disabled() || !calendar.can_prev_month();
    let next_disabled = next_btn.is_disabled() || !calendar.can_next_month();

    tree.add_overlay_child(
        ids.panel_id,
        nav_button_part(
            ids.prev_id,
            calendar.locale().previous_month,
            CHEVRON_LEFT_SVG,
            prev_disabled,
            prev_btn.is_pressed(),
            tokens,
        ),
        prev_rect,
    );

    tree.add_overlay_child(
        ids.panel_id,
        nav_button_part(
            ids.next_id,
            calendar.locale().next_month,
            CHEVRON_RIGHT_SVG,
            next_disabled,
            next_btn.is_pressed(),
            tokens,
        ),
        next_rect,
    );

    let grid_x = origin.x + panel_pad;
    let grid_y = header_y + cell + section_gap;
    let grid_w = 7.0 * cell + 6.0 * cell_gap;
    let days_h = 6.0 * cell + 5.0 * cell_gap;
    let grid_rect = Rect {
        x: grid_x,
        y: grid_y,
        width: grid_w,
        height: weekday_h + cell_gap + days_h,
    };

    let cells = calendar.month_cells();
    let mut grid_sem = calendar.grid_semantics(
        ids.grid_id,
        month_label,
        Some(ids.heading_id),
        Rect::default(),
    );
    let heading_row_id = calendar.row_id(0);
    grid_sem.children.insert(0, heading_row_id);
    let help_id = calendar.help_id();
    let error = calendar.selection_error_label();
    grid_sem = grid_sem.with_described_by([help_id]);
    if error.is_some() {
        grid_sem = grid_sem
            .with_invalid(InvalidState::True)
            .with_error_message(help_id);
    }
    tree.add_overlay_child(
        ids.panel_id,
        PartSpec::new(ids.grid_id).semantics(grid_sem),
        grid_rect,
    );

    tree.add_overlay_child(
        ids.grid_id,
        PartSpec::new(heading_row_id).semantics(
            SemanticsNode::new(heading_row_id, Role::GridRow, "").with_children(ids.weekday_ids),
        ),
        Rect {
            height: weekday_h,
            ..grid_rect
        },
    );
    let weekday_style = tokens.control_text(tokens.fg_muted);
    for (col, &wd_id) in ids.weekday_ids.iter().enumerate() {
        let weekday = calendar.weekday_for_column(col);
        let short = calendar.locale().weekday_abbreviations[weekday];
        let full = calendar.locale().weekday_names[weekday];
        let wd_rect = Rect {
            x: grid_x + col as f64 * (cell + cell_gap),
            y: grid_y,
            width: cell,
            height: weekday_h,
        };
        tree.add_overlay_child(
            heading_row_id,
            PartSpec::new(wd_id)
                .semantics(
                    SemanticsNode::new(wd_id, Role::ColumnHeader, full).with_column_index(col + 1),
                )
                .static_text(tokens.selectable_text(short, weekday_style, TextAlign::Center)),
            wd_rect,
        );
    }

    let days_y = grid_y + weekday_h + cell_gap;
    for week in cells.chunk_by(|a, b| a.1 == b.1) {
        let row = week[0].1;
        let y = days_y + row as f64 * (cell + cell_gap);
        let week_bounds = Rect {
            x: grid_x,
            y,
            width: grid_w,
            height: cell,
        };
        let semantics =
            calendar.week_semantics(row, week.iter().map(|&(date, _, _)| date), week_bounds);
        let week_id = semantics.id;
        tree.add_overlay_child(
            ids.grid_id,
            PartSpec::new(week_id).semantics(semantics),
            week_bounds,
        );
        for &(date, _, col) in week {
            let day_rect = Rect {
                x: grid_x + col as f64 * (cell + cell_gap),
                y,
                width: cell,
                height: cell,
            };
            tree.add_overlay_child(
                week_id,
                calendar_day_part_for_range(calendar, date, highlighted_range, tokens),
                day_rect,
            );
        }
    }

    let hint = error
        .clone()
        .map_or(Cow::Borrowed(calendar.locale().keyboard_hint), Cow::Owned);
    let announcement = if calendar.is_grid_focused() {
        error.map_or(Cow::Borrowed(calendar.locale().keyboard_help), Cow::Owned)
    } else {
        hint.clone()
    };
    let help_style = tokens.control_text(tokens.fg_muted);
    tree.add_overlay_child(
        ids.panel_id,
        PartSpec::new(help_id)
            .semantics(
                SemanticsNode::new(help_id, Role::Status, announcement)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .static_text(tokens.selectable_text(hint, help_style, TextAlign::Left)),
        Rect {
            x: grid_x,
            y: grid_rect.y + grid_rect.height + section_gap,
            width: grid_w,
            height: 2.0 * f64::from(tokens.line_height),
        },
    );

    panel_rect
}
