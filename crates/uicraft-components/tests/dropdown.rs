use uicraft::prelude::*;
use uicraft_components::{
    dropdown::{
        dropdown_item_style, dropdown_menu_style, dropdown_menu_width, dropdown_trigger_part,
        dropdown_trigger_size, dropdown_trigger_style, handle_dropdown_event, mount_dropdown_menu,
    },
    tokens::GeistTokens,
};

const ID_TRIGGER: NodeId = NodeId(10);
const ID_MENU: NodeId = NodeId(11);
const ITEM_IDS: [NodeId; 4] = [NodeId(12), NodeId(13), NodeId(14), NodeId(15)];

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_dropdown() -> Dropdown {
    Dropdown::new(
        ID_TRIGGER,
        ID_MENU,
        [
            DropdownItem {
                id: ITEM_IDS[0],
                label: "Edit".into(),
                disabled: false,
            },
            DropdownItem {
                id: ITEM_IDS[1],
                label: "Duplicate".into(),
                disabled: false,
            },
            DropdownItem {
                id: ITEM_IDS[2],
                label: "Archive".into(),
                disabled: true,
            },
            DropdownItem {
                id: ITEM_IDS[3],
                label: "Delete".into(),
                disabled: false,
            },
        ],
        TimerId(1),
    )
}

#[test]
fn dropdown_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let menu_panel = dropdown_menu_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(menu_bg)) = menu_panel.background else {
            panic!("{theme} dropdown menu must have a solid background");
        };
        assert_eq!(menu_panel.border_color, Some(tokens.border_strong));
        assert_eq!(menu_panel.border_width, Some(1.0));

        let trigger_style = dropdown_trigger_style(&tokens);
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
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} trigger {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("trigger text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} trigger {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert_eq!(
                resolved.border_color,
                Some(tokens.border),
                "{theme} {state} border"
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("trigger focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, tokens.surface, WcagLevel::UiComponent),
                    "{theme} trigger focus ring vs surface ({:.2}:1)",
                    contrast_ratio(ring, tokens.surface)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} trigger focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let trigger_disabled = trigger_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::OPEN | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            trigger_disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(trigger_disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            trigger_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(trigger_disabled.focus_ring_width, Some(0.0));

        let item_style = dropdown_item_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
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
        [parts.dropdown.base]
        bg = "#121212"
        text_color = "#fafafa"

        [parts.dropdown_menu.base]
        bg = "#101010"
        border_width = 1
        border_color = "#737373"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_trig = dropdown_trigger_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_trig.background,
        Some(Background::Solid(Color::from_rgb8(0x12, 0x12, 0x12)))
    );
    let custom_menu = dropdown_menu_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_menu.background,
        Some(Background::Solid(Color::from_rgb8(0x10, 0x10, 0x10)))
    );
}

#[test]
fn dropdown_mounts_wai_aria_flips_clamps_and_handles_disabled_and_focus_ring() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut dd = sample_dropdown();
    let trigger_size = dropdown_trigger_size("Actions", &tokens, &mut engine, 1.0);
    let menu_width = dropdown_menu_width(&dd, &tokens, &mut engine, 1.0).max(trigger_size.width);

    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };
    let anchor = Rect {
        x: 120.0,
        y: 120.0,
        width: trigger_size.width,
        height: trigger_size.height,
    };

    let mount_scene = |dd: &Dropdown, anc: Rect, width: f64, vp: Size, focused: Option<NodeId>| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), focused);
        tree.add_overlay(
            dropdown_trigger_part(
                dd,
                ID_TRIGGER,
                "Actions",
                tokens.control_layout(anc.width as f32),
                &tokens,
            )
            .z_index(1),
            anc,
        );
        mount_dropdown_menu(&mut tree, dd, "Actions", anc, width, vp, &tokens);
        tree.compute_layout(vp);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics)
    };

    // 1. Closed state.
    let (closed_tree, closed_sem) = mount_scene(&dd, anchor, menu_width, viewport, None);
    let closed_trig = closed_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(closed_trig.role, Role::Button);
    assert_eq!(closed_trig.label, "Actions");
    assert_eq!(closed_trig.expanded, Some(false));
    assert!(closed_trig.controls.is_empty());
    assert!(!closed_trig.disabled);
    assert!(closed_tree.bounds_of(ID_MENU).is_none());
    assert!(closed_sem.find(ID_MENU).is_none());

    // 2. Disabled state.
    let disabled_dd = sample_dropdown().with_disabled(true);
    let (dis_tree, dis_sem) = mount_scene(&disabled_dd, anchor, menu_width, viewport, None);
    let dis_trig = dis_sem.find(ID_TRIGGER).unwrap();
    assert!(dis_trig.disabled);
    assert_eq!(dis_trig.expanded, Some(false));
    assert_eq!(
        dis_tree.cursor_for(Some(ID_TRIGGER)),
        CursorIcon::NotAllowed
    );
    assert!(dis_sem.find(ID_MENU).is_none());

    // 3. Open state.
    dd.open(false);
    let (mut open_tree, open_sem) =
        mount_scene(&dd, anchor, menu_width, viewport, dd.focused_item());
    let open_trig = open_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(open_trig.expanded, Some(true));
    assert_eq!(open_trig.controls, [ID_MENU]);

    let menu = open_sem.find(ID_MENU).unwrap();
    assert_eq!(menu.role, Role::Menu);
    assert_eq!(menu.label, "Actions");
    assert_eq!(menu.set_size, Some(4));
    assert_eq!(menu.children, ITEM_IDS);
    assert_eq!(menu.bounds.x, anchor.x);
    assert!(menu.bounds.y > anchor.y + anchor.height);

    for (idx, &id) in ITEM_IDS.iter().enumerate() {
        let item = open_sem.find(id).unwrap();
        assert_eq!(item.role, Role::MenuItem);
        assert_eq!(item.pos_in_set, Some(idx + 1));
        assert_eq!(item.set_size, Some(4));
        assert_eq!(item.disabled, idx == 2);
    }

    let center = |rect: Rect| Point {
        x: rect.x + rect.width * 0.5,
        y: rect.y + rect.height * 0.5,
    };
    assert_eq!(open_tree.cursor_for(Some(ID_TRIGGER)), CursorIcon::Pointer);
    assert_eq!(open_tree.cursor_for(Some(ID_MENU)), CursorIcon::Default);
    assert_eq!(open_tree.cursor_for(Some(ITEM_IDS[0])), CursorIcon::Pointer);
    assert_eq!(
        open_tree.cursor_for(Some(ITEM_IDS[2])),
        CursorIcon::NotAllowed
    );
    assert_eq!(
        open_tree.hit_test(center(open_sem.find(ITEM_IDS[2]).unwrap().bounds)),
        Some(ITEM_IDS[2])
    );

    // Focus ring paints on the focused menu item, and stays visible during keyboard press.
    let first_bounds = open_sem.find(ITEM_IDS[0]).unwrap().bounds;
    let mut scene = Scene::new();
    open_tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, rect, .. }
            if *width == 2.0 && *color == tokens.ring && rect.width < first_bounds.width)
    }));

    dd.handle_event(
        &InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(10),
    );
    assert!(dd.is_item_pressed(ITEM_IDS[0]));
    let (mut pressed_tree, _) = mount_scene(&dd, anchor, menu_width, viewport, dd.focused_item());
    let mut pressed_scene = Scene::new();
    pressed_tree.paint(&mut PaintCx::new(viewport, &mut pressed_scene), None);
    assert!(pressed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == tokens.ring)
    }));

    // 4. Auto-flip above near bottom edge & clamp horizontally near right edge.
    let edge_anchor = Rect {
        x: viewport.width - 60.0,
        y: viewport.height - 48.0,
        width: trigger_size.width,
        height: trigger_size.height,
    };
    let (_, edge_sem) = mount_scene(&dd, edge_anchor, menu_width, viewport, dd.focused_item());
    let flipped = edge_sem.find(ID_MENU).unwrap().bounds;
    assert!(flipped.y + flipped.height < edge_anchor.y);
    assert!(flipped.x + flipped.width <= viewport.width - 12.0);
    assert!(flipped.x >= 12.0);

    // 5. Narrow viewport clamps menu width and paints ellipsis labels.
    let long_dd = {
        let mut d = Dropdown::new(
            ID_TRIGGER,
            ID_MENU,
            [DropdownItem {
                id: ITEM_IDS[0],
                label: "A very long dropdown menu item label for ellipsis testing".into(),
                disabled: false,
            }],
            TimerId(2),
        );
        d.open(false);
        d
    };
    let narrow_vp = Size {
        width: 120.0,
        height: 240.0,
    };
    let narrow_width = dropdown_menu_width(&long_dd, &tokens, &mut engine, 1.0);
    let (mut narrow_tree, narrow_sem) = mount_scene(
        &long_dd,
        Rect {
            x: 16.0,
            y: 16.0,
            width: 80.0,
            height: 32.0,
        },
        narrow_width,
        narrow_vp,
        long_dd.focused_item(),
    );
    let narrow_menu = narrow_sem.find(ID_MENU).unwrap().bounds;
    assert_eq!(narrow_menu.width, 96.0);
    let mut narrow_scene = Scene::new();
    narrow_tree.paint(&mut PaintCx::new(narrow_vp, &mut narrow_scene), None);
    assert!(narrow_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { style, .. } if style.overflow == TextOverflow::Ellipsis)
    }));
}

#[test]
fn dropdown_clips_long_menus_and_keeps_keyboard_focus_visible() {
    let tokens = GeistTokens::default();
    let mut dropdown = Dropdown::new(
        ID_TRIGGER,
        ID_MENU,
        (0..10).map(|index: u64| DropdownItem {
            id: NodeId(100 + index),
            label: format!("Action {index}"),
            disabled: index == 9,
        }),
        TimerId(1),
    );
    let viewport = Size {
        width: 240.0,
        height: 180.0,
    };
    let anchor = Rect {
        x: 25.0,
        y: 75.0,
        width: 90.0,
        height: 32.0,
    };
    let mount = |dropdown: &Dropdown| {
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), dropdown.focused_item());
        tree.add_overlay(
            dropdown_trigger_part(dropdown, ID_TRIGGER, "Actions", Default::default(), &tokens),
            anchor,
        );
        mount_dropdown_menu(
            &mut tree,
            dropdown,
            "Actions",
            anchor,
            anchor.width,
            viewport,
            &tokens,
        );
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
        tree
    };
    let [first, last] = [NodeId(100), NodeId(109)];
    dropdown.open(false);
    let top = mount(&dropdown);
    let popup = top.bounds_of(ID_MENU).unwrap();
    assert!(popup.y >= 12.0 && popup.y + popup.height <= viewport.height - 12.0);
    assert_eq!(top.visible_bounds_of(first), top.bounds_of(first));
    assert!(top.visible_bounds_of(last).is_none());

    let wheel = InputEvent::PointerWheel {
        target: Some(first),
        delta_x: 0.0,
        delta_y: -64.0,
    };
    assert!(
        handle_dropdown_event(&top, &mut dropdown, &wheel, Timestamp(1), &tokens)
            .contains(&Effect::RequestRedraw)
    );
    let scrolled = mount(&dropdown);
    assert_eq!(dropdown.focused_item(), Some(first));
    assert!(scrolled.visible_bounds_of(first).is_none());
    let partly_visible = scrolled.visible_bounds_of(NodeId(103)).unwrap();
    assert!(partly_visible.height < f64::from(tokens.ctrl_height));
    assert_ne!(
        scrolled.hit_test(Point {
            x: partly_visible.x + 2.0,
            y: popup.y + popup.height + 1.0
        }),
        Some(NodeId(103))
    );

    let end = InputEvent::KeyDown {
        key: Key::End,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    handle_dropdown_event(&scrolled, &mut dropdown, &end, Timestamp(2), &tokens);
    let bottom = mount(&dropdown);
    assert_eq!(dropdown.focused_item(), Some(last));
    assert_eq!(bottom.visible_bounds_of(last), bottom.bounds_of(last));
    assert!(
        bottom
            .semantics_tree()
            .find(last)
            .unwrap()
            .focusable_when_disabled
    );

    dropdown.close(true);
    dropdown.open(false);
    let reopened = mount(&dropdown);
    assert_eq!(dropdown.focused_item(), Some(first));
    assert_eq!(reopened.visible_bounds_of(first), reopened.bounds_of(first));
}

#[test]
fn dropdown_trigger_and_menu_fit_without_clipping_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut dd = sample_dropdown();
    dd.open(false);
    let viewport = Size {
        width: 360.0,
        height: 260.0,
    };
    let item_resolved = dropdown_item_style(&tokens).resolve(&PartState::new());
    let item_text_style = TextStyle::new(
        item_resolved.font_size.unwrap_or(tokens.font_size),
        GeistTokens::rgb(tokens.fg),
    )
    .line_height(tokens.line_height / tokens.font_size.max(1.0))
    .overflow(TextOverflow::Ellipsis);

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let trig_size = dropdown_trigger_size("Actions", &tokens, &mut engine, scale);
        let menu_width = dropdown_menu_width(&dd, &tokens, &mut engine, scale);
        assert!(trig_size.width > 0.0 && trig_size.height == f64::from(tokens.ctrl_height));

        let trigger = Rect {
            x: 30.4,
            y: 20.0,
            width: trig_size.width,
            height: trig_size.height,
        };
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), dd.focused_item());
        tree.add_overlay(
            dropdown_trigger_part(
                &dd,
                ID_TRIGGER,
                "Actions",
                tokens.control_layout(trig_size.width as f32),
                &tokens,
            ),
            trigger,
        );
        mount_dropdown_menu(
            &mut tree,
            &dd,
            "Actions",
            trigger,
            menu_width.max(trig_size.width),
            viewport,
            &tokens,
        );
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        for item in dd.items() {
            let (rect, text, style, align) = scene
                .commands()
                .iter()
                .find_map(|cmd| match cmd {
                    DrawCmd::DrawText {
                        rect,
                        text,
                        style,
                        align,
                    } if text.as_ref() == item.label => {
                        Some((*rect, text.as_ref(), *style, *align))
                    }
                    _ => None,
                })
                .expect("menu item label drawn");
            assert_eq!(style.overflow, item_text_style.overflow);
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
