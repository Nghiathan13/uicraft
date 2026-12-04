use uicraft::prelude::*;
use uicraft_behaviors::PaginationItem;
use uicraft_components::{
    pagination::{pagination_control_part, pagination_ellipsis_part, pagination_navigation_part},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Results pagination";
pub const INITIAL_PAGE: usize = 6;
pub const TOTAL_PAGES: usize = 12;
const PAGE_SIZE: usize = 3;

pub fn create_pagination([nav, previous, next]: [NodeId; 3], page_base: u64) -> Pagination {
    Pagination::new(nav, previous, next, page_base, TOTAL_PAGES, INITIAL_PAGE).with_options(0, 1)
}

// Route ordinary Tab with pagination.tab_order(); pass Enter, Space, and pointer or semantic
// actions to pagination.handle_event(). A ValueChanged effect updates the results and status.
pub fn mount_pagination(
    tree: &mut UnstyledTree,
    pagination: &Pagination,
    status_id: NodeId,
    row_ids: [NodeId; PAGE_SIZE],
    ellipsis_ids: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let items = pagination.items();
    let button_height = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap) * 0.5;
    let previous_width = 2.0 * button_height;
    let next_width = 1.5 * button_height;
    let width = previous_width
        + next_width
        + items.len() as f64 * button_height
        + (items.len() + 1) as f64 * gap;
    let x = area.x + ((area.width - width) * 0.5).max(0.0);
    let y = area.y
        + ((area.height - button_height - (PAGE_SIZE + 1) as f64 * line - 7.0 * gap) * 0.5)
            .max(0.0);
    let text = tokens.control_text(tokens.fg);
    let first = (pagination.current_page().saturating_sub(1)) * PAGE_SIZE + 1;
    let total = pagination.total_pages() * PAGE_SIZE;
    let status = if total == 0 {
        "No results".to_owned()
    } else {
        format!(
            "Page {} of {} · Results {}–{} of {total}",
            pagination.current_page(),
            pagination.total_pages(),
            first,
            first + PAGE_SIZE - 1
        )
    };
    let status_rect = Rect {
        x,
        y,
        width: width.min(area.width),
        height: line,
    };
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_left(rect, &status, text)),
        status_rect,
    );
    if total != 0 {
        for (offset, id) in row_ids.into_iter().enumerate() {
            let label = format!("Model profile {}", first + offset);
            tree.add_overlay(
                PartSpec::new(id)
                    .z_index(1)
                    .semantics(SemanticsNode::new(id, Role::Label, label.clone()))
                    .render_slot(move |cx, rect, _| cx.draw_text_left(rect, &label, text)),
                Rect {
                    y: y + (offset + 1) as f64 * (line + gap),
                    ..status_rect
                },
            );
        }
    }

    let nav_id = pagination.id();
    let bounds = Rect {
        x,
        y: y + (PAGE_SIZE + 1) as f64 * (line + gap) + gap,
        width,
        height: button_height,
    };
    tree.add_overlay(
        pagination_navigation_part(pagination, LABEL).z_index(1),
        bounds,
    );
    let mut next_x = bounds.x;
    let mut ellipses = ellipsis_ids.into_iter();
    let controls = std::iter::once(Some((
        pagination.prev_id(),
        "Previous".to_owned(),
        previous_width,
    )))
    .chain(items.into_iter().map(|item| match item {
        PaginationItem::Page(page) => Some((
            pagination.page_node_id(page),
            page.to_string(),
            button_height,
        )),
        PaginationItem::Ellipsis => None,
    }))
    .chain(std::iter::once(Some((
        pagination.next_id(),
        "Next".to_owned(),
        next_width,
    ))));
    for control in controls {
        let size = control.as_ref().map_or(button_height, |(_, _, size)| *size);
        let rect = Rect {
            x: next_x,
            width: size,
            ..bounds
        };
        if let Some((id, label, _)) = control {
            if let Some(part) = pagination_control_part(
                pagination,
                id,
                label,
                tokens.control_layout(size as f32),
                tokens,
            ) {
                tree.add_overlay_child(nav_id, part, rect);
            }
        } else if let Some(id) = ellipses.next() {
            tree.add_overlay_child(nav_id, pagination_ellipsis_part(id, tokens), rect);
        }
        next_x += size + gap;
    }
}
