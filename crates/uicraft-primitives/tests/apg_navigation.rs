//! WAI-ARIA APG Conformance Matrix — Nhóm Navigation, Selection & Filtering:
//! `Tabs`, `Listbox`, `Dropdown`, `Combobox`, `CommandPalette`.

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, PointerButton,
    SelectionMode, TimerId, Timestamp,
};
use uicraft_primitives::{
    Combobox, ComboboxItem, CommandItem, CommandPalette, Dropdown, DropdownItem, Listbox,
    ListboxItem, Tabs, TabsActivationMode,
};

fn key_down(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

fn key_up(key: Key) -> InputEvent {
    InputEvent::KeyUp { key }
}

fn click(target: NodeId) -> [InputEvent; 2] {
    [
        InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(target),
        },
        InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(target),
        },
    ]
}

#[test]
fn apg_tabs_manual_vs_automatic_with_home_end() {
    // Automatic mode: Arrow/Home/End đổi cả focus lẫn selection ngay lập tức.
    let mut auto = Tabs::horizontal(
        [NodeId(1), NodeId(2), NodeId(3)],
        TabsActivationMode::Automatic,
    );
    auto.handle_event(&key_down(Key::End));
    assert_eq!(auto.focused(), Some(NodeId(3)));
    assert_eq!(auto.selected(), Some(NodeId(3)));

    auto.handle_event(&key_down(Key::Home));
    assert_eq!(auto.focused(), Some(NodeId(1)));
    assert_eq!(auto.selected(), Some(NodeId(1)));

    // Manual mode: Arrow/End chỉ dời focus, Space/Enter mới chọn!
    let mut man = Tabs::horizontal(
        [NodeId(1), NodeId(2), NodeId(3)],
        TabsActivationMode::Manual,
    );
    man.handle_event(&key_down(Key::End));
    assert_eq!(man.focused(), Some(NodeId(3)));
    assert_eq!(man.selected(), Some(NodeId(1)));

    man.handle_event(&key_down(Key::Space));
    man.handle_event(&key_up(Key::Space));
    assert_eq!(man.selected(), Some(NodeId(3)));
}

#[test]
fn apg_listbox_home_end_typeahead_and_multi_select() {
    let mut lb = Listbox::new(
        vec![
            ListboxItem {
                id: NodeId(1),
                label: "Alpha".into(),
                disabled: false,
            },
            ListboxItem {
                id: NodeId(2),
                label: "Beta (disabled)".into(),
                disabled: true,
            },
            ListboxItem {
                id: NodeId(3),
                label: "Gamma".into(),
                disabled: false,
            },
            ListboxItem {
                id: NodeId(4),
                label: "Delta".into(),
                disabled: false,
            },
        ],
        SelectionMode::Multiple,
        TimerId(1),
    );

    // Home / End bỏ qua item disabled.
    lb.handle_event(&key_down(Key::End), Timestamp(10));
    assert_eq!(lb.focused(), Some(NodeId(4)));
    lb.handle_event(&key_down(Key::Home), Timestamp(20));
    assert_eq!(lb.focused(), Some(NodeId(1)));

    // Typeahead "g" nhảy tới "Gamma", rồi Space chọn Gamma, rồi ArrowDown + Space chọn thêm Delta.
    lb.handle_event(&key_down(Key::Character("g".into())), Timestamp(30));
    assert_eq!(lb.focused(), Some(NodeId(3)));
    lb.handle_event(&key_down(Key::Space), Timestamp(40));
    lb.handle_event(&key_up(Key::Space), Timestamp(50));
    assert!(lb.is_selected(NodeId(3)));

    lb.handle_event(&key_down(Key::ArrowDown), Timestamp(60));
    lb.handle_event(&key_down(Key::Space), Timestamp(70));
    lb.handle_event(&key_up(Key::Space), Timestamp(80));
    assert!(lb.is_selected(NodeId(3)));
    assert!(lb.is_selected(NodeId(4)));

    // TimerFired xóa sạch query typeahead.
    lb.handle_event(&InputEvent::TimerFired(TimerId(1)), Timestamp(600));
    assert_eq!(lb.typeahead_query(), "");
}

#[test]
fn apg_dropdown_menu_keyboard_opening_and_dismiss_rules() {
    let mut dd = Dropdown::new(
        NodeId(10),
        NodeId(11),
        vec![
            DropdownItem {
                id: NodeId(1),
                label: "Copy".into(),
                disabled: false,
            },
            DropdownItem {
                id: NodeId(2),
                label: "Cut".into(),
                disabled: true,
            },
            DropdownItem {
                id: NodeId(3),
                label: "Paste".into(),
                disabled: false,
            },
        ],
        TimerId(2),
    );

    // Click trigger để focus + mở menu.
    for ev in click(NodeId(10)) {
        dd.handle_event(&ev, Timestamp(10));
    }
    assert!(dd.is_open());
    assert!(dd.is_item_focused(NodeId(1)));

    // Escape đóng menu và trả focus về trigger (APG Menu Button).
    let esc = dd.handle_event(&key_down(Key::Escape), Timestamp(20));
    assert!(!dd.is_open());
    assert!(esc.contains(&Effect::SetFocus(NodeId(10))));

    // ArrowUp trên trigger mở menu ở item hợp lệ CUỐI CÙNG (Paste).
    dd.handle_event(&key_down(Key::ArrowUp), Timestamp(30));
    assert!(dd.is_open());
    assert!(dd.is_item_focused(NodeId(3)));

    // Outside click đóng menu nhưng KHÔNG gọi SetFocus cướp focus của vùng click ngoài!
    let out = dd.handle_event(
        &InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        },
        Timestamp(40),
    );
    assert!(!dd.is_open());
    assert!(!out.contains(&Effect::SetFocus(NodeId(10))));
}

#[test]
fn apg_combobox_and_command_palette_filtering_and_escape() {
    // 1. Combobox APG
    let mut cb = Combobox::new(
        NodeId(20),
        NodeId(21),
        vec![
            ComboboxItem {
                id: NodeId(1),
                label: "Rust".into(),
                disabled: false,
            },
            ComboboxItem {
                id: NodeId(2),
                label: "Ruby".into(),
                disabled: true,
            },
            ComboboxItem {
                id: NodeId(3),
                label: "Racket".into(),
                disabled: false,
            },
        ],
    );
    cb.handle_event(&click(NodeId(20))[0]);
    cb.handle_event(&key_down(Key::Character("r".into())));
    assert!(cb.is_open());
    assert_eq!(cb.filtered_items().len(), 3);

    // ArrowDown từ Rust -> bỏ qua Ruby (disabled) -> tới Racket!
    cb.handle_event(&key_down(Key::ArrowDown));
    assert_eq!(cb.highlighted(), Some(NodeId(3)));

    // Enter chọn Racket và đóng popup.
    cb.handle_event(&key_down(Key::Enter));
    assert_eq!(cb.selected(), Some(NodeId(3)));
    assert!(!cb.is_open());

    // 2. CommandPalette APG (macOS Cmd+K mở, gõ keyword, Escape trả focus về trigger cũ)
    let mut cmd = CommandPalette::new(
        NodeId(30),
        NodeId(31),
        vec![
            CommandItem {
                id: NodeId(101),
                label: "Open Settings".into(),
                keywords: vec!["preferences".into()],
                group: None,
                disabled: false,
            },
            CommandItem {
                id: NodeId(102),
                label: "Toggle Theme".into(),
                keywords: vec!["dark".into()],
                group: None,
                disabled: false,
            },
        ],
        PlatformProfile::MacOs,
        TimerId(3),
    );

    let meta_k = InputEvent::KeyDown {
        key: Key::Character("k".into()),
        repeat: false,
        modifiers: Modifiers {
            meta: true,
            ..Default::default()
        },
    };
    cmd.handle_event(&meta_k, Timestamp(10), Some(NodeId(500)));
    assert!(cmd.is_open());

    // Tìm theo keyword "dark" -> chỉ còn "Toggle Theme"
    for ch in ["d", "a", "r", "k"] {
        cmd.handle_event(&key_down(Key::Character(ch.into())), Timestamp(20), None);
    }
    assert_eq!(cmd.filtered_commands().len(), 1);
    assert_eq!(cmd.highlighted(), Some(NodeId(102)));

    // Escape đóng palette và khôi phục focus về NodeId(500).
    let esc = cmd.handle_event(&key_down(Key::Escape), Timestamp(30), None);
    assert!(!cmd.is_open());
    assert!(esc.contains(&Effect::SetFocus(NodeId(500))));
}
