//! Neutral Dropdown recipe — menu button trigger (`h=32 · font=12 · r=8`) + floating `Role::Menu`.
//! Installed via `uicraft add dropdown`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::{disclosure_icon, label_with_icon_size, with_trailing_icon};
use super::tokens::{GeistTokens, ThemeRole};

const POPUP_PADDING: f64 = 4.0;

pub fn dropdown_trigger_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("dropdown") {
        return custom;
    }
    tokens
        .interactive_style()
        .when(
            PartStateFlags::OPEN,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::OPEN | PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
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

pub fn dropdown_menu_style(tokens: &GeistTokens) -> Style {
    tokens.themed("dropdown_menu", ThemeRole::Overlay)
}

pub fn dropdown_item_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, tokens.ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new().bg(Color::TRANSPARENT).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(tokens.fg_disabled),
            ),
        )
}

fn item_label_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

/// Measure a menu button trigger label with its disclosure indicator across DPI scales.
pub fn dropdown_trigger_size(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let style = dropdown_trigger_style(tokens);
    let width = [
        PartStateFlags::NONE,
        PartStateFlags::OPEN,
        PartStateFlags::DISABLED,
    ]
    .into_iter()
    .map(|flags| {
        let resolved = style.resolve(&PartState::new().with_flag(flags, true));
        label_with_icon_size(label, &resolved, tokens, engine, scale).width
    })
    .fold(0.0, f64::max);
    Size {
        width,
        height: f64::from(tokens.ctrl_height),
    }
}

/// Measure the natural floating menu width required to fit the longest menu item without clipping.
pub fn dropdown_menu_width(
    dropdown: &Dropdown,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let resolved = dropdown_item_style(tokens).resolve(&PartState::new());
    let base_style = item_label_style(tokens);
    let style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..base_style
    };
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let mut content_width: f64 = 0.0;
    for item in dropdown.items() {
        let width = engine
            .measure_text_aligned(&item.label, style, TextAlign::Left, None, scale)
            .width;
        let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
        content_width = content_width.max(width);
    }
    (content_width + 2.0 * (POPUP_PADDING + f64::from(tokens.pad_x))).ceil()
}

pub fn dropdown_trigger_part(
    dropdown: &Dropdown,
    trigger_id: NodeId,
    label: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = dropdown.is_disabled();
    let mut semantics = dropdown.trigger_semantics(label.to_owned(), Rect::default());
    semantics.id = trigger_id;
    let part = PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, dropdown.is_open())
                .with_flag(PartStateFlags::PRESSED, dropdown.is_trigger_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics);
    with_trailing_icon(
        part,
        label.to_owned().into(),
        disclosure_icon(dropdown.is_open()),
        dropdown_trigger_style(tokens),
        tokens,
    )
}

fn menu_rows_rect(popup: Rect) -> Rect {
    let pad_y = POPUP_PADDING.min(popup.height * 0.25);
    let pad_x = POPUP_PADDING.min(popup.width * 0.25);
    Rect {
        x: popup.x + pad_x,
        y: popup.y + pad_y,
        width: popup.width - 2.0 * pad_x,
        height: popup.height - 2.0 * pad_y,
    }
}

/// Route input through Dropdown with the current menu viewport for wheel and focus scrolling.
pub fn handle_dropdown_event(
    tree: &UnstyledTree,
    dropdown: &mut Dropdown,
    event: &InputEvent,
    now: Timestamp,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    if dropdown.is_open()
        && let Some(popup) = tree.bounds_of(dropdown.menu_id())
    {
        dropdown.set_menu_viewport(f64::from(tokens.ctrl_height), menu_rows_rect(popup).height);
    }
    dropdown.handle_event(event, now)
}

/// Mount the open menu and clip its rows to the available popup viewport.
pub fn mount_dropdown_menu(
    tree: &mut UnstyledTree,
    dropdown: &Dropdown,
    menu_label: impl Into<Cow<'static, str>>,
    trigger: Rect,
    width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !dropdown.is_open() {
        return;
    }
    let row_h = f64::from(tokens.ctrl_height);
    let options = dropdown.popup_options();
    let available_w = (viewport.width - 2.0 * options.viewport_padding).max(0.0);
    let available_h = (viewport.height - 2.0 * options.viewport_padding).max(0.0);
    let popup_w = width.max(0.0).min(available_w);
    let natural = Size {
        width: popup_w,
        height: row_h * dropdown.items().len() as f64 + 2.0 * POPUP_PADDING,
    };
    let preferred = dropdown.compute_popup_rect(trigger, natural, viewport);
    let room = match preferred.side {
        PopupSide::Top => trigger.y - options.offset - options.viewport_padding,
        PopupSide::Bottom => {
            viewport.height - trigger.y - trigger.height - options.offset - options.viewport_padding
        }
    };
    // When neither side has room for one row, allow the menu to overlap the anchor.
    let min_height = (row_h + 2.0 * POPUP_PADDING).min(available_h);
    let height = natural.height.min(room.clamp(min_height, available_h));
    let popup = dropdown
        .compute_popup_rect(trigger, Size { height, ..natural }, viewport)
        .rect;
    let rows = menu_rows_rect(popup);
    let offset = dropdown.menu_scroll_offset(row_h, rows.height);
    let mut nodes = dropdown
        .popup_semantics(menu_label, |_| Rect::default())
        .into_iter();
    let Some(menu) = nodes.next() else {
        return;
    };
    tree.add_overlay(
        PartSpec::new(menu.id)
            .z_index(24)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(menu)
            .style(dropdown_menu_style(tokens)),
        popup,
    );

    let item_style = dropdown_item_style(tokens);
    let content_padding = f64::from(tokens.pad_x);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;
    let line_height = tokens.line_height;
    let label_style = item_label_style(tokens).overflow(TextOverflow::Ellipsis);
    tree.with_rounded_overlay_clip(rows, 0.0, |tree| {
        for (index, item_sem) in nodes.enumerate() {
            let id = item_sem.id;
            let disabled = item_sem.disabled;
            let focused = dropdown.is_item_focused(id);
            let pressed = !disabled && dropdown.is_item_pressed(id);
            let label = item_sem.label.clone();
            tree.add_overlay_child(
                dropdown.menu_id(),
                PartSpec::new(id)
                    .z_index(25)
                    .interactive(true)
                    .cursor(if disabled {
                        CursorIcon::NotAllowed
                    } else {
                        CursorIcon::Pointer
                    })
                    .state(
                        PartState::new()
                            .with_flag(PartStateFlags::DISABLED, disabled)
                            .with_flag(PartStateFlags::FOCUSED, focused)
                            .with_flag(PartStateFlags::PRESSED, pressed),
                    )
                    .semantics(item_sem)
                    .style(item_style.clone())
                    .render_slot(move |cx, rect, state| {
                        let color = if state.is_disabled() { fg_disabled } else { fg };
                        let label_w = (rect.width - 2.0 * content_padding).max(0.0);
                        let label_h = f64::from(line_height).min(rect.height);
                        if label_w > 0.0 && label_h > 0.0 && !label.is_empty() {
                            let label_rect = Rect {
                                x: rect.x + content_padding,
                                y: rect.y + (rect.height - label_h) * 0.5,
                                width: label_w,
                                height: label_h,
                            };
                            let mut text_style = label_style;
                            text_style.rgb = GeistTokens::rgb(color);
                            cx.draw_text_aligned(
                                label_rect,
                                label.clone(),
                                text_style,
                                TextAlign::Left,
                            );
                        }
                    }),
                Rect {
                    y: rows.y + index as f64 * row_h - offset,
                    height: row_h,
                    ..rows
                },
            );
            tree.keep_focus_visible_on_press(id);
        }
    });
}
