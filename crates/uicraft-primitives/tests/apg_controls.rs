//! WAI-ARIA APG Conformance Matrix — Nhóm Controls & Disclosure:
//! `Toolbar`, `Checkbox`, `Switch`, `RadioGroup`, `Collapsible`, `Accordion`.

use uicraft_behaviors::{
    CheckedState, Effect, FocusItem, InputEvent, Key, Modifiers, NodeId, Orientation, Point,
    PointerButton,
};
use uicraft_primitives::{
    Accordion, AccordionMode, AccordionSection, Checkbox, Collapsible, RadioGroup, Switch, Toolbar,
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

fn click_down(target: NodeId) -> InputEvent {
    InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(target),
    }
}

fn click_up(target: NodeId) -> InputEvent {
    InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(target),
    }
}

#[test]
fn apg_checkbox_uses_space_only_and_transitions_tri_state() {
    let mut cb = Checkbox::new(NodeId(1), CheckedState::Indeterminate);
    cb.set_focused(true);

    // WAI-ARIA APG Checkbox: Enter KHÔNG được đảo trạng thái checkbox (dành cho Submit Form).
    assert!(cb.handle_event(&key_down(Key::Enter)).is_empty());
    assert!(cb.handle_event(&key_up(Key::Enter)).is_empty());
    assert_eq!(cb.state(), CheckedState::Indeterminate);

    // Space đảo Indeterminate -> Checked -> Unchecked.
    cb.handle_event(&key_down(Key::Space));
    let up1 = cb.handle_event(&key_up(Key::Space));
    assert_eq!(cb.state(), CheckedState::Checked);
    assert!(up1.contains(&Effect::CheckedChanged {
        target: NodeId(1),
        state: CheckedState::Checked,
    }));

    cb.handle_event(&key_down(Key::Space));
    cb.handle_event(&key_up(Key::Space));
    assert_eq!(cb.state(), CheckedState::Unchecked);

    // Disabled checkbox bỏ qua mọi input.
    let mut dis = Checkbox::new(NodeId(2), CheckedState::Unchecked).with_disabled(true);
    dis.set_focused(true);
    assert!(dis.handle_event(&click_down(NodeId(2))).is_empty());
    assert!(dis.handle_event(&key_down(Key::Space)).is_empty());
    assert_eq!(dis.state(), CheckedState::Unchecked);
}

#[test]
fn apg_switch_activates_with_both_enter_and_space() {
    let mut sw = Switch::new(NodeId(10), false);
    sw.set_focused(true);

    // WAI-ARIA APG Switch: Cả Space lẫn Enter đều đảo trạng thái!
    sw.handle_event(&key_down(Key::Enter));
    let e1 = sw.handle_event(&key_up(Key::Enter));
    assert!(sw.is_on());
    assert!(e1.contains(&Effect::CheckedChanged {
        target: NodeId(10),
        state: CheckedState::Checked,
    }));

    sw.handle_event(&key_down(Key::Space));
    sw.handle_event(&key_up(Key::Space));
    assert!(!sw.is_on());
}

#[test]
fn apg_radio_group_roving_arrows_move_and_select_skipping_disabled() {
    let mut rg = RadioGroup::new(
        vec![
            FocusItem::enabled(NodeId(1)),
            FocusItem::disabled(NodeId(2)),
            FocusItem::enabled(NodeId(3)),
            FocusItem::enabled(NodeId(4)),
        ],
        Orientation::Horizontal,
        Some(NodeId(1)),
    );

    // Tab vào RadioGroup -> focus vào mục đang được chọn (NodeId 1) theo chuẩn APG.
    rg.handle_event(&key_down(Key::Tab));
    assert_eq!(rg.focused(), Some(NodeId(1)));

    // ArrowRight từ 1 -> bỏ qua 2 (disabled) -> nhảy & chọn ngay 3!
    let e = rg.handle_event(&key_down(Key::ArrowRight));
    assert_eq!(rg.focused(), Some(NodeId(3)));
    assert_eq!(rg.selected(), Some(NodeId(3)));
    assert!(e.contains(&Effect::SetFocus(NodeId(3))));
    assert!(e.contains(&Effect::SelectionChanged(vec![NodeId(3)])));

    // ArrowRight tiếp -> 4 -> ArrowRight nữa -> vòng về 1!
    rg.handle_event(&key_down(Key::ArrowRight));
    assert_eq!(rg.selected(), Some(NodeId(4)));
    rg.handle_event(&key_down(Key::ArrowRight));
    assert_eq!(rg.selected(), Some(NodeId(1)));

    // ArrowLeft từ 1 -> vòng về 4.
    rg.handle_event(&key_down(Key::ArrowLeft));
    assert_eq!(rg.selected(), Some(NodeId(4)));
}

#[test]
fn apg_toolbar_and_collapsible_and_accordion_keyboard_contracts() {
    // 1. Toolbar APG: Left/Right/Home/End roving + Space/Enter activation.
    let mut tb = Toolbar::horizontal([NodeId(1), NodeId(2), NodeId(3)]);
    tb.handle_event(&key_down(Key::End));
    assert_eq!(tb.focused(), Some(NodeId(3)));
    tb.handle_event(&key_down(Key::Home));
    assert_eq!(tb.focused(), Some(NodeId(1)));
    tb.handle_event(&key_down(Key::ArrowRight));
    tb.handle_event(&key_down(Key::Enter));
    let act = tb.handle_event(&key_up(Key::Enter));
    assert!(act.contains(&Effect::Activated(NodeId(2))));

    // 2. Collapsible APG: Enter / Space bật tắt, disabled không phản hồi.
    let mut col = Collapsible::new(NodeId(10), NodeId(11), false);
    col.set_focused(true);
    col.handle_event(&key_down(Key::Enter));
    col.handle_event(&key_up(Key::Enter));
    assert!(col.is_open());

    // 3. Accordion APG:
    // - Single { collapsible: false }: không thể đóng mục duy nhất đang mở.
    let sections = vec![
        AccordionSection {
            trigger_id: NodeId(20),
            content_id: NodeId(21),
            disabled: false,
        },
        AccordionSection {
            trigger_id: NodeId(22),
            content_id: NodeId(23),
            disabled: false,
        },
    ];
    let mut acc_locked = Accordion::new(
        sections.clone(),
        AccordionMode::Single { collapsible: false },
        &[NodeId(20)],
    );
    acc_locked.handle_event(&click_down(NodeId(20)));
    acc_locked.handle_event(&click_up(NodeId(20)));
    assert!(acc_locked.is_open(NodeId(20)));

    // Mở mục 22 -> tự đóng mục 20.
    acc_locked.handle_event(&click_down(NodeId(22)));
    acc_locked.handle_event(&click_up(NodeId(22)));
    assert!(!acc_locked.is_open(NodeId(20)));
    assert!(acc_locked.is_open(NodeId(22)));

    // - Multiple mode: mở đồng thời cả 2 mục & điều hướng ArrowDown/Home/End.
    let mut acc_multi = Accordion::new(sections, AccordionMode::Multiple, &[NodeId(20)]);
    acc_multi.handle_event(&key_down(Key::End));
    assert_eq!(acc_multi.focused(), Some(NodeId(22)));
    acc_multi.handle_event(&key_down(Key::Space));
    acc_multi.handle_event(&key_up(Key::Space));
    assert!(acc_multi.is_open(NodeId(20)));
    assert!(acc_multi.is_open(NodeId(22)));
}
