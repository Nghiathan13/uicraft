//! WAI-ARIA APG Conformance Matrix — Nhóm Structured Data & Pickers:
//! `Tree`, `Calendar`, `DatePicker`, `NumberInput`, `Resizable`.

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, Key, Modifiers, NodeId, Orientation, Point, PointerButton,
    TimerId, Timestamp, TreeNodeData,
};
use uicraft_primitives::{
    Calendar, CalendarDate, CalendarSelectionMode, DatePicker, NumberInput, Resizable, Tree,
};

fn key_down(key: Key, shift: bool) -> InputEvent {
    InputEvent::KeyDown {
        key,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ..Default::default()
        },
    }
}

#[test]
fn apg_tree_view_right_left_expand_collapse_and_tri_state() {
    let mut tree = Tree::new(
        vec![
            TreeNodeData {
                id: NodeId(1),
                label: "src".into(),
                parent: None,
                disabled: false,
            },
            TreeNodeData {
                id: NodeId(2),
                label: "lib.rs".into(),
                parent: Some(NodeId(1)),
                disabled: false,
            },
            TreeNodeData {
                id: NodeId(3),
                label: "main.rs".into(),
                parent: Some(NodeId(1)),
                disabled: false,
            },
            TreeNodeData {
                id: NodeId(4),
                label: "Cargo.toml".into(),
                parent: None,
                disabled: false,
            },
        ],
        [],
        true,
        TimerId(1),
    );

    // WAI-ARIA APG TreeView:
    // - Home đưa focus vào hàng đầu tiên (NodeId 1).
    tree.handle_event(&key_down(Key::Home, false), Timestamp(5));
    assert_eq!(tree.focused(), Some(NodeId(1)));

    // - ArrowRight trên nhánh đang đóng -> MỞ nhánh đó (focus giữ ở cha).
    tree.handle_event(&key_down(Key::ArrowRight, false), Timestamp(10));
    assert!(tree.is_expanded(NodeId(1)));
    assert_eq!(tree.focused(), Some(NodeId(1)));

    // - ArrowRight lần 2 trên nhánh đang mở -> nhảy vào CON ĐẦU TIÊN (NodeId 2)!
    tree.handle_event(&key_down(Key::ArrowRight, false), Timestamp(20));
    assert_eq!(tree.focused(), Some(NodeId(2)));

    // - Space tick con 2 -> cha 1 chuyển Indeterminate.
    tree.handle_event(&key_down(Key::Space, false), Timestamp(30));
    assert_eq!(tree.checked_state(NodeId(1)), CheckedState::Indeterminate);

    // - ArrowLeft trên con (leaf) -> nhảy ngược về CHA (NodeId 1)!
    tree.handle_event(&key_down(Key::ArrowLeft, false), Timestamp(40));
    assert_eq!(tree.focused(), Some(NodeId(1)));

    // - ArrowLeft lần 2 trên cha đang mở -> THU GỌN cha!
    tree.handle_event(&key_down(Key::ArrowLeft, false), Timestamp(50));
    assert!(!tree.is_expanded(NodeId(1)));

    // - End / Home di chuyển đầu cuối hàng đang hiện.
    tree.handle_event(&key_down(Key::End, false), Timestamp(60));
    assert_eq!(tree.focused(), Some(NodeId(4)));
    tree.handle_event(&key_down(Key::Home, false), Timestamp(70));
    assert_eq!(tree.focused(), Some(NodeId(1)));
}

#[test]
fn apg_calendar_and_date_picker_grid_navigation() {
    // 1. Calendar APG 2D Grid + năm nhuận 2024-02-29 + PageDown chuyển tháng.
    let mut cal = Calendar::new(CalendarDate::new(2024, 2, 28), CalendarSelectionMode::Range);
    cal.handle_event(&key_down(Key::ArrowRight, false));
    assert_eq!(cal.focused_date(), CalendarDate::new(2024, 2, 29));
    cal.handle_event(&key_down(Key::ArrowRight, false));
    assert_eq!(cal.focused_date(), CalendarDate::new(2024, 3, 1));

    // Enter chốt range đầu (2024-02-28 .. 2024-03-01), rồi chọn range ngược 03-05 -> 03-01!
    cal.handle_event(&key_down(Key::Enter, false));
    assert_eq!(
        cal.selected_range(),
        Some((
            CalendarDate::new(2024, 2, 28),
            CalendarDate::new(2024, 3, 1)
        ))
    );
    for _ in 0..4 {
        cal.handle_event(&key_down(Key::ArrowRight, false));
    }
    cal.handle_event(&key_down(Key::Enter, false));
    for _ in 0..4 {
        cal.handle_event(&key_down(Key::ArrowLeft, false));
    }
    cal.handle_event(&key_down(Key::Enter, false));
    assert_eq!(
        cal.selected_range(),
        Some((CalendarDate::new(2024, 3, 1), CalendarDate::new(2024, 3, 5)))
    );

    // 2. DatePicker: mở popup -> di chuyển + Enter chọn ngày -> tự đóng & trả focus về trigger.
    let mut dp = DatePicker::new(NodeId(10), NodeId(11), CalendarDate::new(2026, 11, 24));
    dp.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(10)),
    });
    dp.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(10)),
    });
    assert!(dp.is_open());

    dp.handle_event(&key_down(Key::ArrowRight, false));
    let pick = dp.handle_event(&key_down(Key::Enter, false));
    assert!(!dp.is_open());
    assert_eq!(dp.selected_date(), Some(CalendarDate::new(2026, 11, 25)));
    assert_eq!(dp.formatted_value(), "2026-11-25");
    assert!(pick.contains(&Effect::SetFocus(NodeId(10))));
}

#[test]
fn apg_number_input_spinbutton_and_window_splitter_contracts() {
    // 1. SpinButton APG: ArrowUp/Down, Shift+Arrow, Home (min), End (max).
    let mut num = NumberInput::new(NodeId(1), NodeId(2), NodeId(3), 0.0, 100.0, 2.0, 50.0);
    num.set_focused(true);
    num.handle_event(&key_down(Key::ArrowUp, false));
    assert_eq!(num.value(), 52.0);
    num.handle_event(&key_down(Key::ArrowDown, true)); // large step = 20.0
    assert_eq!(num.value(), 32.0);
    num.handle_event(&key_down(Key::Home, false));
    assert_eq!(num.value(), 0.0);
    num.handle_event(&key_down(Key::End, false));
    assert_eq!(num.value(), 100.0);

    // 2. Window Splitter APG (`Resizable`): ArrowLeft/Right, Shift large step, Enter collapse/restore, drag capture.
    let mut res = Resizable::new(
        NodeId(20),
        Orientation::Horizontal,
        100.0,
        500.0,
        240.0,
        10.0,
    );
    res.set_focused(true);
    res.handle_event(&key_down(Key::ArrowRight, false));
    assert_eq!(res.primary_size(), 250.0);
    res.handle_event(&key_down(Key::ArrowLeft, true)); // large_step = step * 4 = 40.0
    assert_eq!(res.primary_size(), 210.0);
    res.handle_event(&key_down(Key::Enter, false));
    assert!(res.is_collapsed());
    res.handle_event(&key_down(Key::Enter, false));
    assert!(!res.is_collapsed());
    assert_eq!(res.primary_size(), 210.0);

    let down = res.handle_event(&InputEvent::PointerDown {
        position: Point { x: 210.0, y: 50.0 },
        button: PointerButton::Primary,
        target: Some(NodeId(20)),
    });
    assert!(down.contains(&Effect::CapturePointer(NodeId(20))));
    res.handle_event(&InputEvent::PointerMoved {
        position: Point { x: 260.0, y: 50.0 },
        target: Some(NodeId(20)),
    });
    assert_eq!(res.primary_size(), 260.0);
    let up = res.handle_event(&InputEvent::PointerUp {
        position: Point { x: 260.0, y: 50.0 },
        button: PointerButton::Primary,
        target: Some(NodeId(20)),
    });
    assert!(up.contains(&Effect::ReleasePointer(NodeId(20))));
}
