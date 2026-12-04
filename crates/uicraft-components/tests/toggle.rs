use uicraft::prelude::*;
use uicraft_components::{
    toggle::{measure_toggle_width, toggle_part, toggle_style},
    tokens::GeistTokens,
};

#[test]
fn geist_toggle_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = toggle_style(&tokens);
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
                let ring = resolved.focus_ring_color.expect("toggle focus ring");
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
fn toggle_renders_unpressed_toggled_pressed_and_disabled_states_with_constant_label() {
    let tokens = GeistTokens::default();
    let bounds = Rect {
        x: 16.0,
        y: 20.0,
        width: 120.0,
        height: f64::from(tokens.ctrl_height),
    };
    let viewport = Size {
        width: 240.0,
        height: 100.0,
    };

    let render = |toggle: &ToggleButton, label: &'static str| {
        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            toggle_part(toggle, label, tokens.control_layout(120.0), &tokens),
            bounds,
        );
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        (tree, semantics, scene)
    };

    // Unpressed
    let mut toggle = ToggleButton::new(NodeId(1), false);
    let (tree, semantics, scene) = render(&toggle, "Word wrap");
    assert_eq!(tree.cursor_for(Some(NodeId(1))), CursorIcon::Pointer);
    let node = semantics.find(NodeId(1)).unwrap();
    assert_eq!(node.role, Role::Button);
    assert_eq!(node.label, "Word wrap");
    assert_eq!(node.pressed, Some(CheckedState::Unchecked));
    assert!(!node.disabled);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == bounds && *color == tokens.surface_elevated)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if *rect == bounds
                && text.as_ref() == "Word wrap"
                && !style.bold
                && style.rgb == GeistTokens::rgb(tokens.fg))
    }));

    // Live press while unpressed
    toggle.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(1)),
    });
    assert!(toggle.is_pressed());
    assert!(!toggle.is_toggled());
    let (_, _, pressed_scene) = render(&toggle, "Word wrap");
    assert!(pressed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == bounds && *color == tokens.surface_pressed)
    }));

    // Release -> Toggled ON (label remains "Word wrap")
    toggle.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(1)),
    });
    assert!(toggle.is_toggled());
    let (tree, semantics, on_scene) = render(&toggle, "Word wrap");
    assert_eq!(tree.cursor_for(Some(NodeId(1))), CursorIcon::Pointer);
    let node = semantics.find(NodeId(1)).unwrap();
    assert_eq!(node.role, Role::Button);
    assert_eq!(node.label, "Word wrap");
    assert_eq!(node.pressed, Some(CheckedState::Checked));
    assert!(!node.disabled);
    assert!(on_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == bounds && *color == tokens.primary_bg)
    }));
    assert!(on_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if *rect == bounds
                && text.as_ref() == "Word wrap"
                && !style.bold
                && style.rgb == GeistTokens::rgb(tokens.primary_fg))
    }));

    // Disabled (even when previously toggled on)
    let disabled = ToggleButton::new(NodeId(2), true).with_disabled(true);
    let (tree, semantics, disabled_scene) = render(&disabled, "Read-only");
    assert_eq!(tree.cursor_for(Some(NodeId(2))), CursorIcon::NotAllowed);
    let node = semantics.find(NodeId(2)).unwrap();
    assert_eq!(node.role, Role::Button);
    assert_eq!(node.label, "Read-only");
    assert_eq!(node.pressed, Some(CheckedState::Checked));
    assert!(node.disabled);
    assert!(disabled_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == bounds && *color == tokens.surface_disabled)
    }));
    assert!(disabled_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if *rect == bounds
                && text.as_ref() == "Read-only"
                && !style.bold
                && style.rgb == GeistTokens::rgb(tokens.fg_disabled))
    }));
}

#[test]
fn measure_toggle_width_fits_resting_and_toggled_label_on_one_line_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let label = "Word wrap";
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 320.0,
        height: 120.0,
    };

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let width = measure_toggle_width(label, &tokens, &mut engine, scale);
        for toggled in [false, true] {
            let toggle = ToggleButton::new(NodeId(1), toggled);
            for x in [10.0, 10.25, 10.5, 10.75] {
                let bounds = Rect {
                    x,
                    y: 16.0,
                    width,
                    height: f64::from(tokens.ctrl_height),
                };
                let mut tree = UnstyledTree::default();
                tree.add_overlay(
                    toggle_part(&toggle, label, tokens.control_layout(width as f32), &tokens),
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
                    .expect("toggle label");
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
