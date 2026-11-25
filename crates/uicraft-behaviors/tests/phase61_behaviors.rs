//! Contract tests & `proptest` fuzzing cho 4 Behavior mới ở Pha 6.1:
//! - `FocusVisible`
//! - `SafePolygon`
//! - `PaginationModel`
//! - `CrossContainerDnd`

use proptest::prelude::*;
use uicraft_behaviors::{
    ContainerId, CrossContainerDnd, DropPosition, DropTarget, FocusVisible, InputEvent, Key,
    Modifiers, NodeId, PaginationItem, PaginationModel, Point, PointerButton, Rect, SafePolygon,
    SafePolygonHit, SemanticAction, apply_cross_container_transfer, apply_same_container_move,
};

proptest! {
    /// Kiểm chứng toàn bộ bất biến toán học của `PaginationModel` trên mọi cấu hình ngẫu nhiên!
    #[test]
    fn pagination_invariants_hold_for_any_inputs(
        total in 0usize..=200,
        initial in 0usize..=250,
        sibling in 0usize..=4,
        boundary in 0usize..=4,
    ) {
        let model = PaginationModel::with_options(total, initial, sibling, boundary);
        let items = model.items();

        if total == 0 {
            prop_assert!(items.is_empty());
            prop_assert_eq!(model.current_page(), 0);
            prop_assert!(!model.can_prev());
            prop_assert!(!model.can_next());
        } else {
            prop_assert!(model.current_page() >= 1 && model.current_page() <= total);
            prop_assert!(items.contains(&PaginationItem::Page(model.current_page())));

            // Kiểm tra tăng dần nghiêm ngặt, không 2 Ellipsis kề nhau, không Ellipsis thay cho đúng 1 trang!
            let mut prev_page: Option<usize> = None;
            let mut prev_was_ellipsis = false;
            for (idx, &item) in items.iter().enumerate() {
                match item {
                    PaginationItem::Page(p) => {
                        prop_assert!(p >= 1 && p <= total);
                        if let Some(prev) = prev_page {
                            prop_assert!(p > prev, "Trang phải tăng nghiêm ngặt: {prev} -> {p} trong {items:?}");
                            if prev_was_ellipsis {
                                prop_assert!(
                                    p - prev >= 3,
                                    "Không được thay đúng 1 trang bằng Ellipsis: {prev}, ..., {p} trong {items:?}"
                                );
                            }
                        }
                        prev_page = Some(p);
                        prev_was_ellipsis = false;
                    }
                    PaginationItem::Ellipsis => {
                        prop_assert!(!prev_was_ellipsis, "Không được có 2 Ellipsis liền nhau: {items:?}");
                        if boundary >= 1 {
                            prop_assert!(
                                idx > 0 && idx + 1 < items.len(),
                                "Khi boundary >= 1, Ellipsis không được ở 2 đầu mút: {items:?}"
                            );
                        }
                        prev_was_ellipsis = true;
                    }
                }
            }
        }
    }

    /// Mọi điểm dọc theo đường thẳng từ `exit_point` tới tâm `target_rect` đều phải nằm trong `SafePolygon`!
    #[test]
    fn safe_polygon_always_covers_direct_path_to_target_center(
        tx in 50.0f64..300.0,
        ty in 50.0f64..300.0,
        tw in 40.0f64..200.0,
        th in 40.0f64..200.0,
        dx in -150.0f64..150.0,
        dy in -150.0f64..150.0,
        t in 0.0f64..=1.0,
    ) {
        let target = Rect { x: tx, y: ty, width: tw, height: th };
        let center = Point { x: tx + tw * 0.5, y: ty + th * 0.5 };
        let exit = Point { x: center.x + dx, y: center.y + dy };
        let trigger = Rect { x: exit.x - 10.0, y: exit.y - 10.0, width: 20.0, height: 20.0 };

        let poly = SafePolygon::new(trigger, target, exit);
        let probe = Point {
            x: exit.x + (center.x - exit.x) * t,
            y: exit.y + (center.y - exit.y) * t,
        };
        prop_assert!(
            poly.contains(probe),
            "Đoạn thẳng nối exit ({exit:?}) -> center ({center:?}) tại t={t} bị rớt khỏi SafePolygon!"
        );

        let mut poly_mut = poly;
        prop_assert_eq!(poly_mut.evaluate(center), SafePolygonHit::EnteredTarget);
    }

    /// Chuyển phần tử giữa 2 container hoặc trong cùng 1 container luôn bảo toàn 100% tập phần tử!
    #[test]
    fn cross_container_transfer_preserves_multiset_of_items(
        src_len in 1usize..20,
        dst_len in 0usize..20,
        from_raw in 0usize..25,
        to_raw in 0usize..25,
        use_append in any::<bool>(),
    ) {
        let mut src: Vec<usize> = (0..src_len).collect();
        let mut dst: Vec<usize> = (100..100 + dst_len).collect();
        let mut expected_all: Vec<usize> = src.iter().chain(&dst).copied().collect();
        expected_all.sort_unstable();

        let from = from_raw % src_len;
        let pos = if use_append {
            DropPosition::Append
        } else {
            DropPosition::AtIndex(to_raw)
        };
        prop_assert!(apply_cross_container_transfer(&mut src, &mut dst, from, pos));

        let mut actual_all: Vec<usize> = src.iter().chain(&dst).copied().collect();
        actual_all.sort_unstable();
        prop_assert_eq!(actual_all, expected_all);

        // Thử luôn same-container move trên dst
        if !dst.is_empty() {
            let mut before = dst.clone();
            before.sort_unstable();
            let dst_from = from_raw % dst.len();
            prop_assert!(apply_same_container_move(
                &mut dst,
                dst_from,
                DropPosition::AtIndex(to_raw)
            ));
            let mut after = dst.clone();
            after.sort_unstable();
            prop_assert_eq!(after, before);
        }
    }
}

#[test]
fn focus_visible_never_shows_ring_when_window_is_blurred_and_recovers_on_refocus() {
    let mut fv = FocusVisible::new();
    let seq = [
        InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        InputEvent::WindowFocused(false),
        InputEvent::PointerDown {
            position: Point { x: 1.0, y: 1.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        },
        InputEvent::WindowFocused(true),
        InputEvent::SemanticAction {
            target: NodeId(2),
            action: SemanticAction::Click,
        },
    ];

    let _ = fv.handle_event(&seq[0]);
    assert!(fv.is_focus_visible());
    let _ = fv.handle_event(&seq[1]);
    assert!(!fv.is_focus_visible());
    assert!(!fv.is_focus_visible_for(true));
    let _ = fv.handle_event(&seq[2]);
    let _ = fv.handle_event(&seq[3]);
    assert!(!fv.is_focus_visible());
    let _ = fv.handle_event(&seq[4]);
    assert!(fv.is_focus_visible());
}

#[test]
fn cross_dnd_supports_dropping_file_into_folder_item() {
    let mut dnd = CrossContainerDnd::new().with_threshold(2.0);
    let _ = dnd.pointer_down(
        PointerButton::Primary,
        NodeId(10),
        ContainerId(1),
        0,
        Point { x: 0.0, y: 0.0 },
    );
    let _ = dnd.pointer_move(
        Point { x: 10.0, y: 0.0 },
        Some(DropTarget {
            container: ContainerId(1),
            position: DropPosition::IntoItem(NodeId(99)),
        }),
    );
    let (outcome, _) = dnd.pointer_up(PointerButton::Primary);
    let out = outcome.expect("Thả vào thư mục khác ID phải thành công");
    assert_eq!(out.item, NodeId(10));
    assert_eq!(out.to.position, DropPosition::IntoItem(NodeId(99)));
}
