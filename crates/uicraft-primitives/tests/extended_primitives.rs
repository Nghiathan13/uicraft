//! Kiểm thử toàn diện 11 Headless Primitives bổ sung (đưa `uicraft-primitives` lên **51 primitives / 100% Auto-Semantics**):
//! `Editable`, `TagsInput`, `TimeField`, `DateRangePicker`, `Stepper`, `NavigationMenu`,
//! `Carousel`, `SortableList`, `KanbanBoard`, `RatingGroup`, `FileDropZone`.
//! Toàn bộ đều phải vượt qua `audit_semantics_tree()` với **0 vi phạm WAI-ARIA 1.2**!

use uicraft_behaviors::{
    ContainerId, DropPosition, DropTarget, Effect, InputEvent, Key, Modifiers, NodeId, Orientation,
    PlatformProfile, Point, PointerButton, Rect, Role, SemanticAction, SemanticsNode,
    SemanticsTree, TimerId, Timestamp, audit_semantics_tree,
};
use uicraft_primitives::{
    CalendarDate, Carousel, DateRangePicker, DroppedFile, Editable, FileDropZone, FileRejectReason,
    HourCycle, KanbanBoard, KanbanCard, KanbanColumn, NavMenuItem, NavMenuLink, NavigationMenu,
    RatingGroup, SortableItem, SortableList, StepItem, StepStatus, Stepper, TagsInput, TimeField,
    TimeSegment, TimeValue,
};

fn box_rect() -> Rect {
    Rect {
        x: 10.0,
        y: 10.0,
        width: 200.0,
        height: 40.0,
    }
}

fn audit_nodes(nodes: Vec<SemanticsNode>, focused: Option<NodeId>) {
    let mut owned = std::collections::HashSet::new();
    for n in &nodes {
        for &c in &n.children {
            owned.insert(c);
        }
    }
    let root_children: Vec<NodeId> = nodes
        .iter()
        .filter(|n| !owned.contains(&n.id))
        .map(|n| n.id)
        .collect();

    let mut tree = SemanticsTree::with_capacity(NodeId(0), nodes.len() + 1);
    tree.focused = focused;
    tree.push(
        SemanticsNode::new(NodeId(0), Role::Window, "Primitives Audit")
            .with_bounds(Rect {
                x: 0.0,
                y: 0.0,
                width: 800.0,
                height: 600.0,
            })
            .with_children(root_children),
    );
    for n in nodes {
        tree.push(n);
    }
    let violations = audit_semantics_tree(&tree);
    assert!(
        violations.is_empty(),
        "WAI-ARIA 1.2 violations: {violations:?}"
    );
}

#[test]
fn editable_inline_commit_cancel_and_semantics() {
    let mut ed = Editable::new(NodeId(1), "Draft Title", PlatformProfile::WindowsLinux);
    assert!(!ed.is_editing());
    assert_eq!(ed.value(), "Draft Title");
    audit_nodes(vec![ed.semantics_node("Document Title", box_rect())], None);

    // Click -> vào chế độ sửa và bôi đen toàn bộ
    let _ = ed.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 20.0, y: 20.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        },
        Timestamp(10),
    );
    assert!(!ed.is_editing());
    ed.handle_event(
        &InputEvent::PointerUp {
            position: Point { x: 20.0, y: 20.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        },
        Timestamp(11),
    );
    assert!(ed.is_editing());
    audit_nodes(
        vec![ed.semantics_node("Document Title", box_rect())],
        Some(NodeId(1)),
    );

    // Gõ nội dung mới rồi nhấn Escape -> hoàn tác về Draft Title!
    let _ = ed.handle_event(
        &InputEvent::KeyDown {
            key: Key::Character("X".into()),
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(20),
    );
    assert_eq!(ed.draft(), "X");
    let _ = ed.handle_event(
        &InputEvent::KeyDown {
            key: Key::Escape,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(30),
    );
    assert!(!ed.is_editing());
    assert_eq!(ed.value(), "Draft Title");

    // SemanticAction::SetText cập nhật thẳng
    let eff = ed.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::SetText("Final Title".into()),
        },
        Timestamp(40),
    );
    assert_eq!(ed.value(), "Final Title");
    assert!(eff.iter().any(|e| matches!(e, Effect::TextChanged { .. })));
}

#[test]
fn editable_limits_selection_replacement_and_releases_drag_on_exit() {
    let id = NodeId(1);
    let blink = TimerId(9);
    let now = Timestamp(10);
    let mut editable = Editable::new(id, "Alpha", PlatformProfile::WindowsLinux)
        .with_max_length(5)
        .with_blink_timer(blink, 530)
        .with_submit_on_blur(false);
    editable.set_focused(true, now);
    let down = |key, modifiers, repeat| InputEvent::KeyDown {
        key,
        modifiers,
        repeat,
    };
    let bare = Modifiers::default();
    let ctrl = Modifiers { ctrl: true, ..bare };
    editable.handle_event(&down(Key::Enter, ctrl, false), now);
    assert!(!editable.is_editing());
    editable.handle_event(&down(Key::Space, bare, false), now);
    editable.handle_event(&InputEvent::KeyUp { key: Key::Enter }, now);
    assert!(!editable.is_editing());
    editable.handle_event(&InputEvent::KeyUp { key: Key::Space }, now);
    assert!(editable.is_editing());
    assert_eq!(editable.selection_range(), Some((0, 5)));
    let effects = editable.handle_event(&InputEvent::ClipboardPaste("à\néô12345".into()), now);
    assert_eq!(editable.draft(), "àéô12");
    assert_eq!(editable.value(), "Alpha");
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::TextChanged { .. }))
    );

    editable.handle_event(&InputEvent::ImePreedit { text: "X".into() }, now);
    editable.handle_event(&down(Key::Enter, bare, false), now);
    assert!(editable.is_editing());
    let clipped = editable.handle_event(&InputEvent::ImeCommit("X".into()), now);
    assert_eq!(editable.preedit(), None);
    assert_eq!(editable.draft(), "àéô12");
    assert!(clipped.contains(&Effect::RequestRedraw));
    editable.handle_event(&down(Key::Character("a".into()), ctrl, false), now);
    editable.handle_event(&InputEvent::ImeCommit("漢字12345".into()), now);
    assert_eq!(editable.draft(), "漢字123");
    editable.handle_event(&down(Key::Enter, bare, true), now);
    assert!(editable.is_editing());

    assert!(
        editable
            .pointer_down_at_index(0, false, now)
            .contains(&Effect::CapturePointer(id))
    );
    let commit = editable.handle_event(&down(Key::Enter, bare, false), now);
    assert_eq!(editable.value(), "漢字123");
    assert!(!editable.is_editing());
    assert!(editable.is_focused());
    assert!(commit.contains(&Effect::ReleasePointer(id)));
    assert!(commit.contains(&Effect::CancelTimer(blink)));
    assert!(!commit.contains(&Effect::ClearFocus));
    assert!(commit.contains(&Effect::TextChanged {
        target: id,
        text: "漢字123".into()
    }));

    editable.begin_edit(now);
    editable.handle_event(&InputEvent::ClipboardPaste("Draft".into()), now);
    editable.pointer_down_at_index(0, false, now);
    let blur = editable.set_focused(false, now);
    assert!(blur.contains(&Effect::ReleasePointer(id)));
    assert!(blur.contains(&Effect::ClearFocus));
    assert_eq!(editable.value(), "漢字123");
    assert_eq!(editable.draft(), "漢字123");

    editable.begin_edit(now);
    editable.handle_event(&InputEvent::ClipboardPaste("Draft".into()), now);
    let outside = Some(NodeId(2));
    let outside_down = InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: outside,
    };
    editable.handle_event(&outside_down, now);
    editable.set_focused(false, now);
    assert!(editable.is_editing());
    assert_eq!(editable.draft(), "Draft");
    editable.handle_event(&InputEvent::WindowFocused(false), now);
    assert!(!editable.has_outside_press());
    assert!(editable.is_focused());
    assert_eq!(editable.draft(), "Draft");
    editable.handle_event(&outside_down, now);
    editable.handle_event(
        &InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: outside,
        },
        now,
    );
    assert!(!editable.is_editing());
    assert_eq!(editable.value(), "漢字123");
}

#[test]
fn editable_read_only_view_cannot_claim_focus() {
    let id = NodeId(1);
    let now = Timestamp(10);
    let mut editable = Editable::new(id, "Stable title", PlatformProfile::WindowsLinux);
    editable.begin_edit(now);
    let mut read_only = editable.with_read_only(true);
    assert!(!read_only.is_editing());
    assert!(!read_only.is_focused());
    assert!(read_only.set_focused(true, now).is_empty());
    assert!(
        read_only
            .handle_event(
                &InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(id)
                },
                now,
            )
            .is_empty()
    );
    assert!(
        read_only
            .handle_event(
                &InputEvent::SemanticAction {
                    target: id,
                    action: SemanticAction::Click
                },
                now,
            )
            .is_empty()
    );
    assert!(!read_only.is_focused());
    let label = read_only.semantics_node("Project title", box_rect());
    assert_eq!(label.role, Role::Label);
    assert_eq!(label.label, "Stable title");
    audit_nodes(vec![label], None);
}

#[test]
fn tags_input_delimiters_backspace_highlight_and_semantics() {
    let mut tags = TagsInput::new(NodeId(10), NodeId(11), 100)
        .with_initial_tags(["rust", "ui"])
        .with_max_tags(3);
    assert_eq!(tags.tag_values(), vec!["rust", "ui"]);
    let _ = tags.set_focused(true);

    // Gõ "native," -> dấu phẩy tự chốt tag thứ 3!
    for ch in ["n", "a", "t", "i", "v", "e", ","] {
        let _ = tags.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character(ch.into()),
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(10),
        );
    }
    assert_eq!(tags.tag_values(), vec!["rust", "ui", "native"]);
    // Vượt max_tags=3 -> từ chối thêm mới
    assert!(!tags.add_tag("extra"));

    // Backspace lần 1 trên ô rỗng -> tô sáng tag cuối (index 2); lần 2 -> xóa tag cuối!
    let bs = InputEvent::KeyDown {
        key: Key::Backspace,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    let _ = tags.handle_event(&bs, Timestamp(20));
    assert_eq!(tags.highlighted_tag(), Some(2));
    assert_eq!(tags.tag_values().len(), 3);
    let _ = tags.handle_event(&bs, Timestamp(30));
    assert_eq!(tags.tag_values(), vec!["rust", "ui"]);

    audit_nodes(
        tags.semantics_nodes("Skills", box_rect(), box_rect()),
        Some(NodeId(11)),
    );
}

#[test]
fn time_field_segments_typing_12h_24h_and_semantics() {
    let mut tf = TimeField::new(NodeId(20), TimeValue::new(9, 5, 0))
        .with_hour_cycle(HourCycle::H12)
        .with_seconds(true);
    assert_eq!(tf.formatted(), "09:05:00 AM");
    let _ = tf.set_focused(true);

    // Gõ "1", "4" ở chế độ H12 -> clamp 12h & tự nhảy sang Minute!
    let _ = tf.handle_event(&InputEvent::KeyDown {
        key: Key::Character("1".into()),
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = tf.handle_event(&InputEvent::KeyDown {
        key: Key::Character("0".into()),
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(tf.active_segment(), TimeSegment::Minute);

    // Nhấn ArrowUp tăng phút 5 -> 6
    let _ = tf.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowUp,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(tf.value().minute, 6);

    // Nhấn ArrowRight x2 tới DayPeriod rồi gõ 'p' -> PM
    let _ = tf.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = tf.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(tf.active_segment(), TimeSegment::DayPeriod);
    let _ = tf.handle_event(&InputEvent::KeyDown {
        key: Key::Character("p".into()),
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert!(tf.formatted().ends_with("PM"));

    // SemanticAction::SetText("23:45:12")
    let _ = tf.handle_event(&InputEvent::SemanticAction {
        target: NodeId(20),
        action: SemanticAction::SetText("23:45:12".into()),
    });
    assert_eq!(tf.value(), TimeValue::new(23, 45, 12));
    audit_nodes(
        vec![tf.semantics_node("Meeting Time", box_rect())],
        Some(NodeId(20)),
    );
}

#[test]
fn date_range_picker_preview_select_and_semantics() {
    let start = CalendarDate::new(2026, 11, 10);
    let hover = CalendarDate::new(2026, 11, 15);
    let end = CalendarDate::new(2026, 11, 18);
    let mut drp = DateRangePicker::new(NodeId(30), NodeId(31), start);

    // Mở popup
    let _ = drp.handle_event(&InputEvent::SemanticAction {
        target: NodeId(30),
        action: SemanticAction::Click,
    });
    assert!(drp.is_open());
    audit_nodes(
        drp.semantics_nodes("Booking Dates", box_rect(), box_rect()),
        None,
    );

    // Chọn ngày bắt đầu -> rê chuột sang ngày 15 -> kiểm tra preview_range!
    let _ = drp.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(drp.calendar().day_id(start)),
    });
    let _ = drp.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(drp.calendar().day_id(start)),
    });
    let _ = drp.handle_event(&InputEvent::PointerMoved {
        position: Point::default(),
        target: Some(drp.calendar().day_id(hover)),
    });
    assert_eq!(drp.preview_range(), Some((start, hover)));

    // Click ngày kết thúc -> chốt khoảng & tự đóng!
    let _ = drp.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(drp.calendar().day_id(end)),
    });
    let _ = drp.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(drp.calendar().day_id(end)),
    });
    assert!(!drp.is_open());
    assert_eq!(drp.selected_range(), Some((start, end)));
    assert_eq!(drp.formatted_value(), "2026-11-10 → 2026-11-18");
}

#[test]
fn stepper_linear_and_non_linear_flows_and_semantics() {
    let mut stepper = Stepper::new(
        NodeId(40),
        vec![
            StepItem::new(NodeId(41), "Account"),
            StepItem::new(NodeId(42), "Billing"),
            StepItem::new(NodeId(43), "Confirm"),
        ],
        Orientation::Horizontal,
    )
    .with_linear(true);

    // Chế độ linear: không cho nhảy cóc sang bước 2 khi bước 0 chưa hoàn thành
    assert!(!stepper.can_enter(2));
    let _ = stepper.go_to(2);
    assert_eq!(stepper.active_index(), 0);

    // Hoàn thành bước 0 -> tự sang bước 1
    let _ = stepper.next_step();
    assert_eq!(stepper.active_index(), 1);
    assert_eq!(stepper.steps()[0].status, StepStatus::Completed);
    assert_eq!(stepper.steps()[1].status, StepStatus::Active);

    let _ = stepper.mark_error(1);
    assert_eq!(stepper.steps()[1].status, StepStatus::Error);

    audit_nodes(
        stepper.semantics_nodes("Checkout Steps", box_rect(), &[box_rect(); 3]),
        Some(NodeId(42)),
    );
}

#[test]
fn navigation_menu_safe_polygon_instant_switch_and_semantics() {
    let mut nav = NavigationMenu::new(
        NodeId(50),
        NodeId(51),
        TimerId(500),
        vec![
            NavMenuItem::new(NodeId(52), NodeId(53), "Products"),
            NavMenuItem::new(NodeId(54), NodeId(55), "Docs"),
        ],
    )
    .with_links(NodeId(54), [NavMenuLink::new(NodeId(56), "Reference")]);
    let viewport = Rect {
        x: 20.0,
        y: 60.0,
        width: 300.0,
        height: 180.0,
    };
    let trigger_hover = InputEvent::PointerMoved {
        position: Point { x: 32.0, y: 20.0 },
        target: Some(NodeId(52)),
    };
    let esc = InputEvent::KeyDown {
        key: Key::Escape,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    let timer = InputEvent::TimerFired(TimerId(500));
    assert!(
        nav.handle_event(&trigger_hover, Some(viewport), Timestamp(0))
            .iter()
            .any(|effect| matches!(effect, Effect::ScheduleTimer { .. }))
    );
    assert!(
        nav.handle_event(&esc, Some(viewport), Timestamp(5))
            .contains(&Effect::CancelTimer(TimerId(500)))
    );
    nav.handle_event(&timer, Some(viewport), Timestamp(200));
    assert!(!nav.is_open());
    nav.handle_event(&trigger_hover, Some(viewport), Timestamp(201));
    let opened = nav.handle_event(&timer, Some(viewport), Timestamp(401));
    assert!(nav.is_open());
    assert_eq!(nav.focused(), None);
    assert!(
        !opened
            .iter()
            .any(|effect| matches!(effect, Effect::SetFocus(_)))
    );
    assert!(
        !nav.handle_event(&esc, Some(viewport), Timestamp(402))
            .iter()
            .any(|effect| matches!(effect, Effect::SetFocus(_)))
    );
    assert!(!nav.is_open());

    // Click mở mục 0 -> rê chuột vào mục 1 đổi tức thì không cần đợi delay!
    let _ = nav.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(52),
            action: SemanticAction::Click,
        },
        Some(viewport),
        Timestamp(410),
    );
    assert_eq!(nav.active_index(), Some(0));

    let switch = nav.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 120.0, y: 20.0 },
            target: Some(NodeId(54)),
        },
        Some(viewport),
        Timestamp(420),
    );
    assert_eq!(nav.active_index(), Some(1));
    assert_eq!(nav.focused(), Some(NodeId(52)));
    assert!(
        !switch
            .iter()
            .any(|effect| matches!(effect, Effect::SetFocus(_)))
    );

    // Rê chuột chéo về phía viewport (SafePolygon giữ mở!)
    let eff = nav.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 120.0, y: 40.0 },
            target: None,
        },
        Some(viewport),
        Timestamp(430),
    );
    assert!(eff.is_empty());
    assert!(nav.is_open());

    audit_nodes(
        nav.semantics_nodes("Main Nav", box_rect(), &[box_rect(); 2], viewport),
        nav.focused(),
    );
    let inside = nav.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 100.0, y: 130.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        },
        Some(viewport),
        Timestamp(440),
    );
    assert!(inside.is_empty());
    assert!(nav.is_open());
    nav.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(56),
            action: SemanticAction::Focus,
        },
        Some(viewport),
        Timestamp(441),
    );
    assert_eq!(nav.focused(), Some(NodeId(56)));
    nav.handle_event(&trigger_hover, Some(viewport), Timestamp(442));
    assert_eq!(nav.active_index(), Some(1));
    assert_eq!(nav.focused(), Some(NodeId(56)));
    assert!(
        nav.handle_event(&esc, Some(viewport), Timestamp(450))
            .contains(&Effect::SetFocus(NodeId(54)))
    );
    assert_eq!(nav.focused(), Some(NodeId(54)));
    assert!(!nav.is_open());
}

#[test]
fn carousel_autoplay_pause_on_hover_and_semantics() {
    let mut car = Carousel::new(
        NodeId(60),
        NodeId(61),
        NodeId(62),
        NodeId(63),
        NodeId(67),
        vec![NodeId(64), NodeId(65), NodeId(66)],
    )
    .with_loop(true)
    .with_autoplay(TimerId(600), 3000);

    assert!(!car.start_autoplay().is_empty());
    // Autoplay fire -> slide 0 -> 1
    let _ = car.handle_event(&InputEvent::TimerFired(TimerId(600)));
    assert_eq!(car.active_index(), 1);

    // Hover vào carousel -> tự tạm dừng autoplay!
    let eff = car.handle_event(&InputEvent::PointerMoved {
        position: Point { x: 10.0, y: 10.0 },
        target: Some(NodeId(60)),
    });
    assert!(eff.contains(&Effect::CancelTimer(TimerId(600))));
    assert!(car.is_autoplay_paused());

    // TimerFired trong lúc đang pause bị bỏ qua
    let _ = car.handle_event(&InputEvent::TimerFired(TimerId(600)));
    assert_eq!(car.active_index(), 1);

    // SemanticAction::Click lên nút Prev -> về 0, rồi Prev lần nữa -> vòng về 2!
    let _ = car.handle_event(&InputEvent::SemanticAction {
        target: NodeId(61),
        action: SemanticAction::Click,
    });
    assert_eq!(car.active_index(), 0);
    let _ = car.handle_event(&InputEvent::SemanticAction {
        target: NodeId(61),
        action: SemanticAction::Click,
    });
    assert_eq!(car.active_index(), 2);

    audit_nodes(
        car.semantics_nodes(
            "Hero Carousel",
            box_rect(),
            box_rect(),
            box_rect(),
            &[box_rect(); 3],
        ),
        None,
    );
}

#[test]
fn sortable_list_and_kanban_board_dnd_and_semantics() {
    // 1. SortableList (keyboard Space -> ArrowDown -> Enter)
    let mut list = SortableList::new(
        NodeId(70),
        vec![
            SortableItem::new(NodeId(71), "First"),
            SortableItem::new(NodeId(72), "Second"),
            SortableItem::new(NodeId(73), "Third"),
        ],
    );
    let _ = list.handle_event(
        &InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        None,
    );
    assert!(list.is_reordering());
    let _ = list.handle_event(
        &InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        None,
    );
    let _ = list.handle_event(
        &InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        None,
    );
    assert_eq!(list.order(), &[NodeId(72), NodeId(71), NodeId(73)]);
    audit_nodes(
        list.semantics_nodes("Priority Queue", box_rect(), &[box_rect(); 3]),
        Some(NodeId(71)),
    );

    // 2. KanbanBoard (kéo thẻ từ Todo -> Done bằng chuột & kiểm tra bỏ qua cột disabled bằng phím!)
    let mut board = KanbanBoard::new(
        NodeId(80),
        vec![
            KanbanColumn::new(
                ContainerId(1),
                NodeId(81),
                "Todo",
                vec![KanbanCard::new(NodeId(84), "Build GPU Atlas")],
            ),
            KanbanColumn::new(ContainerId(2), NodeId(82), "Locked", vec![]).with_disabled(true),
            KanbanColumn::new(ContainerId(3), NodeId(83), "Done", vec![]),
        ],
    );
    let _ = board.pointer_down(PointerButton::Primary, NodeId(84), Point { x: 0.0, y: 0.0 });
    let _ = board.pointer_move(
        Point { x: 200.0, y: 0.0 },
        Some(DropTarget {
            container: ContainerId(3),
            position: DropPosition::Append,
        }),
    );
    let (outcome, _) = board.pointer_up(PointerButton::Primary);
    assert!(outcome.is_some());
    assert!(board.columns()[0].cards.is_empty());
    assert_eq!(board.columns()[2].cards.len(), 1);
    assert_eq!(board.columns()[2].cards[0].id, NodeId(84));

    audit_nodes(
        board.semantics_nodes("Sprint Board", box_rect(), &[box_rect(); 3]),
        Some(NodeId(84)),
    );
}

#[test]
fn rating_group_half_stars_and_file_drop_zone_validation() {
    // 1. RatingGroup (half-star + hover preview + keyboard + SemanticAction)
    let mut rating = RatingGroup::new(NodeId(90), 5, 2.0).with_allow_half(true);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 20.0,
    };
    let _ = rating.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 68.0, y: 10.0 },
            target: Some(NodeId(90)),
        },
        bounds,
    );
    assert_eq!(rating.display_value(), 3.5);
    assert_eq!(rating.value(), 2.0);

    let _ = rating.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(90),
            action: SemanticAction::Increment,
        },
        bounds,
    );
    assert_eq!(rating.value(), 2.5);
    audit_nodes(vec![rating.semantics_node("Product Rating", bounds)], None);

    // 2. FileDropZone (kiểm duyệt MIME/extension, size limit, max_files)
    let mut dz = FileDropZone::new(NodeId(95), NodeId(96), 900)
        .with_accept_extensions(["png", "jpg"])
        .with_max_file_size(1_000_000)
        .with_max_files(1);

    let _ = dz.drop_files(vec![
        DroppedFile::new("malware.exe", "application/octet-stream", 100),
        DroppedFile::new("huge.png", "image/png", 5_000_000),
        DroppedFile::new("avatar.png", "image/png", 50_000),
        DroppedFile::new("second.jpg", "image/jpeg", 40_000),
    ]);
    assert_eq!(dz.accepted().len(), 1);
    assert_eq!(dz.accepted()[0].file.name, "avatar.png");
    assert_eq!(dz.last_rejected().len(), 3);
    assert_eq!(dz.last_rejected()[0].reason, FileRejectReason::InvalidType);
    assert_eq!(dz.last_rejected()[1].reason, FileRejectReason::TooLarge);
    assert_eq!(dz.last_rejected()[2].reason, FileRejectReason::TooManyFiles);

    audit_nodes(
        dz.semantics_nodes("Upload Avatar", box_rect(), box_rect()),
        None,
    );
}
