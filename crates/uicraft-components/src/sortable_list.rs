//! Geist sortable list with labeled options, drag feedback and Move Up / Move Down controls.
//! Installed via `uicraft add sortable-list`.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

const PADDING: f64 = 8.0;
const ROW_GAP: f64 = 4.0;
const FOOTER_GAP: f64 = 8.0;
const UP_SVG: &str = LucideIcon::ArrowUp.svg();
const DOWN_SVG: &str = LucideIcon::ArrowDown.svg();

pub fn sortable_item_style(tokens: &GeistTokens) -> Style {
    let default = Style::new()
        .base(BoxStyle::new().radius(tokens.radius_ctrl).text(
            tokens.font_size,
            false,
            GeistTokens::rgb(tokens.fg),
        ))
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
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        );
    tokens.themed_only("sortable_list", default)
}

pub fn sortable_item_part(
    list: &SortableList,
    item: &SortableItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let active = list.active_item() == Some(item.id);
    let selected = list.selected() == Some(item.id);
    let style = sortable_item_style(tokens);
    let paint_style = style.clone();
    let label = item.label.clone();
    let semantics = list
        .item_semantics(item.id, Rect::default())
        .unwrap_or_else(|| {
            SemanticsNode::new(item.id, Role::ListboxOption, label.clone()).with_selected(false)
        });
    let grip = Some(LucideIcon::GripVertical.icon());
    let check = selected.then(|| Some(LucideIcon::Check.icon())).flatten();
    let icon_size = f64::from(tokens.icon_size);
    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let line_height = f64::from(tokens.line_height);
    let base_text = tokens.control_text(tokens.fg);
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(true)
        .cursor(if active && list.is_pointer_reordering() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::PRESSED, active),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let inner_width = (rect.width - 2.0 * pad).max(0.0);
            let side = icon_size.min(rect.height).min(inner_width * 0.5);
            let left = rect.x + pad;
            let right = rect.x + rect.width - pad;
            let resolved = paint_style.resolve(state);
            let rgb = resolved.text_color.unwrap_or(base_text.rgb);
            let color = Color::from_rgb8(rgb.0, rgb.1, rgb.2);

            draw_icon(cx, grip.as_ref(), rect, left, side, color);
            draw_icon(cx, check.as_ref(), rect, right - side, side, color);

            // Reserve the checkmark column for every row so selection never shifts the label.
            let text_x = left + side + gap;
            let text_width = (right - side - gap - text_x).max(0.0);
            let text_height = line_height.min(rect.height);
            if text_width > 0.0 && text_height > 0.0 {
                let text_rect = Rect {
                    x: text_x,
                    y: rect.y + (rect.height - text_height) * 0.5,
                    width: text_width,
                    height: text_height,
                };
                let text = TextStyle {
                    rgb,
                    size: resolved.font_size.unwrap_or(base_text.size),
                    bold: resolved.font_bold.unwrap_or(base_text.bold),
                    family: resolved.font_family.unwrap_or(base_text.family),
                    weight: resolved.font_weight.or(base_text.weight),
                    italic: resolved.font_italic.unwrap_or(base_text.italic),
                    ..base_text
                }
                .overflow(TextOverflow::Ellipsis);
                cx.draw_text_left(text_rect, &label, text);
            }
        })
}

fn draw_icon(
    cx: &mut PaintCx<'_>,
    icon: Option<&SvgIcon>,
    bounds: Rect,
    x: f64,
    side: f64,
    color: Color,
) {
    if let Some(icon) = icon
        && side > 0.0
    {
        cx.draw_svg(
            Rect {
                x,
                y: bounds.y + (bounds.height - side) * 0.5,
                width: side,
                height: side,
            },
            icon.clone(),
            color,
        );
    }
}

pub fn sortable_list_height(list: &SortableList, tokens: &GeistTokens) -> f64 {
    let rows = list.order().len();
    2.0 * PADDING
        + f64::from(tokens.ctrl_height) * (rows + 1) as f64
        + ROW_GAP * rows.saturating_sub(1) as f64
        + FOOTER_GAP
}

/// Resolve the nearest row within the list surface, including padding and gaps.
/// Use the pointer position because the runtime reports the captured row as the event target.
pub fn sortable_index_at(tree: &UnstyledTree, list: &SortableList, point: Point) -> Option<usize> {
    if !tree.bounds_of(list.id())?.contains(point) {
        return None;
    }
    list.order()
        .iter()
        .enumerate()
        .filter_map(|(index, &id)| {
            let row = tree.bounds_of(id)?;
            (row.height > 0.0).then(|| (index, (point.y - row.y - row.height * 0.5).abs()))
        })
        .min_by(|(_, lhs), (_, rhs)| lhs.total_cmp(rhs))
        .map(|(index, _)| index)
}

/// Mount a styled listbox, two sibling move buttons, and a polite reorder announcement.
/// Configure the button IDs through `SortableList::with_move_buttons`.
pub fn mount_sortable_list(
    tree: &mut UnstyledTree,
    list: &SortableList,
    bounds: Rect,
    label: &str,
    status: NodeId,
    tokens: &GeistTokens,
) {
    let control = f64::from(tokens.ctrl_height);
    let footer_height = control.min(bounds.height);
    let list_bounds = Rect {
        height: (bounds.height - footer_height - FOOTER_GAP).max(0.0),
        ..bounds
    };
    let id = list.id();
    tree.add_overlay(
        PartSpec::new(id)
            .semantics(list.list_semantics(label.to_owned(), list_bounds))
            .style(tokens.themed("sortable_list_container", ThemeRole::Surface)),
        list_bounds,
    );

    let inset = PADDING.min(list_bounds.width * 0.5);
    let vertical_inset = PADDING.min(list_bounds.height * 0.5);
    let available_height = list_bounds.height - vertical_inset * 2.0;
    let count = list.order().len().max(1) as f64;
    let gap = ROW_GAP.min(available_height / count);
    let row_height = control.min((available_height - gap * (count - 1.0)) / count);
    for (index, item) in list.items().into_iter().enumerate() {
        let row = Rect {
            x: list_bounds.x + inset,
            y: list_bounds.y + vertical_inset + index as f64 * (row_height + gap),
            width: list_bounds.width - inset * 2.0,
            height: row_height,
        };
        tree.add_overlay_child(
            id,
            sortable_item_part(list, item, taffy::Style::default(), tokens),
            row,
        );
    }

    let footer_y = bounds.y + bounds.height - footer_height;
    let button_gap = ROW_GAP.min(bounds.width * 0.25);
    let button_width = footer_height.min((bounds.width - button_gap) * 0.5);
    let down_x = bounds.x + bounds.width - button_width;
    let up_x = down_x - button_gap - button_width;
    let buttons = list.move_button_ids();
    for (id, (icon, x)) in buttons
        .into_iter()
        .flatten()
        .zip([(UP_SVG, up_x), (DOWN_SVG, down_x)])
    {
        let rect = Rect {
            x,
            y: footer_y,
            width: button_width,
            height: footer_height,
        };
        let Some(semantics) = list.move_button_semantics(id, rect) else {
            continue;
        };
        let enabled = !semantics.disabled;
        let fg = if enabled {
            tokens.fg
        } else {
            tokens.fg_disabled
        };
        let style = tokens.themed("sortable_list_move", ThemeRole::Control);
        let paint_style = style.clone();
        let icon = SvgIcon::parse(icon).ok();
        let side = f64::from(tokens.icon_size).min(rect.width).min(rect.height);
        tree.add_overlay(
            PartSpec::new(id)
                .interactive(true)
                .cursor(if enabled {
                    CursorIcon::Pointer
                } else {
                    CursorIcon::NotAllowed
                })
                .state(
                    PartState::new()
                        .with_flag(PartStateFlags::PRESSED, list.is_move_pressed(id))
                        .with_flag(PartStateFlags::DISABLED, !enabled),
                )
                .semantics(semantics)
                .style(style)
                .render_slot(move |cx, rect, state| {
                    let color = paint_style
                        .resolve(state)
                        .text_color
                        .map_or(fg, |(r, g, b)| Color::from_rgb8(r, g, b));
                    draw_icon(
                        cx,
                        icon.as_ref(),
                        rect,
                        rect.x + (rect.width - side) * 0.5,
                        side,
                        color,
                    );
                }),
            rect,
        );
    }

    let status_text = list.status_text();
    let status_right = if buttons.is_some() {
        up_x - FOOTER_GAP
    } else {
        bounds.x + bounds.width - inset
    };
    let status_bounds = Rect {
        x: bounds.x + inset,
        y: footer_y,
        width: (status_right - bounds.x - inset).max(0.0),
        height: footer_height,
    };
    let text = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    let text_height = f64::from(tokens.line_height).min(footer_height);
    tree.add_overlay(
        PartSpec::new(status)
            .semantics(
                SemanticsNode::new(status, Role::Status, status_text.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                if rect.width > 0.0 && text_height > 0.0 {
                    cx.draw_text_left(
                        Rect {
                            y: rect.y + (rect.height - text_height) * 0.5,
                            height: text_height,
                            ..rect
                        },
                        &status_text,
                        text,
                    );
                }
            }),
        status_bounds,
    );
}
