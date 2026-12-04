//! Cross-Layer Contract Test Suite: Non-ARIA Industry Spec Conformance (Phases 2–4).
//!
//! Kiểm chứng tổng hợp toàn bộ 10 nâng cấp chuẩn công nghiệp (W3C Pointer Events L3, Floating UI,
//! CSS Media Queries L5, CSS Color 4, Zag.js, React Aria, WCAG 2.2.1, Sonner, Vaul / Apple HIG,
//! VS Code / Linear `cmdk`) kèm kiểm định chặt chẽ WAI-ARIA 1.2 (`audit_semantics_tree() == 0`)
//! và bảo vệ mật mã trước AI Agent (`uicraft_agent::snapshot`).

use uicraft_agent::snapshot_tree;
use uicraft_behaviors::{
    ColorScheme, ContrastPreference, DragBehavior, Easing, Effect, FocusItem, HsvColor, InputEvent,
    Key, Modifiers, MotionPreference, NodeId, PlatformProfile, Point, PointerButton, PopupAlign,
    PopupOptions, PopupSide, Rect, Role, SemanticsNode, SemanticsTree, Size, Spring, SpringConfig,
    TimerId, Timestamp, Tween, UserPreferences, audit_semantics_tree, compute_popup_position,
};
use uicraft_primitives::{
    CalendarDate, ColorPicker, CommandItem, CommandPalette, DateRangePicker, OtpInput, Sheet,
    SheetSide, TagsInput, ToastQueue, fuzzy_score,
};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

fn wrap_and_audit(root_children: Vec<NodeId>, nodes: Vec<SemanticsNode>) -> SemanticsTree {
    let mut tree = SemanticsTree::new(NodeId(900_000));
    tree.push(
        SemanticsNode::new(NodeId(900_000), Role::Window, "Spec Conformance Harness")
            .with_bounds(rect(0.0, 0.0, 1280.0, 720.0))
            .with_children(root_children),
    );
    for node in nodes {
        tree.push(node);
    }
    let violations = audit_semantics_tree(&tree);
    assert!(
        violations.is_empty(),
        "WAI-ARIA 1.2 audit phải sạch 0 lỗi, phát hiện: {violations:#?}"
    );
    tree
}

#[test]
fn phase2_core_behaviors_pointer_floating_ui_and_reduced_motion() {
    // 1. W3C Pointer Events L3 / React Aria useMove: hysteresis + Escape cancel.
    let mut drag = DragBehavior::new().with_threshold(6.0);
    let down = drag.pointer_down(
        PointerButton::Primary,
        NodeId(1),
        Point { x: 100.0, y: 100.0 },
    );
    assert!(down.contains(&Effect::CapturePointer(NodeId(1))));
    assert!(drag.is_pending());
    assert!(!drag.is_dragging());
    assert!(drag.pointer_move(Point { x: 104.0, y: 103.0 }).is_none()); // dist = 5 < 6

    let delta = drag
        .pointer_move(Point { x: 106.0, y: 100.0 })
        .expect("vượt ngưỡng 6px phải bắt đầu kéo");
    assert!(drag.is_dragging());
    assert_eq!((delta.dx, delta.dy), (6.0, 0.0));

    let esc = drag.handle_key_down(&Key::Escape);
    assert!(esc.contains(&Effect::ReleasePointer(NodeId(1))));
    assert!(drag.is_cancelled());
    assert!(!drag.is_dragging());

    // 2. Floating UI flip + shift + arrow_offset clamping.
    let pos = compute_popup_position(
        rect(870.0, 540.0, 20.0, 32.0),
        Size {
            width: 240.0,
            height: 180.0,
        },
        Size {
            width: 900.0,
            height: 600.0,
        },
        PopupOptions::default()
            .with_side(PopupSide::Bottom)
            .with_align(PopupAlign::Start)
            .with_arrow_padding(14.0),
    );
    assert_eq!(pos.side, PopupSide::Top);
    assert_eq!(pos.rect.x, 648.0); // 900 - 12 - 240
    assert_eq!(pos.arrow_offset, Some(226.0)); // clamped to 240 - 14 = 226

    // 3. W3C CSS Media Queries L5 / WCAG 2.3.3: prefers-reduced-motion snaps Tween & Spring.
    let reduced = UserPreferences::new(
        ColorScheme::Dark,
        ContrastPreference::More,
        MotionPreference::Reduce,
    );
    let mut tw = Tween::new_with_prefs(0.0, 1.0, Timestamp(0), 300, Easing::EaseOut, reduced);
    assert!(tw.is_finished(Timestamp(0)));
    assert_eq!(tw.value(Timestamp(0)), 1.0);
    tw.retarget_with_prefs(0.25, Timestamp(16), 300, reduced);
    assert!(tw.is_finished(Timestamp(16)));
    assert_eq!(tw.value(Timestamp(16)), 0.25);

    let mut sp = Spring::new(0.0, SpringConfig::bouncy(), Timestamp(0));
    sp.set_target_with_prefs(1.0, Timestamp(16), reduced);
    assert!(sp.is_settled());
    assert_eq!(sp.value(), 1.0);
    assert_eq!(sp.velocity(), 0.0);
}

#[test]
fn phase3_form_primitives_and_agent_secret_redaction_conformance() {
    let b = rect(10.0, 10.0, 240.0, 40.0);

    // 1. OtpInput mask + Role::PasswordInput + .with_secret() -> uicraft-agent REDACTS 100%!
    let mut pin = OtpInput::new(
        NodeId(10),
        vec![NodeId(11), NodeId(12), NodeId(13), NodeId(14)],
        true,
    )
    .with_mask(true);
    pin.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(11)),
    });
    let otp_eff = pin.handle_event(&InputEvent::ClipboardPaste("8429".into()));
    assert!(otp_eff.contains(&Effect::Activated(NodeId(10))));
    assert_eq!(pin.code(), "8429");
    assert_eq!(pin.display_slot(0), Some('•'));

    let otp_tree = wrap_and_audit(vec![NodeId(10)], pin.semantics_nodes("Security PIN", |_| b));
    let agent_snap = snapshot_tree(&otp_tree);
    let snap_json = serde_json::to_string(&agent_snap).unwrap();
    for secret_digit in ["\"8\"", "\"4\"", "\"2\"", "\"9\""] {
        assert!(
            !snap_json.contains(secret_digit),
            "Masked OTP digit {secret_digit} MUST NOT leak into AI Agent snapshot: {snap_json}"
        );
    }
    assert!(snap_json.contains("[redacted]"));

    // 2. TagsInput multi-tag ClipboardPaste + WAI-ARIA audit.
    let mut tags = TagsInput::new(NodeId(20), NodeId(21), 200).with_max_tags(3);
    tags.set_focused(true);
    tags.handle_event(
        &InputEvent::ClipboardPaste("rust, ui; RUST\nwgpu, overflow".into()),
        Timestamp(10),
    );
    assert_eq!(tags.tag_values(), vec!["rust", "ui", "wgpu"]);
    wrap_and_audit(vec![NodeId(20)], tags.semantics_nodes("Skills", b, b));

    // 3. HsvColor CSS Color 4 HSL & ColorPicker #hex ClipboardPaste + WAI-ARIA audit.
    let mut cp = ColorPicker::new(
        NodeId(30),
        NodeId(31),
        NodeId(32),
        HsvColor::from_hsl(210.0, 0.8, 0.5, 1.0),
    );
    cp.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 20.0, y: 20.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(30)),
        },
        b,
        b,
        b,
    );
    cp.handle_event(&InputEvent::ClipboardPaste("#10B981".into()), b, b, b);
    assert_eq!(cp.hex(), "#10B981");
    let (h, s, l) = cp.hsl();
    assert!((h - 160.0).abs() < 2.0 && s > 0.7 && l > 0.3 && l < 0.5);
    wrap_and_audit(
        vec![NodeId(33)],
        cp.semantics_nodes(NodeId(33), "Accent Color", |_| b),
    );

    // 4. DateRangePicker min/max bounds + preset + WAI-ARIA audit.
    let min = CalendarDate::new(2026, 6, 10);
    let max = CalendarDate::new(2026, 6, 20);
    let mut drp = DateRangePicker::new(NodeId(40), NodeId(41), CalendarDate::new(2026, 6, 15))
        .with_min_date(min)
        .with_max_date(max);
    drp.open();
    assert!(
        drp.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(drp.calendar().day_id(CalendarDate::new(2026, 6, 1))),
        })
        .is_empty()
    );
    drp.apply_preset(
        CalendarDate::new(2026, 6, 1),
        CalendarDate::new(2026, 6, 30),
    );
    assert_eq!(drp.selected_range(), Some((min, max)));
    assert!(!drp.is_open());
    wrap_and_audit(vec![NodeId(40)], drp.semantics_nodes("Report Range", b, b));
}

#[test]
fn phase4_overlays_and_productivity_spec_conformance() {
    let b = rect(0.0, 0.0, 320.0, 240.0);

    // 1. ToastQueue auto hover-pause/resume (WCAG 2.2.1 / Sonner) + WAI-ARIA Alert audit.
    let mut toasts = ToastQueue::new(3);
    toasts.push(NodeId(50), TimerId(50), "Deployed v1.0", 5000, Timestamp(0));
    let pause_eff = toasts.handle_event_at(
        &InputEvent::PointerMoved {
            position: Point { x: 10.0, y: 10.0 },
            target: Some(NodeId(50)),
        },
        Timestamp(2000),
    );
    assert!(toasts.is_paused());
    assert!(pause_eff.contains(&Effect::CancelTimer(TimerId(50))));
    assert_eq!(toasts.items()[0].remaining_ms, 3000);

    let resume_eff = toasts.handle_event_at(
        &InputEvent::PointerMoved {
            position: Point { x: 900.0, y: 900.0 },
            target: None,
        },
        Timestamp(9000),
    );
    assert!(!toasts.is_paused());
    assert!(resume_eff.contains(&Effect::ScheduleTimer {
        id: TimerId(50),
        delay_ms: 3000,
    }));
    wrap_and_audit(vec![NodeId(50)], toasts.semantics_nodes(|_| b));

    // 2. Sheet 4-edge swipe-to-dismiss (Vaul / Apple HIG) + backdrop + WAI-ARIA Dialog audit.
    for (side, drag_delta) in [
        (SheetSide::Left, Point { x: -140.0, y: 0.0 }),
        (SheetSide::Right, Point { x: 140.0, y: 0.0 }),
        (SheetSide::Top, Point { x: 0.0, y: -120.0 }),
        (SheetSide::Bottom, Point { x: 0.0, y: 120.0 }),
    ] {
        let mut sheet = Sheet::new(
            NodeId(60),
            side,
            [FocusItem {
                id: NodeId(61),
                disabled: false,
            }],
        )
        .with_backdrop(NodeId(62))
        .with_swipe_threshold(0.35);

        sheet.open(Some(NodeId(59)), Timestamp(0));
        let sem = sheet.semantics_node("Inspector", b, [NodeId(61)]).unwrap();
        wrap_and_audit(
            vec![NodeId(60)],
            vec![sem, SemanticsNode::new(NodeId(61), Role::Button, "Done")],
        );

        let start = Point { x: 160.0, y: 120.0 };
        let end = Point {
            x: start.x + drag_delta.x,
            y: start.y + drag_delta.y,
        };
        sheet.handle_event(
            &InputEvent::PointerDown {
                position: start,
                button: PointerButton::Primary,
                target: Some(NodeId(60)),
            },
            Timestamp(10),
            b,
        );
        sheet.handle_event(
            &InputEvent::PointerMoved {
                position: end,
                target: Some(NodeId(60)),
            },
            Timestamp(20),
            b,
        );
        assert!(sheet.is_swiping());
        let up_eff = sheet.handle_event(
            &InputEvent::PointerUp {
                position: end,
                button: PointerButton::Primary,
                target: Some(NodeId(60)),
            },
            Timestamp(30),
            b,
        );
        assert!(
            !sheet.is_open(),
            "SheetSide::{side:?} phải đóng khi vượt ngưỡng swipe"
        );
        assert!(up_eff.contains(&Effect::SetFocus(NodeId(59))));
    }

    // 3. CommandPalette fuzzy subsequence scoring, groups, recent boost + WAI-ARIA audit.
    assert!(
        fuzzy_score("of", "Open File").unwrap() > fuzzy_score("of", "Configure Format").unwrap()
    );
    let mut palette = CommandPalette::new(
        NodeId(70),
        NodeId(71),
        vec![
            CommandItem::new(NodeId(72), "Configure Format").with_group("Settings"),
            CommandItem::new(NodeId(73), "Open File").with_group("File"),
            CommandItem::new(NodeId(74), "Open Folder").with_group("File"),
        ],
        PlatformProfile::WindowsLinux,
        TimerId(70),
    );
    palette.open(Some(NodeId(79)));
    for ch in ["o", "f"] {
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character(ch.into()),
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(10),
            None,
        );
    }
    assert_eq!(palette.filtered_commands()[0].id, NodeId(73));
    palette.record_recent(NodeId(74));
    assert_eq!(palette.filtered_commands()[0].id, NodeId(74));
    assert_eq!(palette.grouped_commands()[0].0, Some("File"));
    wrap_and_audit(
        vec![NodeId(70)],
        palette.semantics_nodes(NodeId(75), "Command Palette", |_| b),
    );
}
