//! Bộ kiểm định Pha 6.3:
//! 1. `Combobox` Multi-select (Tags/Chips + Backspace xóa chip cuối + giữ popup mở + ARIA Audit).
//! 2. `DataGrid` ảo hóa **100.000 dòng × 6 cột** (O(1) visible range, sort xoay vòng, kéo resize cột,
//!    chọn dòng Shift-range, phím 2D tự cuộn + ARIA Audit = 0 vi phạm).
//! 3. **Auto-Semantics 100%**: kiểm chứng TẤT CẢ 25 primitives Wave 1–4 xuất `SemanticsNode`
//!    vượt qua `audit_semantics_tree()` với **0 vi phạm WAI-ARIA 1.2**!

use uicraft_behaviors::{
    CheckedState, FocusItem, HsvColor, InputEvent, Key, Modifiers, NodeId, Orientation,
    PlatformProfile, Point, PointerButton, Rect, Role, SelectionMode, SemanticsNode, SemanticsTree,
    Size, TimerId, Timestamp, TreeNodeData, audit_semantics_tree,
};
use uicraft_primitives::{
    Accordion, AccordionMode, AccordionSection, AlertDialog, Calendar, CalendarDate,
    CalendarSelectionMode, Checkbox, Collapsible, ColorPicker, Combobox, ComboboxItem, CommandItem,
    CommandPalette, DataGrid, DataGridCellCoord, DataGridColumn, DatePicker, Dialog, Dropdown,
    DropdownItem, Listbox, ListboxItem, NumberInput, OtpInput, Popover, RadioGroup, Resizable,
    ScrollArea, Slider, SortDirection, Switch, Tabs, TabsActivationMode, TextArea, TextInput,
    ToastQueue, Toolbar, Tooltip, Tree,
};

fn r(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

fn audit_tree(root_children: Vec<NodeId>, nodes: Vec<SemanticsNode>) {
    let mut tree = SemanticsTree::new(NodeId(99_999));
    tree.push(
        SemanticsNode::new(NodeId(99_999), Role::Window, "Phase 6.3 Audit Window")
            .with_children(root_children),
    );
    for n in nodes {
        tree.push(n);
    }
    let violations = audit_semantics_tree(&tree);
    assert!(
        violations.is_empty(),
        "Cây Auto-Semantics phải có 0 vi phạm WAI-ARIA 1.2, gặp lỗi: {violations:?}"
    );
}

#[test]
fn apg_combobox_multi_select_tags_backspace_and_aria_audit() {
    let mut cb = Combobox::new_multi(
        NodeId(1),
        NodeId(2),
        vec![
            ComboboxItem {
                id: NodeId(10),
                label: "Rust".into(),
                disabled: false,
            },
            ComboboxItem {
                id: NodeId(11),
                label: "WebGPU".into(),
                disabled: false,
            },
            ComboboxItem {
                id: NodeId(12),
                label: "Accessibility".into(),
                disabled: false,
            },
        ],
    );
    assert!(cb.is_multi_select());

    // Focus & mở popup
    let _ = cb.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(1)),
    });
    assert!(cb.is_open());

    // Chọn Rust (Enter) -> giữ popup mở, xóa query, thêm chip Rust!
    let _ = cb.handle_event(&InputEvent::KeyDown {
        key: Key::Enter,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert!(cb.is_open());
    assert_eq!(cb.selected_ids(), vec![NodeId(10)]);

    // Gõ "web" -> Enter chọn WebGPU -> có 2 chips [Rust, WebGPU]
    for ch in ["w", "e", "b"] {
        let _ = cb.handle_event(&InputEvent::KeyDown {
            key: Key::Character(ch.into()),
            repeat: false,
            modifiers: Modifiers::default(),
        });
    }
    let _ = cb.handle_event(&InputEvent::KeyDown {
        key: Key::Enter,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(cb.selected_ids(), vec![NodeId(10), NodeId(11)]);
    assert_eq!(cb.query(), "");

    // Kiểm tra Auto-Semantics của Multi-select Combobox đang mở (multiselectable = true!)
    let nodes = cb.semantics_nodes(
        "Tags",
        r(0.0, 0.0, 240.0, 32.0),
        r(0.0, 36.0, 240.0, 120.0),
        |_| r(0.0, 36.0, 240.0, 28.0),
    );
    let lb = nodes.iter().find(|n| n.id == NodeId(2)).unwrap();
    assert!(lb.multiselectable);
    audit_tree(vec![NodeId(1), NodeId(2)], nodes);

    // Backspace khi query rỗng -> xóa chip cuối cùng (WebGPU), giữ lại Rust!
    let _ = cb.handle_event(&InputEvent::KeyDown {
        key: Key::Backspace,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert_eq!(cb.selected_ids(), vec![NodeId(10)]);

    // remove_tag trực tiếp
    let _ = cb.remove_tag(NodeId(10));
    assert!(cb.selected_ids().is_empty());
}

#[test]
fn apg_data_grid_100k_rows_virtual_sort_resize_selection_and_aria_audit() {
    let cols = vec![
        DataGridColumn::new(NodeId(101), "ID", 80.0)
            .with_resize_handle(NodeId(201))
            .with_width_bounds(50.0, 200.0),
        DataGridColumn::new(NodeId(102), "Tên sản phẩm", 220.0).with_resize_handle(NodeId(202)),
        DataGridColumn::new(NodeId(103), "Giá", 120.0).with_resize_handle(NodeId(203)),
    ];
    let mut grid = DataGrid::new(
        NodeId(100),
        NodeId(105),
        cols,
        100_000,
        30.0,
        Size {
            width: 800.0,
            height: 300.0,
        },
        SelectionMode::Multiple,
    );

    // 1. Ảo hóa O(1): viewport 300px / 30px -> chỉ ~10-11 dòng biên được dựng thay vì 100.000 dòng!
    let vis = grid.visible_row_range(300.0, 0);
    assert_eq!(vis.start, 0);
    assert!(vis.len() <= 11);

    // 2. Xoay vòng Sort trên cột "Giá" (col 2): None -> Asc -> Desc -> None
    let _ = grid.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 350.0, y: 10.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(103)),
        },
        300.0,
    );
    assert!(grid.is_header_pressed(NodeId(103)));
    assert!(grid.sort_state().is_none());
    let _ = grid.handle_event(
        &InputEvent::PointerUp {
            position: Point { x: 350.0, y: 10.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(103)),
        },
        300.0,
    );
    assert!(!grid.is_header_pressed(NodeId(103)));
    assert_eq!(grid.sort_state().unwrap().column_index, 2);
    assert_eq!(
        grid.sort_state().unwrap().direction,
        SortDirection::Ascending
    );
    let _ = grid.toggle_sort(2);
    assert_eq!(
        grid.sort_state().unwrap().direction,
        SortDirection::Descending
    );

    // 3. Kéo resize cột "ID" (handle 201) + kẹp max_width=200.0
    let _ = grid.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 80.0, y: 10.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(201)),
        },
        300.0,
    );
    let _ = grid.handle_event(
        &InputEvent::PointerMoved {
            position: Point { x: 400.0, y: 10.0 },
            target: None,
        },
        300.0,
    );
    let _ = grid.handle_event(
        &InputEvent::PointerUp {
            position: Point { x: 400.0, y: 10.0 },
            button: PointerButton::Primary,
            target: None,
        },
        300.0,
    );
    assert_eq!(grid.columns()[0].width, 200.0);

    // 4. Chọn dải dòng (Shift-range: row 2..=5) & nhảy Ctrl+End tới dòng 99.999!
    grid.set_focused_header(None);
    let _ = grid.select_row(2, false, false);
    let _ = grid.select_row(5, true, false);
    assert_eq!(grid.selected_rows().len(), 4);
    assert!(grid.is_row_selected(4));

    let _ = grid.handle_event(
        &InputEvent::KeyDown {
            key: Key::End,
            repeat: false,
            modifiers: Modifiers {
                ctrl: true,
                ..Default::default()
            },
        },
        300.0,
    );
    assert_eq!(
        grid.focused_cell(),
        Some(DataGridCellCoord {
            row: 99_999,
            col: 2
        })
    );
    // ScrollModel phải tự cuộn xuống cuối bảng!
    assert!(grid.scroll_offset().y > 2_900_000.0);

    // 5. Auto-Semantics chỉ xuất đúng ~10 dòng đang hiển thị (O(1)) & pass audit 0 vi phạm!
    let nodes = grid.semantics_nodes(
        "Orders Table",
        r(0.0, 0.0, 800.0, 300.0),
        300.0,
        |row| NodeId(10_000 + row as u64),
        |row, col| NodeId(1_000_000 + (row as u64) * 10 + col as u64),
        |row, col| format!("R{row}C{col}").into(),
    );
    // 1 Grid + 1 HeaderRow + 3 ColumnHeaders + <= 11 visible rows * (1 Row + 3 Cells) < 60 nodes!
    assert!(
        nodes.len() < 60,
        "Ảo hóa phải chỉ xuất các dòng hiển thị, thực tế={}",
        nodes.len()
    );
    audit_tree(vec![NodeId(100)], nodes);
}

#[test]
fn auto_semantics_100_percent_wave1_to_wave4_primitives_pass_aria_audit() {
    let b = |_| r(0.0, 0.0, 120.0, 32.0);
    let mut root_children = Vec::new();
    let mut all_nodes = Vec::new();

    // 1. Controls: Checkbox, Switch, Slider, TextInput, TextArea, NumberInput, Resizable, ScrollArea
    let cb = Checkbox::new(NodeId(1), CheckedState::Checked);
    let sw = Switch::new(NodeId(2), true);
    let sl = Slider::new(NodeId(3), 0.0, 100.0, 5.0, 40.0);
    let ti = TextInput::single_line(NodeId(4), "Xin chào", PlatformProfile::WindowsLinux);
    let ta = TextArea::multiline(NodeId(5), "Dòng 1\nDòng 2", PlatformProfile::WindowsLinux);
    let ni = NumberInput::new(NodeId(6), NodeId(7), NodeId(8), 0.0, 100.0, 1.0, 25.0);
    let rz = Resizable::new(
        NodeId(9),
        Orientation::Horizontal,
        100.0,
        500.0,
        240.0,
        10.0,
    );
    let sa = ScrollArea::new(
        NodeId(10),
        NodeId(11),
        Size {
            width: 300.0,
            height: 200.0,
        },
        Size {
            width: 300.0,
            height: 1000.0,
        },
    );

    root_children.extend([
        NodeId(1),
        NodeId(2),
        NodeId(3),
        NodeId(4),
        NodeId(5),
        NodeId(6),
        NodeId(9),
        NodeId(10),
    ]);
    all_nodes.extend([
        cb.semantics_node("Accept Terms", b(NodeId(1))),
        sw.semantics_node("Dark Mode", b(NodeId(2))),
        sl.semantics_node("Volume", b(NodeId(3))),
        ti.semantics_node("Full Name", b(NodeId(4))),
        ta.semantics_node("Bio", b(NodeId(5))),
        ni.semantics_node("Quantity", b(NodeId(6))),
        rz.semantics_node("Sidebar Splitter", b(NodeId(9))),
    ]);
    all_nodes.extend(sa.semantics_nodes("Main Scroll", b(NodeId(10)), b(NodeId(11))));

    // 2. Collapsible & Accordion
    let col = Collapsible::new(NodeId(20), NodeId(21), true);
    root_children.extend([NodeId(20), NodeId(21)]);
    all_nodes.extend(col.semantics_nodes(
        "Details",
        "Details Body",
        b(NodeId(20)),
        b(NodeId(21)),
        [],
    ));

    let acc = Accordion::new(
        vec![
            AccordionSection {
                trigger_id: NodeId(23),
                content_id: NodeId(24),
                disabled: false,
            },
            AccordionSection {
                trigger_id: NodeId(25),
                content_id: NodeId(26),
                disabled: false,
            },
        ],
        AccordionMode::Single { collapsible: true },
        &[NodeId(23)],
    );
    root_children.push(NodeId(22));
    all_nodes.extend(acc.semantics_nodes(
        NodeId(22),
        "FAQ",
        |id| format!("Section {}", id.0).into(),
        b,
    ));

    // 3. Toolbar, Tabs, RadioGroup, Listbox, Dropdown
    let tb = Toolbar::horizontal([NodeId(31), NodeId(32)]);
    root_children.push(NodeId(30));
    all_nodes.extend(tb.semantics_nodes(
        NodeId(30),
        "Editor Toolbar",
        &[
            (NodeId(31), "Cut".into(), false),
            (NodeId(32), "Copy".into(), false),
        ],
        b,
    ));

    let tabs = Tabs::horizontal([NodeId(41), NodeId(42)], TabsActivationMode::Automatic);
    root_children.push(NodeId(40));
    all_nodes.extend(tabs.semantics_nodes(
        NodeId(40),
        "Settings Tabs",
        &[
            (NodeId(41), "General".into(), false),
            (NodeId(42), "Security".into(), false),
        ],
        b,
    ));

    let rg = RadioGroup::new(
        vec![
            FocusItem {
                id: NodeId(51),
                disabled: false,
            },
            FocusItem {
                id: NodeId(52),
                disabled: false,
            },
        ],
        Orientation::Vertical,
        Some(NodeId(51)),
    );
    root_children.push(NodeId(50));
    all_nodes.extend(rg.semantics_nodes(
        NodeId(50),
        "Plan",
        &[
            (NodeId(51), "Free".into(), false),
            (NodeId(52), "Pro".into(), false),
        ],
        b,
    ));

    let lb = Listbox::new(
        [
            ListboxItem {
                id: NodeId(61),
                label: "Alpha".into(),
                disabled: false,
            },
            ListboxItem {
                id: NodeId(62),
                label: "Beta".into(),
                disabled: false,
            },
        ],
        SelectionMode::Multiple,
        TimerId(1),
    );
    root_children.push(NodeId(60));
    all_nodes.extend(lb.semantics_nodes(NodeId(60), "Items", true, b));

    let dd = Dropdown::new(
        NodeId(70),
        NodeId(71),
        [DropdownItem {
            id: NodeId(72),
            label: "Profile".into(),
            disabled: false,
        }],
        TimerId(2),
    );
    root_children.push(NodeId(70));
    all_nodes.extend(dd.semantics_nodes("Account Menu", b));

    // 4. Overlays: Dialog, AlertDialog, Popover, Tooltip, ToastQueue, CommandPalette
    let mut dlg = Dialog::new(NodeId(80), NodeId(81), NodeId(82), NodeId(83));
    let _ = dlg.open(None);
    root_children.push(NodeId(80));
    all_nodes.push(
        dlg.semantics_node("Edit Profile", b(NodeId(80)), [NodeId(82), NodeId(83)])
            .unwrap(),
    );
    all_nodes.push(SemanticsNode::new(NodeId(82), Role::Button, "Cancel"));
    all_nodes.push(SemanticsNode::new(NodeId(83), Role::Button, "OK"));

    let mut adlg = AlertDialog::new(NodeId(85), NodeId(86), NodeId(87));
    let _ = adlg.open(None);
    root_children.push(NodeId(85));
    all_nodes.push(
        adlg.semantics_node("Confirm Delete", b(NodeId(85)), [NodeId(86), NodeId(87)])
            .unwrap(),
    );
    all_nodes.push(SemanticsNode::new(NodeId(86), Role::Button, "Cancel"));
    all_nodes.push(SemanticsNode::new(NodeId(87), Role::Button, "Delete"));

    let mut pop = Popover::new(NodeId(90), NodeId(91), [NodeId(92)]);
    let _ = pop.open();
    root_children.extend([NodeId(90), NodeId(91)]);
    all_nodes.extend(pop.semantics_nodes("Info", "Info Popover", b(NodeId(90)), b(NodeId(91))));
    all_nodes.push(SemanticsNode::new(NodeId(92), Role::Button, "Got it"));

    let mut tip = Tooltip::new(NodeId(95), NodeId(96), TimerId(3), 0, 0);
    let _ = tip.set_trigger_focused(true, Timestamp(0), None);
    root_children.push(NodeId(96));
    all_nodes.push(
        tip.semantics_node("Shortcut Ctrl+S", b(NodeId(96)))
            .unwrap(),
    );

    let mut toasts = ToastQueue::new(3);
    let _ = toasts.push(NodeId(98), TimerId(4), "Đã lưu!", 3000, Timestamp(0));
    root_children.push(NodeId(98));
    all_nodes.extend(toasts.semantics_nodes(b));

    let mut cmd = CommandPalette::new(
        NodeId(110),
        NodeId(111),
        vec![CommandItem {
            id: NodeId(113),
            label: "Open File".into(),
            keywords: vec![],
            group: None,
            disabled: false,
        }],
        PlatformProfile::WindowsLinux,
        TimerId(6),
    );
    let _ = cmd.open(None);
    root_children.push(NodeId(110));
    all_nodes.extend(cmd.semantics_nodes(NodeId(112), "Command Palette", b));

    // 5. Data & Specialized: Tree, Calendar, DatePicker, OtpInput, ColorPicker
    let tree = Tree::new(
        vec![TreeNodeData {
            id: NodeId(121),
            parent: None,
            label: "README.md".into(),
            disabled: false,
        }],
        [],
        true,
        TimerId(5),
    );
    root_children.push(NodeId(120));
    all_nodes.extend(tree.semantics_nodes(NodeId(120), "Files", |_| "README.md".into(), b));

    let cal = Calendar::new(
        CalendarDate::new(2026, 11, 24),
        CalendarSelectionMode::Single,
    );
    root_children.push(NodeId(130));
    all_nodes.extend(cal.semantics_nodes(NodeId(130), "November 2026", b));

    let dp = DatePicker::new(NodeId(140), NodeId(141), CalendarDate::new(2026, 11, 24));
    root_children.push(NodeId(140));
    all_nodes.extend(dp.semantics_nodes("Birth Date", NodeId(142), b));

    let otp = OtpInput::new(NodeId(150), vec![NodeId(151), NodeId(152)], true);
    root_children.push(NodeId(150));
    all_nodes.extend(otp.semantics_nodes("Verification Code", b));

    let cp = ColorPicker::new(
        NodeId(161),
        NodeId(162),
        NodeId(163),
        HsvColor::new(210.0, 0.8, 0.9, 1.0),
    );
    root_children.push(NodeId(160));
    all_nodes.extend(cp.semantics_nodes(NodeId(160), "Accent Color", b));

    // Kiểm định toàn bộ 25+ primitives trong CÙNG 1 cây SemanticsTree -> bắt buộc 0 vi phạm!
    audit_tree(root_children, all_nodes);
}
