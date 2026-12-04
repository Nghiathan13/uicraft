use uicraft::prelude::*;
use uicraft_components::{
    sortable_list::{
        mount_sortable_list, sortable_index_at, sortable_item_style, sortable_list_height,
    },
    tokens::GeistTokens,
};

#[test]
fn mounted_sortable_list_exposes_rows_move_buttons_and_a_drop_surface() {
    let [list_id, first, second, third, up, down, status] = [1, 2, 3, 4, 5, 6, 7].map(NodeId);
    let list = SortableList::new(
        list_id,
        vec![
            SortableItem::new(first, "Compare models"),
            SortableItem::new(second, "Check hardware"),
            SortableItem::new(third, "Save a profile"),
        ],
    )
    .with_move_buttons(up, down);
    let tokens = GeistTokens::default();
    let mut tree = UnstyledTree::default();
    tree.begin_frame(Default::default(), Some(first));
    mount_sortable_list(
        &mut tree,
        &list,
        Rect {
            x: 20.0,
            y: 20.0,
            width: 332.0,
            height: sortable_list_height(&list, &tokens),
        },
        "Tuning steps",
        status,
        &tokens,
    );
    let viewport = Size {
        width: 400.0,
        height: 300.0,
    };
    tree.compute_layout(viewport);
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    assert_eq!(
        semantics.find(list_id).unwrap().children,
        [first, second, third]
    );
    let second_node = semantics.find(second).unwrap();
    assert_eq!(second_node.role, Role::ListboxOption);
    assert_eq!(second_node.pos_in_set, Some(2));
    assert_eq!(second_node.set_size, Some(3));
    assert_eq!(second_node.bounds.height, 32.0);
    assert!(semantics.find(up).unwrap().disabled);
    assert_eq!(semantics.find(down).unwrap().controls, [list_id]);
    assert_eq!(semantics.find(down).unwrap().bounds.width, 32.0);
    assert_eq!(semantics.find(status).unwrap().live, LiveRegion::Polite);

    let point = Point {
        x: second_node.bounds.x + 1.0,
        y: second_node.bounds.y + 1.0,
    };
    assert_eq!(sortable_index_at(&tree, &list, point), Some(1));
    let gap = Point {
        y: second_node.bounds.y - 1.0,
        ..point
    };
    assert_eq!(tree.hit_test(gap), None);
    assert_eq!(sortable_index_at(&tree, &list, gap), Some(1));
    let footer = Point {
        y: semantics.find(down).unwrap().bounds.y + 1.0,
        ..point
    };
    assert_eq!(sortable_index_at(&tree, &list, footer), None);
    assert_eq!(tree.cursor_for(Some(second)), CursorIcon::Grab);
    assert_eq!(tree.cursor_for(Some(down)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(up)), CursorIcon::NotAllowed);

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(second));
    assert_eq!(
        scene
            .commands()
            .iter()
            .filter(|command| matches!(command, DrawCmd::DrawSvg { .. }))
            .count(),
        6,
    );
    assert!(scene.commands().iter().any(|command| matches!(
        command, DrawCmd::DrawText { text, .. } if text.as_ref() == "Check hardware"
    )));
}

#[test]
fn row_selection_keeps_typography_and_keyboard_focus_is_visible() {
    for tokens in [GeistTokens::default(), GeistTokens::geist_dark()] {
        let style = sortable_item_style(&tokens);
        let idle = style.resolve(&PartState::new());
        let selected = style.resolve(&PartState::new().with_flag(PartStateFlags::SELECTED, true));
        assert_eq!(idle.font_size, selected.font_size);
        assert_eq!(idle.font_bold, selected.font_bold);
        assert_eq!(
            selected.background,
            Some(Background::Solid(tokens.surface_active))
        );

        let keyboard =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(keyboard.focus_ring_width, Some(2.0));
        assert_eq!(keyboard.focus_ring_offset, Some(2.0));
    }
}
