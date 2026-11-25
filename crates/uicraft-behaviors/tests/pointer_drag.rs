//! Contract Tests: Pointer, Drag, Reorder, Resizable & HoverIntent (`SkipDelayGroup`).

mod common;

use common::{assert_has_effect, assert_no_effects};
use uicraft_behaviors::{
    DragBehavior, Effect, HoverIntent, HoverTransition, Key, NodeId, Orientation, Point,
    PointerButton, PressBehavior, ReorderBehavior, ResizableBehavior, SkipDelayGroup, TimerId,
    Timestamp,
};

#[test]
fn press_behavior_pointer_drag_off_and_keyboard_repeat_contract() {
    let mut press = PressBehavior::new();

    // Chuột giữa & chuột phải không kích hoạt.
    assert_no_effects(&press.pointer_down(PointerButton::Middle, Some(NodeId(1))));
    assert_no_effects(&press.pointer_down(PointerButton::Secondary, Some(NodeId(1))));

    // Nhấn nút 1 nhưng nhả trên nút 2 -> hủy click (không Activated).
    press.pointer_down(PointerButton::Primary, Some(NodeId(1)));
    let up = press.pointer_up(PointerButton::Primary, Some(NodeId(2)));
    assert!(!up.contains(&Effect::Activated(NodeId(1))));
    assert!(!up.contains(&Effect::Activated(NodeId(2))));

    // Giữ Enter (repeat = true) bị bỏ qua; key_up mới phát Activated.
    assert_has_effect(
        &press.key_down(&Key::Enter, false, Some(NodeId(5))),
        &Effect::RequestRedraw,
    );
    assert_no_effects(&press.key_down(&Key::Enter, true, Some(NodeId(5))));
    let key_up = press.key_up(&Key::Enter);
    assert_has_effect(&key_up, &Effect::Activated(NodeId(5)));
    assert_no_effects(&press.key_up(&Key::Enter)); // gọi lặp không bắn lần 2.
}

#[test]
fn drag_and_reorder_pointer_and_keyboard_contracts() {
    let mut drag = DragBehavior::new();
    assert!(drag.pointer_move(Point { x: 10.0, y: 10.0 }).is_none());

    let down = drag.pointer_down(
        PointerButton::Primary,
        NodeId(7),
        Point { x: 10.0, y: 20.0 },
    );
    assert_has_effect(&down, &Effect::CapturePointer(NodeId(7)));
    let d = drag
        .pointer_move(Point { x: 25.0, y: 5.0 })
        .expect("Phải trả DragDelta");
    assert_eq!((d.dx, d.dy), (15.0, -15.0));

    let up = drag.pointer_up(PointerButton::Primary);
    assert_has_effect(&up, &Effect::ReleasePointer(NodeId(7)));
    assert_no_effects(&drag.pointer_up(PointerButton::Primary));

    // Reorder bằng chuột: start_pointer -> move_to_index -> cancel phải ReleasePointer & trả thứ tự gốc!
    let mut reorder = ReorderBehavior::new(vec![NodeId(1), NodeId(2), NodeId(3)]);
    let start = reorder.start_pointer(NodeId(3));
    assert_has_effect(&start, &Effect::CapturePointer(NodeId(3)));
    let moved = reorder.move_to_index(0);
    assert_has_effect(
        &moved,
        &Effect::Reordered {
            item: NodeId(3),
            from: 2,
            to: 0,
        },
    );
    assert_eq!(reorder.order(), &[NodeId(3), NodeId(1), NodeId(2)]);

    // Nhấn Esc khi đang kéo bằng chuột -> hủy & nhả pointer capture!
    let esc = reorder.handle_key_down(&Key::Escape);
    assert_has_effect(&esc, &Effect::ReleasePointer(NodeId(3)));
    assert_eq!(reorder.order(), &[NodeId(1), NodeId(2), NodeId(3)]);
}

#[test]
fn resizable_vertical_non_collapsible_and_large_step_contract() {
    let mut res =
        ResizableBehavior::new(NodeId(1), Orientation::Vertical, 100.0, 300.0, 150.0, 10.0)
            .with_collapsible(false);

    // Non-collapsible -> Enter không làm gì.
    assert_no_effects(&res.handle_key_down(&Key::Enter, false));
    assert!(!res.is_collapsed());

    // Shift + ArrowDown = large step (+40px -> 190px).
    let e = res.handle_key_down(&Key::ArrowDown, true);
    assert_has_effect(
        &e,
        &Effect::ValueChanged {
            target: NodeId(1),
            value: 190.0,
        },
    );

    // Home / End nhảy tới min / max; gọi lặp End phải idempotent.
    res.handle_key_down(&Key::End, false);
    assert_eq!(res.size(), 300.0);
    assert_no_effects(&res.handle_key_down(&Key::End, false));

    res.handle_key_down(&Key::Home, false);
    assert_eq!(res.size(), 100.0);
}

#[test]
fn hover_intent_close_delay_and_skip_delay_window_boundaries() {
    let mut group = SkipDelayGroup::new(300);
    let mut tip_a = HoverIntent::new(NodeId(1), TimerId(1), 400, 100);
    let mut tip_b = HoverIntent::new(NodeId(2), TimerId(2), 400, 100);

    // Mở tip_a sau 400ms.
    tip_a.pointer_enter(false, Timestamp(0), Some(&mut group));
    assert_eq!(
        tip_a.handle_timer(TimerId(1), Timestamp(400), Some(&mut group)),
        HoverTransition::ShouldOpen
    );

    // Rời chuột khỏi tip_a ở t=500 -> hẹn đóng sau 100ms, nhưng quay lại ở t=550 -> hủy đóng!
    let (tr, eff) = tip_a.pointer_leave(true, Timestamp(500), Some(&mut group));
    assert_eq!(tr, HoverTransition::None);
    assert_has_effect(
        &eff,
        &Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 100,
        },
    );
    let (_, cancel_eff) = tip_a.pointer_enter(true, Timestamp(550), Some(&mut group));
    assert_has_effect(&cancel_eff, &Effect::CancelTimer(TimerId(1)));

    // Rời thật ở t=600 -> đóng ở t=700.
    tip_a.pointer_leave(true, Timestamp(600), Some(&mut group));
    assert_eq!(
        tip_a.handle_timer(TimerId(1), Timestamp(700), Some(&mut group)),
        HoverTransition::ShouldClose
    );

    // Đúng ngưỡng t=1000 (700 + 300ms): vẫn nằm trong skip_window -> tip_b mở 0ms!
    let (tr_in, _) = tip_b.pointer_enter(false, Timestamp(1000), Some(&mut group));
    assert_eq!(tr_in, HoverTransition::ShouldOpen);

    // Đóng tip_b ở t=1100, đợi quá ngưỡng t=1401 (elapsed = 301 > 300ms) -> tip_a phải đợi lại 400ms!
    tip_b.pointer_leave(true, Timestamp(1100), Some(&mut group));
    tip_b.handle_timer(TimerId(2), Timestamp(1200), Some(&mut group));
    let (tr_out, eff_out) = tip_a.pointer_enter(false, Timestamp(1501), Some(&mut group));
    assert_eq!(tr_out, HoverTransition::None);
    assert_has_effect(
        &eff_out,
        &Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 400,
        },
    );
}
