use uicraft::prelude::*;
use uicraft_components::{
    context_menu::{context_menu_panel_style, context_menu_width},
    menubar::{
        menubar_container_style, menubar_trigger_part, menubar_trigger_style,
        menubar_trigger_widths, mount_menubar, mount_menubar_menus,
    },
    tokens::GeistTokens,
};

const ID_BAR: NodeId = NodeId(10);
const TRIGGER_IDS: [NodeId; 4] = [NodeId(11), NodeId(12), NodeId(13), NodeId(14)];
const MENU_IDS: [NodeId; 4] = [NodeId(21), NodeId(22), NodeId(23), NodeId(24)];
const ID_SUBMENU_ZOOM: NodeId = NodeId(25);

const FILE_ITEMS: [NodeId; 3] = [NodeId(31), NodeId(32), NodeId(33)];
const DISABLED_ITEMS: [NodeId; 1] = [NodeId(34)];
const EDIT_ITEMS: [NodeId; 3] = [NodeId(35), NodeId(36), NodeId(37)];
const VIEW_ITEMS: [NodeId; 2] = [NodeId(38), NodeId(39)];
const ZOOM_ITEMS: [NodeId; 3] = [NodeId(40), NodeId(41), NodeId(42)];

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_menubar() -> MenuBar {
    MenuBar::new(
        ID_BAR,
        [
            MenuBarEntry {
                trigger_id: TRIGGER_IDS[0],
                menu_id: MENU_IDS[0],
                label: "File".into(),
                disabled: false,
                items: vec![
                    MenuItem::action(FILE_ITEMS[0], "New file"),
                    MenuItem::action(FILE_ITEMS[1], "Save"),
                    MenuItem::action(FILE_ITEMS[2], "Revert").with_disabled(true),
                ],
            },
            MenuBarEntry {
                trigger_id: TRIGGER_IDS[1],
                menu_id: MENU_IDS[1],
                label: "Tools".into(),
                disabled: true,
                items: vec![MenuItem::action(DISABLED_ITEMS[0], "Inspect")],
            },
            MenuBarEntry {
                trigger_id: TRIGGER_IDS[2],
                menu_id: MENU_IDS[2],
                label: "Edit".into(),
                disabled: false,
                items: vec![
                    MenuItem::action(EDIT_ITEMS[0], "Undo"),
                    MenuItem::action(EDIT_ITEMS[1], "Redo"),
                    MenuItem::checkbox(EDIT_ITEMS[2], "Word wrap", true),
                ],
            },
            MenuBarEntry {
                trigger_id: TRIGGER_IDS[3],
                menu_id: MENU_IDS[3],
                label: "View".into(),
                disabled: false,
                items: vec![
                    MenuItem::submenu(
                        VIEW_ITEMS[0],
                        ID_SUBMENU_ZOOM,
                        "Zoom",
                        [
                            MenuItem::radio(ZOOM_ITEMS[0], "90%", 1, false),
                            MenuItem::radio(ZOOM_ITEMS[1], "100%", 1, true),
                            MenuItem::radio(ZOOM_ITEMS[2], "125%", 1, false),
                        ],
                    ),
                    MenuItem::action(VIEW_ITEMS[1], "Reset layout"),
                ],
            },
        ],
    )
}

#[test]
fn menubar_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let container = menubar_container_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} menubar container must have a solid background");
        };
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));

        let trigger_style = menubar_trigger_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("open", PartStateFlags::OPEN),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
            (
                "open+focus-visible",
                PartStateFlags::OPEN | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = trigger_style.resolve(&PartState::new().with_flag(flags, true));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => container_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("trigger text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} trigger {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::OPEN) {
                assert_eq!(
                    resolved.background,
                    Some(Background::Solid(tokens.surface_active))
                );
            }
            assert_eq!(
                resolved.border_color,
                trigger_style.resolve(&PartState::new()).border_color
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("trigger focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, container_bg, WcagLevel::UiComponent),
                    "{theme} trigger ring vs container ({:.2}:1)",
                    contrast_ratio(ring, container_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.surface, WcagLevel::UiComponent),
                    "{theme} trigger ring vs surface ({:.2}:1)",
                    contrast_ratio(ring, tokens.surface)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} trigger ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let disabled = trigger_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::OPEN | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(disabled.focus_ring_width, Some(2.0));

        let menu_panel = context_menu_panel_style(&tokens).resolve(&PartState::new());
        let overlay = tokens.overlay_style().resolve(&PartState::new());
        assert_eq!(menu_panel.background, overlay.background);
        assert_eq!(menu_panel.border_color, overlay.border_color);
        assert_eq!(menu_panel.border_width, overlay.border_width);
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.menubar_container.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"

        [parts.menubar.base]
        bg = "#1b1b22"
        text_color = "#fafafa"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    assert_eq!(
        menubar_container_style(&custom_tokens)
            .resolve(&PartState::new())
            .background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(
        menubar_container_style(&custom_tokens)
            .resolve(&PartState::new())
            .border_color,
        Some(Color::from_rgb8(0x73, 0x73, 0x73))
    );
    assert_eq!(
        menubar_trigger_style(&custom_tokens)
            .resolve(&PartState::new())
            .background,
        Some(Background::Solid(Color::from_rgb8(0x1b, 0x1b, 0x22)))
    );

    // Backwards-compatible menubar_trigger_part attaches expanded & controls when open.
    let bar = sample_menubar();
    let open_part = menubar_trigger_part(
        &bar.entries()[0],
        true,
        custom_tokens.control_layout(64.0),
        &custom_tokens,
    );
    let open_sem = open_part.semantics.unwrap();
    assert_eq!(open_sem.expanded, Some(true));
    assert_eq!(open_sem.controls, [MENU_IDS[0]]);
}

#[test]
fn menubar_mounts_wai_aria_vector_indicators_and_flips_dropdown_and_submenu() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut bar = sample_menubar();
    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };

    let trig_widths = menubar_trigger_widths(&bar, &tokens, &mut engine, 1.0);
    let file_w = context_menu_width(&bar.entries()[0].items, &tokens, &mut engine, 1.0);
    let edit_w = context_menu_width(&bar.entries()[2].items, &tokens, &mut engine, 1.0);
    let view_w = context_menu_width(&bar.entries()[3].items, &tokens, &mut engine, 1.0);
    let zoom_w = match &bar.entries()[3].items[0].kind {
        MenuItemKind::Submenu { items, .. } => context_menu_width(items, &tokens, &mut engine, 1.0),
        _ => unreachable!(),
    };
    let width_for = |id: NodeId| {
        if id == MENU_IDS[0] {
            file_w
        } else if id == MENU_IDS[2] {
            edit_w
        } else if id == MENU_IDS[3] {
            view_w
        } else {
            zoom_w
        }
    };

    let mount_scene = |bar: &MenuBar, origin: Point, vp: Size, focused: Option<NodeId>| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), focused);
        let bar_rect = mount_menubar(
            &mut tree,
            bar,
            "Workspace menu bar",
            origin,
            &trig_widths,
            &tokens,
        );
        mount_menubar_menus(&mut tree, bar, width_for, vp, &tokens);
        tree.compute_layout(vp);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics, bar_rect)
    };

    let origin = Point { x: 40.0, y: 40.0 };

    // 1. Closed state: Role::MenuBar + 4 triggers, no Role::Menu, audit clean.
    let (closed_tree, closed_sem, bar_rect) =
        mount_scene(&bar, origin, viewport, bar.focused_entry_id());
    assert_eq!(bar_rect.height, f64::from(tokens.ctrl_height) + 8.0);
    let bar_node = closed_sem.find(ID_BAR).unwrap();
    assert_eq!(bar_node.role, Role::MenuBar);
    assert_eq!(bar_node.orientation, Some(Orientation::Horizontal));
    assert_eq!(bar_node.children, TRIGGER_IDS);
    for (idx, &tid) in TRIGGER_IDS.iter().enumerate() {
        let trig = closed_sem.find(tid).unwrap();
        assert_eq!(trig.role, Role::MenuItem);
        assert_eq!(trig.pos_in_set, Some(idx + 1));
        assert_eq!(trig.set_size, Some(4));
        assert_eq!(trig.expanded, Some(false));
        assert!(trig.controls.is_empty());
        assert_eq!(trig.disabled, idx == 1);
    }
    assert!(closed_sem.find(MENU_IDS[0]).is_none());
    assert_eq!(closed_tree.cursor_for(Some(ID_BAR)), CursorIcon::Default);
    assert_eq!(
        closed_tree.cursor_for(Some(TRIGGER_IDS[0])),
        CursorIcon::Pointer
    );
    assert_eq!(
        closed_tree.cursor_for(Some(TRIGGER_IDS[1])),
        CursorIcon::NotAllowed
    );

    // 2. Edit dropdown open: Word wrap checkmark DrawSvg painted, zero raw '✓'.
    bar.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(TRIGGER_IDS[2]),
    });
    bar.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(TRIGGER_IDS[2]),
    });
    let (mut edit_tree, edit_sem, _) = mount_scene(&bar, origin, viewport, bar.focused_item_id());
    assert_eq!(edit_sem.find(TRIGGER_IDS[2]).unwrap().expanded, Some(true));
    assert_eq!(
        edit_sem.find(TRIGGER_IDS[2]).unwrap().controls,
        [MENU_IDS[2]]
    );
    let edit_menu = edit_sem.find(MENU_IDS[2]).unwrap();
    assert_eq!(edit_menu.role, Role::Menu);
    assert_eq!(edit_menu.label, "Edit");
    assert_eq!(edit_menu.children, EDIT_ITEMS);
    assert!(edit_menu.bounds.y > bar_rect.y + bar_rect.height - 1.0);
    assert_eq!(
        edit_sem.find(EDIT_ITEMS[2]).unwrap().checked,
        Some(CheckedState::Checked)
    );
    let mut edit_scene = Scene::new();
    edit_tree.paint(&mut PaintCx::new(viewport, &mut edit_scene), None);
    assert_eq!(
        edit_scene
            .commands()
            .iter()
            .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
            .count(),
        1
    );
    assert!(
        !edit_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('✓')))
    );

    // 3. View + Zoom submenu open: controls, radio dot, chevron SVG, focus ring only on 90%.
    bar.handle_event(&InputEvent::PointerMoved {
        position: Point::default(),
        target: Some(TRIGGER_IDS[3]),
    });
    bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let (mut sub_tree, sub_sem, _) = mount_scene(&bar, origin, viewport, bar.focused_item_id());
    assert_eq!(sub_sem.find(VIEW_ITEMS[0]).unwrap().expanded, Some(true));
    assert_eq!(
        sub_sem.find(VIEW_ITEMS[0]).unwrap().controls,
        [ID_SUBMENU_ZOOM]
    );
    let view_menu = sub_sem.find(MENU_IDS[3]).unwrap();
    let zoom_menu = sub_sem.find(ID_SUBMENU_ZOOM).unwrap();
    assert_eq!(zoom_menu.role, Role::Menu);
    assert_eq!(zoom_menu.label, "Zoom");
    assert_eq!(zoom_menu.children, ZOOM_ITEMS);
    assert!(zoom_menu.bounds.x > view_menu.bounds.x + view_menu.bounds.width - 1.0);

    let mut sub_scene = Scene::new();
    sub_tree.paint(&mut PaintCx::new(viewport, &mut sub_scene), None);
    let zoom_90_bounds = sub_sem.find(ZOOM_ITEMS[0]).unwrap().bounds;
    let zoom_100_bounds = sub_sem.find(ZOOM_ITEMS[1]).unwrap().bounds;
    let ring_rects: Vec<Rect> = sub_scene
        .commands()
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::StrokeRoundedRect {
                width, color, rect, ..
            } if *width == 2.0 && *color == tokens.ring => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(ring_rects.len(), 1);
    assert!(zoom_90_bounds.contains(Point {
        x: ring_rects[0].x + 2.0,
        y: ring_rects[0].y + 2.0,
    }));
    assert!(sub_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *color == tokens.fg && rect.width <= 6.0 && rect.height <= 6.0
                && zoom_100_bounds.contains(Point { x: rect.x, y: rect.y }))
    }));

    // 4. Auto-flip dropdown above near bottom edge & submenu to left near right edge.
    let bar_total_w = trig_widths.iter().sum::<f64>() + 8.0 + 3.0 * 4.0;
    let edge_origin = Point {
        x: viewport.width - bar_total_w - 20.0,
        y: viewport.height - 56.0,
    };
    let (_, edge_sem, edge_bar_rect) =
        mount_scene(&bar, edge_origin, viewport, bar.focused_item_id());
    let edge_view = edge_sem.find(MENU_IDS[3]).unwrap().bounds;
    let edge_zoom = edge_sem.find(ID_SUBMENU_ZOOM).unwrap().bounds;
    assert!(
        edge_view.y + edge_view.height < edge_bar_rect.y,
        "dropdown should flip above menubar near bottom viewport edge"
    );
    assert!(
        edge_zoom.x + edge_zoom.width <= edge_view.x,
        "submenu should flip to the left of root dropdown near right viewport edge"
    );
    assert!(edge_zoom.x >= 12.0);
}

#[test]
fn menubar_triggers_and_menus_fit_without_clipping_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut bar = sample_menubar();
    let viewport = Size {
        width: 720.0,
        height: 480.0,
    };

    // Open View -> Zoom submenu so top-level bar, root menu, and submenu all paint together.
    bar.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(TRIGGER_IDS[3]),
    });
    bar.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(TRIGGER_IDS[3]),
    });
    bar.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let trig_widths = menubar_trigger_widths(&bar, &tokens, &mut engine, scale);
        let view_w = context_menu_width(&bar.entries()[3].items, &tokens, &mut engine, scale);
        let zoom_items = match &bar.entries()[3].items[0].kind {
            MenuItemKind::Submenu { items, .. } => items.as_slice(),
            _ => unreachable!(),
        };
        let zoom_w = context_menu_width(zoom_items, &tokens, &mut engine, scale);

        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), bar.focused_item_id());
        mount_menubar(
            &mut tree,
            &bar,
            "Workspace menu bar",
            Point { x: 24.4, y: 20.0 },
            &trig_widths,
            &tokens,
        );
        mount_menubar_menus(
            &mut tree,
            &bar,
            |id| {
                if id == ID_SUBMENU_ZOOM {
                    zoom_w
                } else {
                    view_w
                }
            },
            viewport,
            &tokens,
        );
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        let labels = bar
            .entries()
            .iter()
            .map(|e| e.label.as_ref())
            .chain(bar.entries()[3].items.iter().map(|i| i.label.as_ref()))
            .chain(zoom_items.iter().map(|i| i.label.as_ref()));

        for label in labels {
            let (rect, text, style, align) = scene
                .commands()
                .iter()
                .find_map(|cmd| match cmd {
                    DrawCmd::DrawText {
                        rect,
                        text,
                        style,
                        align,
                    } if text.as_ref() == label => Some((*rect, text.as_ref(), *style, *align)),
                    _ => None,
                })
                .expect("menubar trigger or menu item label drawn");
            let lines = engine.line_metrics(rect, text, style, align, scale);
            assert_eq!(lines.len(), 1, "scale {scale} label {text}");
            let full_rect = Rect {
                width: rect.width + 64.0,
                ..rect
            };
            let full_glyphs: Vec<_> = engine
                .layout_glyphs(full_rect, text, style, align, scale)
                .iter()
                .map(|g| g.cache_key.glyph_id)
                .collect();
            let fitted_glyphs: Vec<_> = engine
                .layout_glyphs(rect, text, style, align, scale)
                .iter()
                .map(|g| g.cache_key.glyph_id)
                .collect();
            assert_eq!(fitted_glyphs, full_glyphs, "scale {scale} label {text}");
        }
    }
}
