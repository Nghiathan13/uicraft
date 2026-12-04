use uicraft::{
    behaviors::{ContainerId, DropPosition},
    prelude::*,
};
use uicraft_components::{
    kanban::{kanban_target_at, mount_kanban},
    tokens::GeistTokens,
};

#[test]
fn board_layout_handles_empty_columns_and_same_column_drop_order() {
    let [
        board_id,
        todo,
        doing,
        locked,
        a,
        b,
        left,
        right,
        up,
        down,
        status,
    ] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(NodeId);
    let mut board = KanbanBoard::new(
        board_id,
        vec![
            KanbanColumn::new(
                ContainerId(1),
                todo,
                "To do",
                vec![KanbanCard::new(a, "Set up"), KanbanCard::new(b, "Run")],
            ),
            KanbanColumn::new(ContainerId(2), doing, "In progress", vec![]),
            KanbanColumn::new(ContainerId(3), locked, "Archived", vec![]).with_disabled(true),
        ],
    )
    .with_move_buttons([left, right, up, down]);
    let tokens = GeistTokens::default();
    let mut tree = UnstyledTree::default();
    let bounds = Rect {
        x: 20.0,
        y: 20.0,
        width: 450.0,
        height: 202.0,
    };
    let viewport = Size {
        width: 500.0,
        height: 240.0,
    };
    mount_kanban(&mut tree, &board, bounds, "Task board", status, &tokens);
    tree.compute_layout(viewport);

    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    assert_eq!(semantics.find(todo).unwrap().children, [a, b]);
    assert_eq!(semantics.find(doing).unwrap().label.as_ref(), "In progress");
    assert_eq!(semantics.find(b).unwrap().pos_in_set, Some(2));
    assert_eq!(semantics.find(a).unwrap().bounds.height, 32.0);
    assert_eq!(semantics.find(right).unwrap().bounds.width, 32.0);
    assert_eq!(semantics.find(status).unwrap().live, LiveRegion::Polite);
    assert_eq!(tree.cursor_for(Some(a)), CursorIcon::Grab);

    let center = |id| {
        let r = semantics.find(id).unwrap().bounds;
        Point {
            x: r.x + r.width * 0.5,
            y: r.y + r.height * 0.5,
        }
    };
    board.pointer_down(PointerButton::Primary, a, center(a));
    let index_after_removal = kanban_target_at(&tree, &board, center(b)).unwrap();
    assert_eq!(index_after_removal.position, DropPosition::AtIndex(1));
    let empty_target = kanban_target_at(&tree, &board, center(doing)).unwrap();
    assert_eq!(empty_target.container, ContainerId(2));
    assert_eq!(empty_target.position, DropPosition::AtIndex(0));
    assert_eq!(kanban_target_at(&tree, &board, center(locked)), None);
    assert_eq!(kanban_target_at(&tree, &board, Point::default()), None);

    board.pointer_move(center(doing), Some(empty_target));
    let mut dragging = UnstyledTree::default();
    mount_kanban(&mut dragging, &board, bounds, "Task board", status, &tokens);
    dragging.compute_layout(viewport);
    assert!(audit_semantics_tree(&dragging.semantics_tree()).is_empty());
    let mut scene = Scene::new();
    dragging.paint(&mut PaintCx::new(viewport, &mut scene), Some(a));
    assert!(scene.commands().iter().any(|command| matches!(
        command,
        DrawCmd::FillRoundedRect { rect, color, .. }
            if rect.height == 2.0 && *color == tokens.ring && rect.x > bounds.x + bounds.width / 3.0
    )));
    assert_eq!(dragging.cursor_for(Some(a)), CursorIcon::Grabbing);
}
