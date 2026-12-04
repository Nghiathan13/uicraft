use uicraft::behaviors::{ContainerId, CrossDropOutcome};
use uicraft::prelude::*;
use uicraft_components::{
    kanban::{kanban_target_at, mount_kanban},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Model release workflow";

pub fn create_kanban(
    board: NodeId,
    [todo, in_progress, done]: [NodeId; 3],
    [review, prepare, benchmark, document]: [NodeId; 4],
    buttons: [NodeId; 4],
) -> KanbanBoard {
    let mut board = KanbanBoard::new(
        board,
        vec![
            KanbanColumn::new(
                ContainerId(1),
                todo,
                "To do",
                vec![
                    KanbanCard::new(review, "Review model card"),
                    KanbanCard::new(prepare, "Prepare evaluation"),
                    KanbanCard::new(document, "Write release notes"),
                ],
            ),
            KanbanColumn::new(
                ContainerId(2),
                in_progress,
                "In progress",
                vec![KanbanCard::new(benchmark, "Run benchmark")],
            ),
            KanbanColumn::new(ContainerId(3), done, "Done", vec![]),
        ],
    )
    .with_move_buttons(buttons);
    board.set_focused(None);
    board
}

// Include board.tab_order() in the window's Tab sequence. Apply the returned effects,
// and persist the optional outcome only after a completed move.
pub fn handle_kanban_event(
    board: &mut KanbanBoard,
    tree: &UnstyledTree,
    event: &InputEvent,
) -> (Option<CrossDropOutcome>, Vec<Effect>) {
    let destination = match event {
        InputEvent::PointerMoved { position, .. } | InputEvent::PointerUp { position, .. } => {
            kanban_target_at(tree, board, *position)
        }
        _ => None,
    };
    board.handle_event(event, destination)
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    board: &KanbanBoard,
    status: NodeId,
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(560.0);
    let height = area.height.min(246.0);
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + (area.height - height) * 0.5,
        width,
        height,
    };
    mount_kanban(tree, board, bounds, LABEL, status, tokens);
}
