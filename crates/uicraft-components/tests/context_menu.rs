use uicraft::prelude::*;
use uicraft_components::{
    context_menu::{
        context_menu_item_part, context_menu_item_style, context_menu_panel_style,
        context_menu_width, handle_context_menu_event, mount_context_menu,
    },
    tokens::GeistTokens,
};

const ID_TRIGGER: NodeId = NodeId(10);
const ID_MENU: NodeId = NodeId(11);
const ID_SUBMENU: NodeId = NodeId(12);
const ROOT_IDS: [NodeId; 4] = [NodeId(20), NodeId(21), NodeId(22), NodeId(23)];
const SUB_IDS: [NodeId; 2] = [NodeId(30), NodeId(31)];

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_menu() -> ContextMenu {
    ContextMenu::new(
        ID_MENU,
        [
            MenuItem::action(ROOT_IDS[0], "Copy"),
            MenuItem::action(ROOT_IDS[1], "Paste").with_disabled(true),
            MenuItem::checkbox(ROOT_IDS[2], "Word wrap", true),
            MenuItem::submenu(
                ROOT_IDS[3],
                ID_SUBMENU,
                "Density",
                [
                    MenuItem::radio(SUB_IDS[0], "Compact", 1, true),
                    MenuItem::radio(SUB_IDS[1], "Comfortable", 1, false),
                ],
            ),
        ],
    )
    .with_trigger(ID_TRIGGER)
}

#[test]
fn context_menu_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel = context_menu_panel_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(menu_bg)) = panel.background else {
            panic!("{theme} context menu must have a solid background");
        };
        assert_eq!(panel.border_color, Some(tokens.border_strong));
        assert_eq!(panel.border_width, Some(1.0));

        let item_style = context_menu_item_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("open", PartStateFlags::OPEN),
            ("focused", PartStateFlags::FOCUSED),
            ("pressed", PartStateFlags::PRESSED),
            (
                "focused+focus-visible",
                PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = item_style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(resolved.text_align, Some(TextAlign::Left));
            assert_eq!(resolved.radius, Some(tokens.radius_ctrl));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => menu_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("item text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} item {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg, bg, WcagLevel::UiComponent),
                "{theme} indicator fg vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg_muted, bg, WcagLevel::UiComponent),
                "{theme} chevron fg_muted vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("item focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert_eq!(resolved.focus_ring_offset, Some(-1.0));
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} item focus ring vs item bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
                assert!(
                    meets_wcag(ring, menu_bg, WcagLevel::UiComponent),
                    "{theme} item focus ring vs menu_bg ({:.2}:1)",
                    contrast_ratio(ring, menu_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} item focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let item_disabled = item_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            item_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(item_disabled.focus_ring_width, Some(2.0));
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.context_menu.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_panel = context_menu_panel_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_panel.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );

    // Legacy context_menu_item_part helper remains compatible.
    let legacy = context_menu_item_part(
        &MenuItem::checkbox(ROOT_IDS[2], "Word wrap", true),
        false,
        &GeistTokens::default(),
    );
    assert_eq!(legacy.id, ROOT_IDS[2]);
}

#[test]
fn context_menu_mounts_wai_aria_vector_indicators_clamps_and_flips_submenu() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut menu = sample_menu();
    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };

    let root_w = context_menu_width(menu.items(), &tokens, &mut engine, 1.0);
    let sub_w = match &menu.items()[3].kind {
        MenuItemKind::Submenu { items, .. } => context_menu_width(items, &tokens, &mut engine, 1.0),
        _ => unreachable!(),
    };
    let width_for = |id: NodeId| if id == ID_SUBMENU { sub_w } else { root_w };

    let mount_scene = |menu: &ContextMenu, vp: Size, focused: Option<NodeId>| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), focused);
        tree.add_overlay(
            PartSpec::new(ID_TRIGGER)
                .z_index(1)
                .interactive(true)
                .semantics(SemanticsNode::new(
                    ID_TRIGGER,
                    Role::Region,
                    "Document canvas",
                )),
            Rect {
                x: 40.0,
                y: 40.0,
                width: 320.0,
                height: 160.0,
            },
        );
        mount_context_menu(&mut tree, menu, width_for, vp, &tokens);
        tree.compute_layout(vp);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics)
    };

    // 1. Closed state.
    let (closed_tree, closed_sem) = mount_scene(&menu, viewport, None);
    assert!(closed_tree.bounds_of(ID_MENU).is_none());
    assert!(closed_sem.find(ID_MENU).is_none());
    assert!(closed_sem.find(ID_SUBMENU).is_none());

    // 2. Root menu open: Role::Menu + 4 MenuItems + vector checkmark & chevron (no raw "✓ ").
    menu.open_at(Point { x: 180.0, y: 140.0 });
    let (mut open_tree, open_sem) = mount_scene(&menu, viewport, menu.focused_item());
    let root_sem = open_sem.find(ID_MENU).unwrap();
    assert_eq!(root_sem.role, Role::Menu);
    assert_eq!(root_sem.orientation, Some(Orientation::Vertical));
    assert_eq!(root_sem.children, ROOT_IDS);
    assert!(!open_sem.find(ROOT_IDS[0]).unwrap().disabled);
    assert!(open_sem.find(ROOT_IDS[1]).unwrap().disabled);
    assert_eq!(
        open_sem.find(ROOT_IDS[2]).unwrap().checked,
        Some(CheckedState::Checked)
    );
    assert_eq!(open_sem.find(ROOT_IDS[3]).unwrap().expanded, Some(false));
    assert!(open_sem.find(ROOT_IDS[3]).unwrap().controls.is_empty());

    assert_eq!(open_tree.cursor_for(Some(ID_MENU)), CursorIcon::Default);
    assert_eq!(open_tree.cursor_for(Some(ROOT_IDS[0])), CursorIcon::Pointer);
    assert_eq!(
        open_tree.cursor_for(Some(ROOT_IDS[1])),
        CursorIcon::NotAllowed
    );

    let mut open_scene = Scene::new();
    open_tree.paint(&mut PaintCx::new(viewport, &mut open_scene), None);
    // Vector SVG icons for checkmark and right chevron painted, zero raw "✓ " text.
    let svg_count = open_scene
        .commands()
        .iter()
        .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
        .count();
    assert_eq!(svg_count, 2, "expected checkmark + chevron DrawSvg");
    assert!(
        !open_scene
            .commands()
            .iter()
            .any(|cmd| { matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('✓')) })
    );
    let copy_bounds = open_sem.find(ROOT_IDS[0]).unwrap().bounds;
    assert!(open_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, rect, .. }
            if *width == 2.0 && *color == tokens.ring && rect.width < copy_bounds.width)
    }));

    // 3. Nested submenu open: Density expanded=true, controls=[ID_SUBMENU], radio dot painted.
    menu.open_submenu_with_polygon(0, 3, None);
    let (mut sub_tree, sub_sem) = mount_scene(&menu, viewport, menu.focused_item());
    let density_sem = sub_sem.find(ROOT_IDS[3]).unwrap();
    assert_eq!(density_sem.expanded, Some(true));
    assert_eq!(density_sem.controls, [ID_SUBMENU]);
    let sub_menu_sem = sub_sem.find(ID_SUBMENU).unwrap();
    assert_eq!(sub_menu_sem.role, Role::Menu);
    assert_eq!(sub_menu_sem.children, SUB_IDS);
    assert_eq!(
        sub_sem.find(SUB_IDS[0]).unwrap().checked,
        Some(CheckedState::Checked)
    );
    assert_eq!(
        sub_sem.find(SUB_IDS[1]).unwrap().checked,
        Some(CheckedState::Unchecked)
    );
    assert!(sub_menu_sem.bounds.x > root_sem.bounds.x + root_sem.bounds.width - 1.0);

    let mut sub_scene = Scene::new();
    sub_tree.paint(&mut PaintCx::new(viewport, &mut sub_scene), None);
    // Focus ring paints only on active submenu item ("Compact"), NOT on parent "Density".
    let compact_bounds = sub_sem.find(SUB_IDS[0]).unwrap().bounds;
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
    assert!(compact_bounds.contains(Point {
        x: ring_rects[0].x + 2.0,
        y: ring_rects[0].y + 2.0,
    }));
    // Selected radio draws a small filled circular dot inside "Compact" row.
    assert!(sub_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *color == tokens.fg && rect.width <= 6.0 && rect.height <= 6.0
                && compact_bounds.contains(Point { x: rect.x, y: rect.y }))
    }));

    // 4. Right/bottom edge clamping & submenu auto-flip to left.
    let mut edge_menu = sample_menu();
    edge_menu.open_at(Point {
        x: viewport.width - 20.0,
        y: viewport.height - 20.0,
    });
    edge_menu.open_submenu_with_polygon(0, 3, None);
    let (_, edge_sem) = mount_scene(&edge_menu, viewport, edge_menu.focused_item());
    let edge_root = edge_sem.find(ID_MENU).unwrap().bounds;
    let edge_sub = edge_sem.find(ID_SUBMENU).unwrap().bounds;
    assert!(edge_root.x + edge_root.width <= viewport.width - 12.0);
    assert!(edge_root.y + edge_root.height <= viewport.height - 12.0);
    assert!(
        edge_sub.x + edge_sub.width <= edge_root.x,
        "submenu should flip to the left of root menu near right viewport edge"
    );
    assert!(edge_sub.x >= 12.0);
    assert!(edge_sub.y + edge_sub.height <= viewport.height - 12.0);
}

#[test]
fn context_menu_width_fits_without_clipping_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut menu = sample_menu();
    menu.open_at(Point { x: 30.4, y: 20.0 });
    menu.open_submenu_with_polygon(0, 3, None);
    let viewport = Size {
        width: 520.0,
        height: 360.0,
    };

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let root_w = context_menu_width(menu.items(), &tokens, &mut engine, scale);
        let sub_items = match &menu.items()[3].kind {
            MenuItemKind::Submenu { items, .. } => items.as_slice(),
            _ => unreachable!(),
        };
        let sub_w = context_menu_width(sub_items, &tokens, &mut engine, scale);

        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), menu.focused_item());
        mount_context_menu(
            &mut tree,
            &menu,
            |id| if id == ID_SUBMENU { sub_w } else { root_w },
            viewport,
            &tokens,
        );
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        for label in menu
            .items()
            .iter()
            .chain(sub_items.iter())
            .map(|item| item.label.as_ref())
        {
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
                .expect("menu item label drawn");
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

#[test]
fn long_submenu_clips_rows_and_keeps_keyboard_focus_visible_after_wheel_scroll() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 360.0,
        height: 180.0,
    };
    let region = Rect {
        x: 0.0,
        y: 0.0,
        width: viewport.width,
        height: viewport.height,
    };
    let opener = NodeId(90);
    let first = NodeId(100);
    let last = NodeId(109);
    let mut menu = ContextMenu::new(
        ID_MENU,
        [MenuItem::submenu(
            opener,
            ID_SUBMENU,
            "More",
            (100..110).map(|id| MenuItem::action(NodeId(id), format!("Command {id}"))),
        )],
    );
    menu.open_at(Point { x: 12.0, y: 12.0 });
    let key = |key| InputEvent::KeyDown {
        key,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    menu.handle_event(&key(Key::ArrowRight), region);
    let mount = |menu: &ContextMenu| {
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), menu.focused_item());
        mount_context_menu(&mut tree, menu, |_| 120.0, viewport, &tokens);
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        assert_eq!(
            semantics.find(ID_MENU).unwrap().children,
            [opener, ID_SUBMENU]
        );
        assert_eq!(
            semantics.find(opener).unwrap().has_popup,
            Some(PopupKind::Menu)
        );
        (tree, semantics)
    };

    let (tree, semantics) = mount(&menu);
    let popup = tree.bounds_of(ID_SUBMENU).unwrap();
    assert_eq!(tree.visible_bounds_of(first), tree.bounds_of(first));
    assert!(tree.visible_bounds_of(last).is_none());
    assert_eq!(semantics.find(last).unwrap().bounds.height, 0.0);
    assert_eq!(
        tree.hit_test(Point {
            x: popup.x + 12.0,
            y: popup.y + popup.height + 1.0
        }),
        None
    );

    let wheel = InputEvent::PointerWheel {
        delta_x: 0.0,
        delta_y: -1000.0,
        target: Some(first),
    };
    let effects = handle_context_menu_event(&tree, &mut menu, &wheel, region, &tokens);
    assert!(effects.contains(&Effect::RequestRedraw));
    let (tree, _) = mount(&menu);
    assert!(tree.visible_bounds_of(first).is_none());
    assert_eq!(tree.visible_bounds_of(last), tree.bounds_of(last));

    handle_context_menu_event(&tree, &mut menu, &key(Key::Home), region, &tokens);
    let (tree, _) = mount(&menu);
    assert_eq!(menu.focused_item(), Some(first));
    assert_eq!(tree.visible_bounds_of(first), tree.bounds_of(first));

    handle_context_menu_event(&tree, &mut menu, &key(Key::End), region, &tokens);
    let (tree, _) = mount(&menu);
    assert_eq!(menu.focused_item(), Some(last));
    assert_eq!(tree.visible_bounds_of(last), tree.bounds_of(last));
}
