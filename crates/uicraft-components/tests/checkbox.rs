use uicraft::prelude::*;
use uicraft_components::{
    checkbox::{checkbox_part, checkbox_style, measure_checkbox_width},
    tokens::GeistTokens,
};

#[test]
fn geist_checkbox_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = checkbox_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::HOVER | PartStateFlags::PRESSED),
            ("checked", PartStateFlags::CHECKED),
            (
                "indeterminate",
                PartStateFlags::CHECKED | PartStateFlags::INDETERMINATE,
            ),
        ] {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(background)) = resolved.background else {
                panic!("{theme} {state} must have a solid background");
            };
            assert!(
                meets_wcag(tokens.fg, background, WcagLevel::AaNormal),
                "{theme} {state} label contrast ({:.2}:1)",
                contrast_ratio(tokens.fg, background)
            );
            if let Some((r, g, b)) = resolved.text_color {
                let style_fg = Color::from_rgb8(r, g, b);
                assert!(
                    meets_wcag(style_fg, background, WcagLevel::AaNormal),
                    "{theme} {state} style text contrast ({:.2}:1)",
                    contrast_ratio(style_fg, background)
                );
            }
            assert!(
                meets_wcag(tokens.fg_muted, background, WcagLevel::UiComponent),
                "{theme} {state} unchecked box border vs surface ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, background)
            );
            assert!(
                meets_wcag(tokens.fg_muted, tokens.surface, WcagLevel::UiComponent),
                "{theme} {state} unchecked box border vs box well ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, tokens.surface)
            );
            assert!(
                meets_wcag(tokens.primary_bg, background, WcagLevel::UiComponent),
                "{theme} {state} checked indicator fill vs surface ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, background)
            );
        }

        assert!(
            meets_wcag(tokens.primary_fg, tokens.primary_bg, WcagLevel::AaNormal),
            "{theme} checkmark/minus contrast ({:.2}:1)",
            contrast_ratio(tokens.primary_fg, tokens.primary_bg)
        );

        let focused =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let ring = focused.focus_ring_color.expect("checkbox focus ring");
        assert!(
            meets_wcag(ring, tokens.surface, WcagLevel::UiComponent),
            "{theme} focus ring vs surface ({:.2}:1)",
            contrast_ratio(ring, tokens.surface)
        );
        assert!(
            meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} focus ring vs canvas ({:.2}:1)",
            contrast_ratio(ring, tokens.canvas)
        );
    }
}

#[test]
fn checkbox_renders_unchecked_checked_indeterminate_and_disabled_states() {
    let tokens = GeistTokens::default();
    let bounds = Rect {
        x: 16.0,
        y: 20.0,
        width: 180.0,
        height: 32.0,
    };
    let expected_box = Rect {
        x: bounds.x + f64::from(tokens.pad_x),
        y: bounds.y + (bounds.height - f64::from(tokens.icon_size)) * 0.5,
        width: f64::from(tokens.icon_size),
        height: f64::from(tokens.icon_size),
    };
    let viewport = Size {
        width: 240.0,
        height: 100.0,
    };

    let render = |cb: &Checkbox, label: &'static str| {
        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            checkbox_part(cb, label, tokens.control_layout(180.0), &tokens),
            bounds,
        );
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(cb.id()));
        (tree, semantics, scene)
    };

    // Unchecked
    let unchecked = Checkbox::new(NodeId(1), CheckedState::Unchecked);
    let (tree, semantics, scene) = render(&unchecked, "Accept terms");
    assert_eq!(tree.cursor_for(Some(NodeId(1))), CursorIcon::Pointer);
    let node = semantics.find(NodeId(1)).unwrap();
    assert_eq!(node.role, Role::CheckBox);
    assert_eq!(node.checked, Some(CheckedState::Unchecked));
    assert!(!node.disabled);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == expected_box && *radius == 4.0 && *color == tokens.surface)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, radius, width, color }
            if *rect == expected_box && *radius == 4.0 && *width == 1.5 && *color == tokens.fg_muted)
    }));
    assert!(
        !scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "Accept terms"
                && !text.contains("[ ]")
                && style.overflow == TextOverflow::Ellipsis
                && style.rgb == GeistTokens::rgb(tokens.fg))
    }));

    // Checked
    let checked = Checkbox::new(NodeId(2), CheckedState::Checked);
    let (_, semantics, scene) = render(&checked, "Accept terms");
    let node = semantics.find(NodeId(2)).unwrap();
    assert_eq!(node.checked, Some(CheckedState::Checked));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == expected_box && *radius == 4.0 && *color == tokens.primary_bg)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawSvg { rect, color, .. }
            if *rect == expected_box && *color == tokens.primary_fg)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "Accept terms" && !text.contains("[x]"))
    }));

    // Indeterminate
    let mixed = Checkbox::new(NodeId(3), CheckedState::Indeterminate);
    let (_, semantics, scene) = render(&mixed, "Select all");
    let node = semantics.find(NodeId(3)).unwrap();
    assert_eq!(node.checked, Some(CheckedState::Indeterminate));
    let expected_bar = Rect {
        x: expected_box.x + 4.0,
        y: expected_box.y + 7.0,
        width: 8.0,
        height: 2.0,
    };
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == expected_box && *radius == 4.0 && *color == tokens.primary_bg)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == expected_bar && *radius == 1.0 && *color == tokens.primary_fg)
    }));
    assert!(
        !scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "Select all" && !text.contains("[-]"))
    }));

    // Disabled (checked)
    let disabled = Checkbox::new(NodeId(4), CheckedState::Checked).with_disabled(true);
    let (tree, semantics, scene) = render(&disabled, "Read-only lock");
    assert_eq!(tree.cursor_for(Some(NodeId(4))), CursorIcon::NotAllowed);
    let node = semantics.find(NodeId(4)).unwrap();
    assert_eq!(node.role, Role::CheckBox);
    assert_eq!(node.checked, Some(CheckedState::Checked));
    assert!(node.disabled);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == bounds && *color == tokens.surface_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == expected_box && *color == tokens.border_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawSvg { rect, color, .. }
            if *rect == expected_box && *color == tokens.fg_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "Read-only lock" && style.rgb == GeistTokens::rgb(tokens.fg_disabled))
    }));
}

#[test]
fn measure_checkbox_width_fits_label_on_one_line_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let checkbox = Checkbox::new(NodeId(1), CheckedState::Indeterminate);
    let label = "Format on save";
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 320.0,
        height: 120.0,
    };

    for scale in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
        let width = measure_checkbox_width(label, &tokens, &mut engine, scale);
        for x in [10.0, 10.25, 10.5, 10.75] {
            let bounds = Rect {
                x,
                y: 16.0,
                width,
                height: f64::from(tokens.ctrl_height),
            };
            let mut tree = UnstyledTree::default();
            tree.add_overlay(
                checkbox_part(
                    &checkbox,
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
                .expect("checkbox label");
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
            assert_eq!(fitted_glyphs, full_glyphs, "scale {scale} at x={x}");
        }
    }
}
