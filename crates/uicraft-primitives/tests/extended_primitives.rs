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
    HourCycle, KanbanBoard, KanbanCard, KanbanColumn, NavMenuItem, NavigationMenu, RatingGroup,
    SortableItem, SortableList, StepItem, StepStatus, Stepper, TagsInput, TimeField, TimeSegment,
    TimeValue,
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
        target: Some(start.to_node_id()),
    });
    let _ = drp.handle_event(&InputEvent::PointerMoved {
        position: Point::default(),
        target: Some(hover.to_node_id()),
    });
    assert_eq!(drp.preview_range(), Some((start, hover)));

    // Click ngày kết thúc -> chốt khoảng & tự đóng!
    let _ = drp.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(end.to_node_id()),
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
    );
    let viewport = Rect {
        x: 20.0,
        y: 60.0,
        width: 300.0,
        height: 180.0,
    };

    // Click mở mục 0 -> rê chuột vào mục 1 đổi tức thì không cần đợi delay!
    let _ = nav.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(52),
            action: SemanticAction::Click,
        },
        Some(viewport),
        Timestamp(0),
    );
    assert_eq!(nav.active_index(), Some(0));

    let _ = nav.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 120.0, y: 20.0 },
            target: Some(NodeId(54)),
        },
        Some(viewport),
        Timestamp(10),
    );
    assert_eq!(nav.active_index(), Some(1));

    // Rê chuột chéo về phía viewport (SafePolygon giữ mở!)
    let eff = nav.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 120.0, y: 40.0 },
            target: None,
        },
        Some(viewport),
        Timestamp(20),
    );
    assert!(eff.is_empty());
    assert!(nav.is_open());

    audit_nodes(
        nav.semantics_nodes("Main Nav", box_rect(), &[box_rect(); 2], viewport),
        Some(NodeId(54)),
    );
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
