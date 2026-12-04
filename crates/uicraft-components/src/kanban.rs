//! Geist Kanban board with draggable cards and button-based movement.
//! Installed via `uicraft add kanban`.

use uicraft::{
    behaviors::{DropPosition, DropTarget},
    prelude::*,
};

use super::icons::{LucideIcon, with_centered_icon};
use super::tokens::{GeistTokens, ThemeRole};

const GAP: f64 = 8.0;
const PADDING: f64 = 8.0;
const CARD_GAP: f64 = 4.0;
const ARROWS: [LucideIcon; 4] = [
    LucideIcon::ArrowLeft,
    LucideIcon::ArrowRight,
    LucideIcon::ArrowUp,
    LucideIcon::ArrowDown,
];

pub fn kanban_column_part(
    col: &KanbanColumn,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    column_part(col, layout, tokens, None)
}

fn column_part(
    col: &KanbanColumn,
    layout: taffy::Style,
    tokens: &GeistTokens,
    marker: Option<Rect>,
) -> PartSpec {
    let title = col.title.clone();
    let height = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let marker_color = tokens.ring;
    let text = tokens
        .control_text(if col.disabled {
            tokens.fg_disabled
        } else {
            tokens.fg
        })
        .weight(600)
        .overflow(TextOverflow::Ellipsis);
    PartSpec::new(col.node_id)
        .layout(layout)
        .semantics(
            SemanticsNode::new(col.node_id, Role::Region, title.clone())
                .with_disabled(col.disabled),
        )
        .style(tokens.themed("kanban", ThemeRole::Surface))
        .render_slot(move |cx, rect, _| {
            let header = Rect {
                height: height.min(rect.height),
                ..rect
            };
            draw_label(cx, header, &title, line, text);
            if let Some(marker) = marker {
                cx.fill_rounded_rect(marker, 1.0, marker_color);
            }
        })
}

pub fn kanban_card_part(
    card: &KanbanCard,
    dragging: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    card_part(
        SemanticsNode::new(card.id, Role::Button, card.title.clone()),
        dragging,
        false,
        layout,
        tokens,
    )
}

fn card_part(
    semantics: SemanticsNode,
    dragging: bool,
    pointer_dragging: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = semantics.selected == Some(true);
    let disabled = semantics.disabled;
    let label = semantics.label.clone();
    let line = f64::from(tokens.line_height);
    let text = tokens
        .control_text(if disabled {
            tokens.fg_disabled
        } else {
            tokens.fg
        })
        .overflow(TextOverflow::Ellipsis);
    let style = tokens
        .role_style(ThemeRole::Control)
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::SELECTED | PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(tokens.surface_disabled)
                .border(1.0, tokens.border_disabled),
        );
    PartSpec::new(semantics.id)
        .layout(layout)
        .semantics(semantics)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if pointer_dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, dragging)
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .style(tokens.themed_only("kanban_card", style))
        .render_slot(move |cx, rect, _| draw_label(cx, rect, &label, line, text))
}

fn draw_label(cx: &mut PaintCx<'_>, bounds: Rect, label: &str, line: f64, text: TextStyle) {
    let height = line.min(bounds.height);
    let width = bounds.width - PADDING * 2.0;
    if height > 0.0 && width > 0.0 {
        cx.draw_text_left(
            Rect {
                x: bounds.x + PADDING,
                y: bounds.y + (bounds.height - height) * 0.5,
                width,
                height,
            },
            label,
            text,
        );
    }
}

/// Hit-test the actual pointer location while the runtime reports a captured source.
pub fn kanban_target_at(
    tree: &UnstyledTree,
    board: &KanbanBoard,
    point: Point,
) -> Option<DropTarget> {
    let column = board.columns().iter().find(|column| {
        !column.disabled
            && tree
                .bounds_of(column.node_id)
                .is_some_and(|rect| rect.contains(point))
    })?;
    let source = board.dnd().pointer_source();
    let index = column
        .cards
        .iter()
        .filter(|card| Some(card.id) != source)
        .take_while(|card| {
            tree.bounds_of(card.id)
                .is_some_and(|rect| point.y >= rect.y + rect.height * 0.5)
        })
        .count();
    Some(DropTarget {
        container: column.container_id,
        position: DropPosition::AtIndex(index),
    })
}

/// Mount columns, cards, movement controls and a polite status announcement.
pub fn mount_kanban(
    tree: &mut UnstyledTree,
    board: &KanbanBoard,
    bounds: Rect,
    label: &str,
    status_id: NodeId,
    tokens: &GeistTokens,
) {
    let control = f64::from(tokens.ctrl_height);
    let footer_height = control.min(bounds.height);
    let column_height = (bounds.height - footer_height - GAP).max(0.0);
    let count = board.columns().len().max(1) as f64;
    let gap = GAP.min(bounds.width / count);
    let column_width = (bounds.width - gap * (count - 1.0)) / count;
    let drag = board.dnd().active();
    let target = board.drop_target();
    tree.add_overlay(
        PartSpec::new(board.id()).semantics(board.board_semantics(label.to_owned(), bounds)),
        bounds,
    );
    for (index, column) in board.columns().iter().enumerate() {
        let rect = Rect {
            x: bounds.x + index as f64 * (column_width + gap),
            y: bounds.y,
            width: column_width,
            height: column_height,
        };
        let header = control.min(rect.height);
        let inset = PADDING.min(rect.width * 0.5);
        let available = (rect.height - header - PADDING).max(0.0);
        let n = column.cards.len().max(1) as f64;
        let card_gap = CARD_GAP.min(available / n);
        let height = control.min((available - card_gap * (n - 1.0)) / n);
        let cards_y = rect.y + header;
        let row = |index: usize| Rect {
            x: rect.x + inset,
            y: cards_y + index as f64 * (height + card_gap),
            width: rect.width - inset * 2.0,
            height,
        };
        let marker = target
            .filter(|target| target.container == column.container_id)
            .map(|target| {
                let insertion = match target.position {
                    DropPosition::AtIndex(index) => index,
                    _ => column.cards.len(),
                };
                let mut candidates = column
                    .cards
                    .iter()
                    .enumerate()
                    .filter(|(_, card)| drag.is_none_or(|active| active.item != card.id));
                let y = candidates.nth(insertion).map_or_else(
                    || row(column.cards.len()).y - card_gap * 0.5,
                    |(i, _)| row(i).y - card_gap * 0.5,
                );
                Rect {
                    x: rect.x + inset,
                    y: y.clamp(rect.y, (rect.y + rect.height - 2.0).max(rect.y)),
                    width: rect.width - inset * 2.0,
                    height: 2.0,
                }
            });
        tree.add_overlay_child(
            board.id(),
            column_part(column, taffy::Style::default(), tokens, marker)
                .semantics(board.column_semantics(column, rect)),
            rect,
        );
        for (index, card) in column.cards.iter().enumerate() {
            let bounds = row(index);
            if let Some(semantics) = board.card_semantics(card.id, bounds) {
                let moving = drag.is_some_and(|active| active.item == card.id);
                tree.add_overlay_child(
                    column.node_id,
                    card_part(
                        semantics,
                        moving,
                        moving && drag.is_some_and(|active| !active.via_keyboard),
                        taffy::Style::default(),
                        tokens,
                    ),
                    bounds,
                );
            }
        }
    }
    mount_board_footer(tree, board, bounds, footer_height, status_id, tokens);
}

fn mount_board_footer(
    tree: &mut UnstyledTree,
    board: &KanbanBoard,
    bounds: Rect,
    height: f64,
    status_id: NodeId,
    tokens: &GeistTokens,
) {
    let buttons = board.move_button_ids();
    let gap = CARD_GAP.min(bounds.width * 0.125);
    let width = height.min((bounds.width - gap * 3.0) * 0.25);
    let right = bounds.x + bounds.width;
    let x = right - (width * 4.0 + gap * 3.0);
    let y = bounds.y + bounds.height - height;
    for (index, (id, arrow)) in buttons.into_iter().flatten().zip(ARROWS).enumerate() {
        let rect = Rect {
            x: x + index as f64 * (width + gap),
            y,
            width,
            height,
        };
        if let Some(semantics) = board.move_button_semantics(id, rect) {
            let disabled = semantics.disabled;
            let part = PartSpec::new(id)
                .interactive(true)
                .cursor(if disabled {
                    CursorIcon::NotAllowed
                } else {
                    CursorIcon::Pointer
                })
                .state(
                    PartState::new()
                        .with_flag(PartStateFlags::PRESSED, board.is_move_pressed(id))
                        .with_flag(PartStateFlags::DISABLED, disabled),
                )
                .semantics(semantics);
            let style = tokens.themed("kanban_move", ThemeRole::Control);
            tree.add_overlay(with_centered_icon(part, arrow.icon(), style, tokens), rect);
        }
    }
    let status = board.status_text();
    let status_right = if buttons.is_some() { x } else { right };
    let status_bounds = Rect {
        x: bounds.x,
        y,
        width: (status_right - bounds.x).max(0.0),
        height,
    };
    let line = f64::from(tokens.line_height);
    let text = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay(
        PartSpec::new(status_id)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| draw_label(cx, rect, &status, line, text)),
        status_bounds,
    );
}
