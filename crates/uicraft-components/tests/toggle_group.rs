use uicraft::prelude::*;
use uicraft_components::{
    toggle_group::{
        measure_toggle_group_item_width, toggle_group_container_part, toggle_group_container_style,
        toggle_group_item_part, toggle_group_item_style,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_toggle_group_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let container = toggle_group_container_style(&tokens).resolve(&PartState::new());
        assert_eq!(
            container.background,
            Some(Background::Solid(tokens.surface)),
            "{theme} container background"
        );
        assert_eq!(
            container.border_width,
            Some(1.0),
            "{theme} container border"
        );
        assert_eq!(
            container.border_color,
            Some(tokens.border),
            "{theme} container border color"
        );

        let style = toggle_group_item_style(&tokens);
        let resting = style.resolve(&PartState::new());
        let Some(Background::Solid(resting_bg)) = resting.background else {
            panic!("{theme} resting must have a solid background");
        };

        for (state, flags, expect_checked) in [
            ("resting", PartStateFlags::NONE, false),
            ("hover", PartStateFlags::HOVER, false),
            ("pressed", PartStateFlags::PRESSED, false),
            ("checked", PartStateFlags::CHECKED, true),
            (
                "checked+hover",
                PartStateFlags::CHECKED | PartStateFlags::HOVER,
                true,
            ),
            (
                "checked+pressed",
                PartStateFlags::CHECKED | PartStateFlags::PRESSED,
                true,
            ),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE, false),
            (
                "checked+focus-visible",
                PartStateFlags::CHECKED | PartStateFlags::FOCUS_VISIBLE,
                true,
            ),
        ] {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(background)) = resolved.background else {
                panic!("{theme} {state} must have a solid background");
            };
            let (r, g, b) = resolved
                .text_color
                .unwrap_or_else(|| panic!("{theme} {state} must have a text color"));
            let text_color = Color::from_rgb8(r, g, b);
            assert!(
                meets_wcag(text_color, background, WcagLevel::AaNormal),
                "{theme} {state} text contrast ({:.2}:1)",
                contrast_ratio(text_color, background)
            );

            if expect_checked {
                assert_eq!(
                    text_color, tokens.primary_fg,
                    "{theme} {state} toggled-on text color must stay primary_fg"
                );
                assert_ne!(
                    background, resting_bg,
                    "{theme} {state} toggled-on fill must differ visibly from resting"
                );
                assert!(
                    meets_wcag(background, resting_bg, WcagLevel::UiComponent),
                    "{theme} {state} toggled-on vs resting contrast ({:.2}:1)",
                    contrast_ratio(background, resting_bg)
                );
                assert!(
                    meets_wcag(background, tokens.surface, WcagLevel::UiComponent),
                    "{theme} {state} toggled-on vs container surface contrast ({:.2}:1)",
                    contrast_ratio(background, tokens.surface)
                );
                assert!(
                    meets_wcag(background, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} {state} toggled-on vs canvas contrast ({:.2}:1)",
                    contrast_ratio(background, tokens.canvas)
                );
            }
            assert_eq!(
                resolved.font_bold, resting.font_bold,
                "{theme} {state} weight"
            );
            assert_eq!(
                resolved.border_color, resting.border_color,
                "{theme} {state} border"
            );

            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("toggle group focus ring");
                assert!(
                    meets_wcag(ring, tokens.surface, WcagLevel::UiComponent),
                    "{theme} {state} focus ring vs surface ({:.2}:1)",
                    contrast_ratio(ring, tokens.surface)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} {state} focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        for (state, flags) in [
            ("disabled", PartStateFlags::DISABLED),
            (
                "checked+disabled",
                PartStateFlags::CHECKED | PartStateFlags::DISABLED,
            ),
            (
                "checked+selected+disabled",
                PartStateFlags::CHECKED | PartStateFlags::SELECTED | PartStateFlags::DISABLED,
            ),
        ] {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(
                resolved.background,
                Some(Background::Solid(tokens.surface_disabled)),
                "{theme} {state} disabled background"
            );
            assert_eq!(
                resolved.border_color,
                Some(tokens.border_disabled),
                "{theme} {state} disabled border"
            );
            assert_eq!(
                resolved.text_color,
                Some(GeistTokens::rgb(tokens.fg_disabled)),
                "{theme} {state} disabled text"
            );
            assert_eq!(
                resolved.font_bold,
                Some(false),
                "{theme} {state} disabled weight"
            );
        }
    }
}

#[test]
fn toggle_group_renders_group_container_pressed_disabled_items_with_constant_labels() {
    let tokens = GeistTokens::default();
    let group_id = NodeId(10);
    let ids = [NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
    let labels = ["Bold", "Italic", "Strike", "Underline"];
    let mut group = ToggleGroup::new(
        group_id,
        [
            ToggleGroupItem {
                id: ids[0],
                label: labels[0].into(),
                disabled: false,
            },
            ToggleGroupItem {
                id: ids[1],
                label: labels[1].into(),
                disabled: false,
            },
            ToggleGroupItem {
                id: ids[2],
                label: labels[2].into(),
                disabled: true,
            },
            ToggleGroupItem {
                id: ids[3],
                label: labels[3].into(),
                disabled: false,
            },
        ],
        SelectionMode::Multiple,
        Orientation::Horizontal,
    );

    let item_bounds = |idx: usize| Rect {
        x: 20.0 + idx as f64 * 88.0,
        y: 24.0,
        width: 80.0,
        height: f64::from(tokens.ctrl_height),
    };
    let group_bounds = Rect {
        x: 16.0,
        y: 20.0,
        width: 352.0,
        height: f64::from(tokens.ctrl_height) + 8.0,
    };
    let viewport = Size {
        width: 400.0,
        height: 120.0,
    };

    let render = |group: &ToggleGroup| {
        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            toggle_group_container_part(
                group,
                "Text formatting",
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(group_bounds.width as f32),
                        height: taffy::Dimension::length(group_bounds.height as f32),
                    },
                    ..Default::default()
                },
                &tokens,
            ),
            group_bounds,
        );
        for (idx, (&id, label)) in ids.iter().zip(labels).enumerate() {
            tree.add_overlay_child(
                group_id,
                toggle_group_item_part(group, id, label, tokens.control_layout(80.0), &tokens),
                item_bounds(idx),
            );
        }
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        (tree, semantics, scene)
    };

    let (tree, semantics, scene) = render(&group);
    let group_node = semantics.find(group_id).unwrap();
    assert_eq!(group_node.role, Role::Group);
    assert_eq!(group_node.label, "Text formatting");
    assert_eq!(group_node.orientation, Some(Orientation::Horizontal));
    assert_eq!(group_node.children, ids);

    assert_eq!(tree.cursor_for(Some(ids[0])), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ids[2])), CursorIcon::NotAllowed);

    for (idx, (&id, label)) in ids.iter().zip(labels).enumerate() {
        let node = semantics.find(id).unwrap();
        assert_eq!(node.role, Role::Button);
        assert_eq!(node.label, label);
        assert_eq!(node.pressed, Some(CheckedState::Unchecked));
        assert_eq!(node.disabled, idx == 2);
    }

    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == group_bounds && *color == tokens.surface)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == item_bounds(0) && *color == tokens.surface_elevated)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == item_bounds(2) && *color == tokens.surface_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if *rect == item_bounds(2)
                && text.as_ref() == "Strike"
                && !style.bold
                && style.rgb == GeistTokens::rgb(tokens.fg_disabled))
    }));

    // Live press before release paints surface_pressed without changing aria-pressed.
    group.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(ids[0]),
    });
    assert!(group.is_item_active_press(ids[0]));
    assert!(!group.is_pressed(ids[0]));
    let (_, _, live_press_scene) = render(&group);
    assert!(live_press_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == item_bounds(0) && *color == tokens.surface_pressed)
    }));

    // Release toggles Bold ON, and toggling Underline ON keeps both toggled with constant labels.
    group.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(ids[0]),
    });
    group.toggle(ids[3]);
    let (_, on_sem, on_scene) = render(&group);
    for (idx, color_match) in [(0, true), (1, false), (3, true)] {
        let node = on_sem.find(ids[idx]).unwrap();
        assert_eq!(node.label, labels[idx]);
        assert_eq!(
            node.pressed,
            Some(if color_match {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            })
        );
    }
    assert!(on_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == item_bounds(0) && *color == tokens.primary_bg)
    }));
    assert!(on_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if *rect == item_bounds(0)
                && text.as_ref() == "Bold"
                && !style.bold
                && style.rgb == GeistTokens::rgb(tokens.primary_fg))
    }));
    assert!(on_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == item_bounds(3) && *color == tokens.primary_bg)
    }));
}

#[test]
fn measure_toggle_group_item_width_fits_label_on_one_line_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let label = "Underline";
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 320.0,
        height: 120.0,
    };

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let width = measure_toggle_group_item_width(label, &tokens, &mut engine, scale);
        for toggled in [false, true] {
            let mut group = ToggleGroup::new(
                NodeId(10),
                [ToggleGroupItem {
                    id: NodeId(1),
                    label: label.into(),
                    disabled: false,
                }],
                SelectionMode::Multiple,
                Orientation::Horizontal,
            );
            if toggled {
                group.toggle(NodeId(1));
            }
            for x in [10.0, 10.25, 10.5, 10.75] {
                let bounds = Rect {
                    x,
                    y: 16.0,
                    width,
                    height: f64::from(tokens.ctrl_height),
                };
                let mut tree = UnstyledTree::default();
                tree.add_overlay(
                    toggle_group_container_part(
                        &group,
                        "Format",
                        tokens.control_layout(width as f32),
                        &tokens,
                    ),
                    bounds,
                );
                tree.add_overlay_child(
                    NodeId(10),
                    toggle_group_item_part(
                        &group,
                        NodeId(1),
                        label,
                        tokens.control_layout(width as f32),
                        &tokens,
                    ),
                    bounds,
                );
                tree.compute_layout(viewport);
                let mut scene = Scene::new();
                tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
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
                    .expect("toggle group item label");
                assert_eq!(
                    engine.line_metrics(rect, text, style, align, scale).len(),
                    1
                );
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
                assert_eq!(
                    fitted_glyphs, full_glyphs,
                    "toggled={toggled} scale={scale} at x={x}"
                );
            }
        }
    }
}
