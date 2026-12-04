use uicraft::prelude::*;
use uicraft_components::{
    sortable_list::{mount_sortable_list, sortable_index_at, sortable_list_height},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Benchmark workflow";

pub fn create_sortable_list(
    list_id: NodeId,
    items: [NodeId; 4],
    [up, down, _status]: [NodeId; 3],
) -> SortableList {
    let items = items
        .into_iter()
        .zip([
            "Prepare data",
            "Validate profiles",
            "Run benchmark",
            "Publish results",
        ])
        .map(|(id, label)| SortableItem::new(id, label))
        .collect();
    let mut list = SortableList::new(list_id, items).with_move_buttons(up, down);
    list.set_focused(None);
    list
}

// Include list.tab_order() in the host's Tab sequence and apply the returned effects.
pub fn handle_sortable_event(
    list: &mut SortableList,
    tree: &UnstyledTree,
    event: &InputEvent,
) -> Vec<Effect> {
    let index = match event {
        InputEvent::PointerMoved { position, .. } | InputEvent::PointerUp { position, .. } => {
            sortable_index_at(tree, list, *position)
        }
        _ => None,
    };
    list.handle_event(event, index)
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    list: &SortableList,
    controls: [NodeId; 3],
    area: Rect,
    tokens: &GeistTokens,
) {
    let height = sortable_list_height(list, tokens).min(area.height);
    let width = area.width.min(320.0);
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + (area.height - height) * 0.5,
        width,
        height,
    };
    mount_sortable_list(tree, list, bounds, LABEL, controls[2], tokens);
}
