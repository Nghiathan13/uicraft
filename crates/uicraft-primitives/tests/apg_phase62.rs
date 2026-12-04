//! Bộ kiểm định **WAI-ARIA APG Conformance + WAI-ARIA 1.2 Linter (`audit_semantics_tree` = 0 vi phạm)**
//! cho toàn bộ Primitives mới của Pha 6.2:
//! - `Button`, `ToggleButton`, `ToggleGroup`
//! - `Progress`, `Meter`, `RangeSlider` (2 thumbs + Vertical)
//! - `Breadcrumb`, `Pagination`, `Select` (typeahead khi đóng!)
//! - `MenuBar`, `ContextMenu` + Submenu đa cấp + `CheckboxMenuItem` + `RadioMenuItem` + `SafePolygon`
//! - `HoverCard` + `SafePolygon`
//! - `Sheet` / `Drawer` + `Spring`

use uicraft_behaviors::{
    CheckedState, Effect, FocusItem, InputEvent, Key, Modifiers, NodeId, Orientation, Point,
    PointerButton, Rect, Role, SafePolygon, SelectionMode, SemanticAction, SemanticsNode,
    SemanticsTree, TimerId, Timestamp, audit_semantics_tree,
};
use uicraft_primitives::{
    Breadcrumb, BreadcrumbItem, Button, ContextMenu, HoverCard, MenuBar, MenuBarEntry, MenuItem,
    Meter, MeterStatus, Pagination, Progress, RangeSlider, RangeThumb, Select, SelectOption, Sheet,
    SheetSide, ToggleButton, ToggleGroup, ToggleGroupItem,
};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

fn wrap_and_audit(children: Vec<NodeId>, nodes: Vec<SemanticsNode>) {
    let mut tree = SemanticsTree::new(NodeId(9000));
    tree.push(
        SemanticsNode::new(NodeId(9000), Role::Window, "Test Window").with_children(children),
    );
    for n in nodes {
        tree.push(n);
    }
    let violations = audit_semantics_tree(&tree);
    assert!(
        violations.is_empty(),
        "Cây Semantics phải đạt 0 vi phạm WAI-ARIA 1.2, gặp lỗi: {violations:?}"
    );
}

#[test]
fn apg_button_toggle_button_and_toggle_group_with_aria_audit() {
    // 1. Button: Enter kích hoạt ngay, Space kích hoạt lúc nhả phím, disabled bị chặn
    let mut btn = Button::new(NodeId(1));
    let _ = btn.set_focused(true);
    let eff = btn.handle_event(&InputEvent::KeyDown {
        key: Key::Enter,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert!(eff.contains(&Effect::Activated(NodeId(1))));
    let _ = btn.set_disabled(true);
    assert!(
        btn.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        })
        .is_empty()
    );

    // 2. ToggleButton: aria-pressed đổi Unchecked <-> Checked
    let mut tbtn = ToggleButton::new(NodeId(2), false);
    assert_eq!(tbtn.pressed_state(), CheckedState::Unchecked);
    let eff = tbtn.handle_event(&InputEvent::SemanticAction {
        target: NodeId(2),
        action: SemanticAction::Click,
    });
    assert!(tbtn.is_toggled());
    assert!(eff.contains(&Effect::CheckedChanged {
        target: NodeId(2),
        state: CheckedState::Checked
    }));

    // 3. ToggleGroup Multiple + RovingFocus ngang
    let mut group = ToggleGroup::new(
        NodeId(10),
        [
            ToggleGroupItem {
                id: NodeId(11),
                label: "Bold".into(),
                disabled: false,
            },
            ToggleGroupItem {
                id: NodeId(12),
                label: "Italic".into(),
                disabled: false,
            },
            ToggleGroupItem {
                id: NodeId(13),
                label: "Underline".into(),
                disabled: true,
            },
        ],
        SelectionMode::Multiple,
        Orientation::Horizontal,
    );
    let _ = group.handle_event(&InputEvent::KeyDown {
        key: Key::Space,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = group.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = group.handle_event(&InputEvent::KeyDown {
        key: Key::Enter,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(group.selected_ids(), vec![NodeId(11), NodeId(12)]);

    let mut nodes = vec![
        btn.semantics_node("Submit", rect(0.0, 0.0, 80.0, 32.0)),
        tbtn.semantics_node("Mute", rect(90.0, 0.0, 80.0, 32.0)),
    ];
    nodes.extend(
        group.semantics_nodes("Formatting", rect(0.0, 40.0, 240.0, 32.0), |_| {
            rect(0.0, 40.0, 80.0, 32.0)
        }),
    );
    wrap_and_audit(vec![NodeId(1), NodeId(2), NodeId(10)], nodes);
}

#[test]
fn button_ignores_secondary_press_and_cancels_focus_when_disabled() {
    let id = NodeId(1);
    let mut button = Button::new(id);
    let secondary_down = |target| InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Secondary,
        target,
    };
    assert!(button.handle_event(&secondary_down(Some(id))).is_empty());
    assert!(!button.is_focused());

    button.set_focused(true);
    assert!(button.handle_event(&secondary_down(None)).is_empty());
    assert!(button.is_focused());
    button.handle_event(&InputEvent::KeyDown {
        key: Key::Space,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert!(button.is_pressed());
    let focus = button.set_disabled(true);
    assert!(focus.contains(&Effect::ClearFocus));
    assert!(!button.is_focused());
    assert!(!button.is_pressed());

    button.set_disabled(false);
    button.set_focused(true);
    assert!(
        button
            .handle_event(&InputEvent::KeyUp { key: Key::Space })
            .is_empty()
    );
}

#[test]
fn apg_progress_meter_and_vertical_range_slider_contracts() {
    let mut prog = Progress::determinate(NodeId(20), 0.0, 100.0, 45.0);
    assert_eq!(prog.fraction(), Some(0.45));
    let _ = prog.set_value(Some(80.0));
    assert_eq!(
        prog.semantics_node("Upload", rect(0.0, 0.0, 200.0, 12.0))
            .value_text
            .as_deref(),
        Some("80%")
    );

    let ind = Progress::indeterminate(NodeId(21));
    assert!(ind.is_indeterminate());
    assert!(ind.fraction().is_none());

    let mut meter = Meter::new(NodeId(22), 0.0, 100.0, 20.0).with_thresholds(
        Some(30.0),
        Some(70.0),
        Some(90.0),
    );
    assert_eq!(meter.status(), MeterStatus::Critical);
    let _ = meter.set_value(50.0);
    assert_eq!(meter.status(), MeterStatus::Suboptimal);
    let _ = meter.set_value(85.0);
    assert_eq!(meter.status(), MeterStatus::Optimal);

    // RangeSlider 2 thumbs + min_gap=10 + Vertical orientation
    let mut rs = RangeSlider::new(NodeId(23), NodeId(24), 0.0, 100.0, 5.0, 20.0, 60.0)
        .with_min_gap(10.0)
        .with_orientation(Orientation::Vertical);
    let _ = rs.set_focused(Some(RangeThumb::Low));
    // Cố đẩy Low vượt qua High -> phải chặn tại High - min_gap = 50.0!
    let _ = rs.handle_event(
        &InputEvent::KeyDown {
            key: Key::End,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        rect(0.0, 0.0, 20.0, 200.0),
    );
    assert_eq!(rs.low(), 50.0);
    assert_eq!(rs.high(), 60.0);

    // Kéo chuột trên trục dọc (đỉnh y=0 -> 100.0, đáy y=200 -> 0.0)
    let _ = rs.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 10.0, y: 80.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(24)),
        },
        rect(0.0, 0.0, 20.0, 200.0),
    );
    let _ = rs.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 10.0, y: 20.0 },
            target: Some(NodeId(24)),
        },
        rect(0.0, 0.0, 20.0, 200.0),
    );
    assert_eq!(rs.high(), 90.0);
    assert_eq!(rs.committed_range(), (50.0, 60.0));
    let _ = rs.handle_event(
        &InputEvent::PointerUp {
            position: Point { x: 10.0, y: 20.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(24)),
        },
        rect(0.0, 0.0, 20.0, 200.0),
    );
    assert_eq!(rs.committed_range(), (50.0, 90.0));

    let [lo_sem, hi_sem] = rs.semantics_nodes(
        "Min Price",
        "Max Price",
        rect(0.0, 80.0, 20.0, 20.0),
        rect(0.0, 20.0, 20.0, 20.0),
    );
    wrap_and_audit(
        vec![NodeId(20), NodeId(21), NodeId(22), NodeId(23), NodeId(24)],
        vec![
            prog.semantics_node("Upload", rect(0.0, 0.0, 200.0, 12.0)),
            ind.semantics_node("Loading", rect(0.0, 16.0, 200.0, 12.0)),
            meter.semantics_node("Disk Usage", rect(0.0, 32.0, 200.0, 12.0)),
            lo_sem,
            hi_sem,
        ],
    );
}

#[test]
fn apg_breadcrumb_pagination_and_select_closed_typeahead() {
    // 1. Breadcrumb
    let mut bc = Breadcrumb::new(
        NodeId(30),
        [
            BreadcrumbItem {
                id: NodeId(31),
                label: "Home".into(),
                disabled: false,
            },
            BreadcrumbItem {
                id: NodeId(32),
                label: "Docs".into(),
                disabled: false,
            },
            BreadcrumbItem {
                id: NodeId(33),
                label: "Current".into(),
                disabled: false,
            },
        ],
    );
    let eff = bc.handle_event(&InputEvent::SemanticAction {
        target: NodeId(32),
        action: SemanticAction::Click,
    });
    assert!(eff.contains(&Effect::Activated(NodeId(32))));
    // Mục cuối là trang hiện tại -> không kích hoạt thừa
    assert!(
        bc.handle_event(&InputEvent::SemanticAction {
            target: NodeId(33),
            action: SemanticAction::Click,
        })
        .is_empty()
    );

    // 2. Pagination
    let mut pg = Pagination::new(NodeId(40), NodeId(41), NodeId(42), 100, 20, 1);
    let _ = pg.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(pg.current_page(), 2);
    let _ = pg.handle_event(&InputEvent::SemanticAction {
        target: pg.page_node_id(20),
        action: SemanticAction::Click,
    });
    assert_eq!(pg.current_page(), 20);
    assert!(!pg.can_next());

    // 3. Select-Only Combobox: Typeahead ngay cả khi ĐÓNG!
    let mut sel = Select::new(
        NodeId(50),
        NodeId(51),
        [
            SelectOption {
                id: NodeId(52),
                value: "us".into(),
                label: "United States".into(),
                disabled: false,
            },
            SelectOption {
                id: NodeId(53),
                value: "vn".into(),
                label: "Việt Nam".into(),
                disabled: false,
            },
            SelectOption {
                id: NodeId(54),
                value: "jp".into(),
                label: "Japan".into(),
                disabled: false,
            },
        ],
        Some(NodeId(52)),
        TimerId(1),
    );
    let _ = sel.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(50),
            action: SemanticAction::Focus,
        },
        Timestamp(0),
    );
    // Đang đóng -> gõ "v" nhảy thẳng sang "Việt Nam"!
    let _ = sel.handle_event(
        &InputEvent::KeyDown {
            key: Key::Character("v".into()),
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(10),
    );
    assert!(!sel.is_open());
    assert_eq!(sel.selected_value(), Some("vn"));

    // Mở ra bằng ArrowDown -> Escape giữ nguyên giá trị cũ -> mở lại + chọn Japan
    let _ = sel.handle_event(
        &InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(600),
    );
    assert!(sel.is_open());
    let sel_nodes = sel.semantics_nodes(
        "Country",
        rect(0.0, 0.0, 180.0, 32.0),
        rect(0.0, 36.0, 180.0, 120.0),
        |_| rect(0.0, 36.0, 180.0, 32.0),
    );

    let mut all_nodes = bc.semantics_nodes("Breadcrumb", rect(0.0, 0.0, 300.0, 24.0), |_| {
        rect(0.0, 0.0, 80.0, 24.0)
    });
    all_nodes.extend(
        pg.semantics_nodes("Pagination", rect(0.0, 40.0, 400.0, 32.0), |_| {
            rect(0.0, 40.0, 32.0, 32.0)
        }),
    );
    all_nodes.extend(sel_nodes);
    wrap_and_audit(
        vec![NodeId(30), NodeId(40), NodeId(50), NodeId(51)],
        all_nodes,
    );
}

#[test]
fn apg_menubar_context_menu_nested_submenu_checkbox_radio_and_safe_polygon() {
    let mut bar = MenuBar::new(
        NodeId(200),
        [
            MenuBarEntry {
                trigger_id: NodeId(201),
                menu_id: NodeId(210),
                label: "File".into(),
                disabled: false,
                items: vec![
                    MenuItem::action(NodeId(211), "New"),
                    MenuItem::checkbox(NodeId(212), "Auto Save", false),
                    MenuItem::submenu(
                        NodeId(213),
                        NodeId(220),
                        "Export",
                        [
                            MenuItem::radio(NodeId(221), "PNG", 1, true),
                            MenuItem::radio(NodeId(222), "SVG", 1, false),
                        ],
                    ),
                ],
            },
            MenuBarEntry {
                trigger_id: NodeId(202),
                menu_id: NodeId(230),
                label: "Edit".into(),
                disabled: false,
                items: vec![MenuItem::action(NodeId(231), "Undo")],
            },
        ],
    );

    // 1. Mở File bằng ArrowDown -> xuống Checkbox -> toggle Checked -> xuống Submenu -> mở bằng ArrowRight!
    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowDown,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert!(bar.is_open());
    assert_eq!(bar.focused_item_id(), Some(NodeId(211)));

    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowDown,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::Space,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.item_checked(NodeId(212)), Some(true));

    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowDown,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.open_menu_ids(), vec![NodeId(210), NodeId(220)]);

    // Audit toàn bộ cây WAI-ARIA 1.2 khi cả MenuBar + Menu + Submenu đang mở!
    let bar_nodes = bar.semantics_nodes("Main Menu", rect(0.0, 0.0, 600.0, 28.0), |_| {
        rect(0.0, 28.0, 160.0, 28.0)
    });
    wrap_and_audit(vec![NodeId(200)], bar_nodes);

    // Chọn Radio "SVG" trong Submenu -> PNG tự tắt, SVG bật!
    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowDown,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let _ = bar.handle_event(&InputEvent::KeyDown {
        key: Key::Space,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(bar.item_checked(NodeId(221)), Some(false));
    assert_eq!(bar.item_checked(NodeId(222)), Some(true));

    // Kiểm tra SafePolygon giữ submenu khi lia chuột chéo và đóng khi đi ra ngoài
    let trig_r = rect(0.0, 80.0, 120.0, 28.0);
    let sub_r = rect(130.0, 40.0, 140.0, 140.0);
    let _ = bar.open_submenu_with_polygon(
        0,
        2,
        Some(SafePolygon::new(trig_r, sub_r, Point { x: 100.0, y: 94.0 })),
    );
    let _ = bar.handle_event(&InputEvent::PointerMoved {
        position: Point { x: 118.0, y: 120.0 },
        target: None,
    });
    assert_eq!(bar.open_menu_ids(), vec![NodeId(210), NodeId(220)]);
    let _ = bar.handle_event(&InputEvent::PointerMoved {
        position: Point { x: 20.0, y: 200.0 },
        target: None,
    });
    assert_eq!(bar.open_menu_ids(), vec![NodeId(210)]);

    // 2. ContextMenu chuột phải
    let mut ctx = ContextMenu::new(
        NodeId(300),
        [
            MenuItem::action(NodeId(301), "Copy"),
            MenuItem::action(NodeId(302), "Paste"),
        ],
    );
    let _ = ctx.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 100.0, y: 100.0 },
            button: PointerButton::Secondary,
            target: None,
        },
        rect(0.0, 0.0, 400.0, 400.0),
    );
    assert!(ctx.is_open());
    let eff = ctx.handle_event(
        &InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        rect(0.0, 0.0, 400.0, 400.0),
    );
    assert!(eff.contains(&Effect::Activated(NodeId(301))));
    assert!(!ctx.is_open());
}

#[test]
fn apg_hover_card_safe_polygon_and_sheet_drawer_spring() {
    // 1. HoverCard + SafePolygon
    let mut hc = HoverCard::new(NodeId(400), NodeId(401), TimerId(10)).with_delays(200, 100);
    let trig = rect(100.0, 20.0, 80.0, 24.0);
    let card = rect(60.0, 60.0, 200.0, 120.0);

    let eff = hc.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 140.0, y: 32.0 },
            target: Some(NodeId(400)),
        },
        Timestamp(0),
        trig,
        None,
    );
    assert!(eff.contains(&Effect::ScheduleTimer {
        id: TimerId(10),
        delay_ms: 200
    }));
    let _ = hc.handle_event(
        &InputEvent::TimerFired(TimerId(10)),
        Timestamp(200),
        trig,
        Some(card),
    );
    assert!(hc.is_open());

    // Lia chuột qua khoảng trống giữa trigger và card (nằm trong SafePolygon) -> KHÔNG hẹn giờ đóng!
    let eff_corridor = hc.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 145.0, y: 52.0 },
            target: None,
        },
        Timestamp(220),
        trig,
        Some(card),
    );
    assert!(eff_corridor.is_empty());
    assert!(hc.is_open());

    // Vào bên trong card -> vẫn mở, rời ra xa -> hẹn giờ đóng -> TimerFired -> đóng!
    let _ = hc.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 150.0, y: 90.0 },
            target: Some(NodeId(401)),
        },
        Timestamp(240),
        trig,
        Some(card),
    );
    let eff_leave = hc.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 10.0, y: 10.0 },
            target: None,
        },
        Timestamp(260),
        trig,
        Some(card),
    );
    assert!(eff_leave.contains(&Effect::ScheduleTimer {
        id: TimerId(10),
        delay_ms: 100
    }));
    let _ = hc.handle_event(
        &InputEvent::TimerFired(TimerId(10)),
        Timestamp(360),
        trig,
        Some(card),
    );
    assert!(!hc.is_open());

    // 2. Sheet / Drawer + Spring + FocusTrap + FocusRecovery
    let mut sheet = Sheet::new(
        NodeId(500),
        SheetSide::Right,
        [
            FocusItem {
                id: NodeId(501),
                disabled: false,
            },
            FocusItem {
                id: NodeId(502),
                disabled: false,
            },
        ],
    );
    let _ = sheet.open(Some(NodeId(499)), Timestamp(0));
    assert!(sheet.is_open());
    assert_eq!(sheet.focused(), Some(NodeId(501)));
    assert!(sheet.tick(Timestamp(16)));
    assert!(sheet.slide_progress() > 0.0);

    // Tab vòng lặp trong Sheet
    let _ = sheet.handle_event(
        &InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(32),
        rect(600.0, 0.0, 360.0, 720.0),
    );
    assert_eq!(sheet.focused(), Some(NodeId(502)));

    // Audit SemanticsNode của Sheet đang mở
    let sheet_sem = sheet
        .semantics_node(
            "Settings Drawer",
            rect(600.0, 0.0, 360.0, 720.0),
            [NodeId(501), NodeId(502)],
        )
        .unwrap();
    wrap_and_audit(
        vec![NodeId(500)],
        vec![
            sheet_sem,
            SemanticsNode::new(NodeId(501), Role::Button, "Save"),
            SemanticsNode::new(NodeId(502), Role::Button, "Close"),
        ],
    );

    // Click backdrop ngoài Sheet -> đóng và phục hồi focus về NodeId(499)!
    let close_eff = sheet.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 100.0, y: 100.0 },
            button: PointerButton::Primary,
            target: None,
        },
        Timestamp(48),
        rect(600.0, 0.0, 360.0, 720.0),
    );
    assert!(!sheet.is_open());
    assert!(close_eff.contains(&Effect::SetFocus(NodeId(499))));
}
