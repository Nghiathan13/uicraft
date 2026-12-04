use uicraft::prelude::*;
use uicraft_components::{
    stepper::{
        measure_stepper_step_widths, mount_stepper, stepper_item_part, stepper_item_style,
        stepper_navigation_part,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_stepper_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = stepper_item_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("selected", PartStateFlags::SELECTED),
            (
                "selected+hover",
                PartStateFlags::SELECTED | PartStateFlags::HOVER,
            ),
            ("invalid", PartStateFlags::INVALID),
            (
                "selected+invalid",
                PartStateFlags::SELECTED | PartStateFlags::INVALID,
            ),
        ] {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(background)) = resolved.background else {
                panic!("{theme} {state} must have a solid background");
            };
            let (r, g, b) = resolved
                .text_color
                .unwrap_or_else(|| panic!("{theme} {state} must have a text color"));
            let fg = Color::from_rgb8(r, g, b);
            assert!(
                meets_wcag(fg, background, WcagLevel::AaNormal),
                "{theme} {state} step title contrast ({:.2}:1)",
                contrast_ratio(fg, background)
            );
            assert!(
                meets_wcag(tokens.fg, background, WcagLevel::AaNormal),
                "{theme} {state} fg vs bg contrast ({:.2}:1)",
                contrast_ratio(tokens.fg, background)
            );

            // Upcoming badge ring vs badge well & step surface
            assert!(
                meets_wcag(tokens.fg_muted, tokens.surface, WcagLevel::UiComponent),
                "{theme} {state} upcoming badge ring vs well ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, tokens.surface)
            );
            assert!(
                meets_wcag(tokens.fg_muted, background, WcagLevel::UiComponent),
                "{theme} {state} upcoming badge ring vs step bg ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, background)
            );
            assert!(
                meets_wcag(tokens.fg, tokens.surface, WcagLevel::AaNormal),
                "{theme} {state} upcoming numeral vs well ({:.2}:1)",
                contrast_ratio(tokens.fg, tokens.surface)
            );

            // Active / completed badge fill vs step surface & foreground inside badge
            assert!(
                meets_wcag(tokens.primary_bg, background, WcagLevel::UiComponent),
                "{theme} {state} active/completed badge vs step bg ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, background)
            );

            // Error badge fill vs step surface
            assert!(
                meets_wcag(tokens.danger, background, WcagLevel::UiComponent),
                "{theme} {state} error badge vs step bg ({:.2}:1)",
                contrast_ratio(tokens.danger, background)
            );

            if flags.contains(PartStateFlags::INVALID) {
                let border = resolved.border_color.expect("invalid border");
                assert_eq!(border, tokens.danger);
                assert!(
                    meets_wcag(border, background, WcagLevel::UiComponent),
                    "{theme} {state} invalid border vs bg ({:.2}:1)",
                    contrast_ratio(border, background)
                );
                assert!(
                    meets_wcag(border, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} {state} invalid border vs canvas ({:.2}:1)",
                    contrast_ratio(border, tokens.canvas)
                );
            } else {
                assert_eq!(resolved.border_color, Some(tokens.border));
            }
        }

        // Active / completed badge content
        assert!(
            meets_wcag(tokens.primary_fg, tokens.primary_bg, WcagLevel::AaNormal),
            "{theme} active/completed badge contrast ({:.2}:1)",
            contrast_ratio(tokens.primary_fg, tokens.primary_bg)
        );

        // Error badge content (`!` on `tokens.danger`)
        let error_fg = if contrast_ratio(tokens.primary_fg, tokens.danger)
            >= contrast_ratio(tokens.fg, tokens.danger)
        {
            tokens.primary_fg
        } else {
            tokens.fg
        };
        assert!(
            meets_wcag(error_fg, tokens.danger, WcagLevel::AaNormal),
            "{theme} error badge ! contrast ({:.2}:1)",
            contrast_ratio(error_fg, tokens.danger)
        );

        // Connector rail segments against canvas and surface
        for bg in [tokens.canvas, tokens.surface] {
            assert!(
                meets_wcag(tokens.primary_bg, bg, WcagLevel::UiComponent),
                "{theme} completed connector contrast ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, bg)
            );
            assert!(
                meets_wcag(tokens.border_active, bg, WcagLevel::UiComponent),
                "{theme} upcoming connector contrast ({:.2}:1)",
                contrast_ratio(tokens.border_active, bg)
            );
        }

        // Focus ring
        for flags in [
            PartStateFlags::FOCUS_VISIBLE,
            PartStateFlags::SELECTED | PartStateFlags::FOCUS_VISIBLE,
            PartStateFlags::INVALID | PartStateFlags::FOCUS_VISIBLE,
        ] {
            let focused = style.resolve(&PartState::new().with_flag(flags, true));
            let ring = focused.focus_ring_color.expect("stepper focus ring");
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

        // Disabled styling
        let disabled = style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
    }
}

#[test]
fn stepper_mounts_all_four_statuses_vector_badges_connectors_and_passes_aria_audit() {
    let tokens = GeistTokens::default();
    let nav_id = NodeId(10);
    let ids = [NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
    let mut stepper = Stepper::new(
        nav_id,
        vec![
            StepItem::new(ids[0], "Account"),
            StepItem::new(ids[1], "Billing"),
            StepItem::new(ids[2], "Workspace"),
            StepItem::new(ids[3], "Review").with_disabled(true),
        ],
        Orientation::Horizontal,
    );

    // Step 0 -> Completed, Step 1 -> Active, Step 2 -> Error, Step 3 -> Upcoming (disabled)
    stepper.next_step();
    stepper.mark_error(2);

    let mut engine = TextEngine::new();
    let widths = measure_stepper_step_widths(&stepper, &tokens, &mut engine, 1.0);
    let viewport = Size {
        width: 800.0,
        height: 160.0,
    };
    let mut tree = UnstyledTree::default();
    let nav_rect = mount_stepper(
        &mut tree,
        &stepper,
        "Deployment setup",
        Point { x: 20.0, y: 20.0 },
        &widths,
        &tokens,
    );
    assert!(nav_rect.width > widths.iter().sum::<f64>());
    assert_eq!(nav_rect.height, f64::from(tokens.ctrl_height));
    tree.compute_layout(viewport);

    // Cursor cues
    assert_eq!(tree.cursor_for(Some(ids[0])), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ids[1])), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ids[2])), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ids[3])), CursorIcon::NotAllowed);

    // Semantics audit
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    let nav = semantics.find(nav_id).unwrap();
    assert_eq!(nav.role, Role::Navigation);
    assert_eq!(nav.label, "Deployment setup");
    assert_eq!(nav.orientation, Some(Orientation::Horizontal));
    assert_eq!(nav.children, ids);

    let s0 = semantics.find(ids[0]).unwrap();
    assert_eq!(s0.role, Role::Button);
    assert!(!s0.current_step);
    assert!(!s0.disabled);
    assert_eq!(s0.pos_in_set, Some(1));
    assert_eq!(s0.set_size, Some(4));
    assert_eq!(s0.value_text.as_deref(), Some("completed"));
    assert!(s0.selected.is_none());

    let s1 = semantics.find(ids[1]).unwrap();
    assert!(s1.current_step);
    assert!(!s1.disabled);
    assert_eq!(s1.pos_in_set, Some(2));
    assert_eq!(s1.value_text.as_deref(), Some("current"));

    let s2 = semantics.find(ids[2]).unwrap();
    assert!(!s2.current_step);
    assert!(!s2.disabled);
    assert_eq!(s2.invalid, Some(InvalidState::True));
    assert_eq!(s2.value_text.as_deref(), Some("error"));

    let s3 = semantics.find(ids[3]).unwrap();
    assert!(s3.disabled);
    assert_eq!(s3.value_text.as_deref(), Some("upcoming"));

    // Paint and verify SVG checkmark, ! error badge, numerals, no raw ASCII "✓", and connector lines
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(ids[1]));
    assert!(
        scene.commands().iter().any(
            |cmd| matches!(cmd, DrawCmd::DrawSvg { color, .. } if *color == tokens.primary_fg)
        ),
        "completed step must paint SVG checkmark"
    );
    assert!(
        !scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('✓'))),
        "must not draw raw ASCII checkmark"
    );
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "2"))
    );
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "!"))
    );
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "4"))
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if rect.height == 2.0 && *color == tokens.primary_bg)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if rect.height == 2.0 && *color == tokens.border_active)
    }));

    // Verify active Error step in non-linear mode paints danger border and badge
    let mut err_stepper = Stepper::new(
        NodeId(50),
        vec![
            StepItem::new(NodeId(51), "Account"),
            StepItem::new(NodeId(52), "Workspace"),
        ],
        Orientation::Horizontal,
    );
    err_stepper.next_step();
    err_stepper.mark_error(1);
    let mut err_tree = UnstyledTree::default();
    let err_widths = measure_stepper_step_widths(&err_stepper, &tokens, &mut engine, 1.0);
    mount_stepper(
        &mut err_tree,
        &err_stepper,
        "Setup",
        Point::default(),
        &err_widths,
        &tokens,
    );
    err_tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&err_tree.semantics_tree()).is_empty());
    let mut err_scene = Scene::new();
    err_tree.paint(&mut PaintCx::new(viewport, &mut err_scene), None);
    assert!(err_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == tokens.danger)
    }));
    assert!(err_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if (rect.width - 18.0).abs() < 0.01 && *color == tokens.danger)
    }));

    // Verify standalone stepper_navigation_part & stepper_item_part backwards-compatibility
    let mut direct_tree = UnstyledTree::default();
    direct_tree.add_overlay(stepper_navigation_part(&err_stepper, "Setup"), nav_rect);
    for (i, step) in err_stepper.steps().iter().enumerate() {
        direct_tree.add_overlay_child(
            err_stepper.nav_id(),
            stepper_item_part(
                &err_stepper,
                i,
                step,
                tokens.control_layout(err_widths[i] as f32),
                &tokens,
            ),
            Rect {
                x: i as f64 * 120.0,
                y: 0.0,
                width: err_widths[i],
                height: 32.0,
            },
        );
    }
    direct_tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&direct_tree.semantics_tree()).is_empty());
}

#[test]
fn measure_stepper_step_widths_fits_titles_on_one_line_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let stepper = Stepper::new(
        NodeId(10),
        vec![
            StepItem::new(NodeId(1), "Account"),
            StepItem::new(NodeId(2), "Workspace"),
            StepItem::new(NodeId(3), "Review"),
        ],
        Orientation::Horizontal,
    );
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 500.0,
        height: 120.0,
    };

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let widths = measure_stepper_step_widths(&stepper, &tokens, &mut engine, scale);
        for x in [10.0, 10.25, 10.5, 10.75] {
            let mut tree = UnstyledTree::default();
            mount_stepper(
                &mut tree,
                &stepper,
                "Deployment setup",
                Point { x, y: 16.0 },
                &widths,
                &tokens,
            );
            tree.compute_layout(viewport);
            let mut scene = Scene::new();
            tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
            for step in stepper.steps() {
                let (rect, text, style, align) = scene
                    .commands()
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } if text.as_ref() == step.title => {
                            Some((*rect, text.as_ref(), *style, *align))
                        }
                        _ => None,
                    })
                    .expect("step title draw command");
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
                    "step '{}' clipped at scale={scale}, x={x}",
                    step.title
                );
            }
        }
    }
}
