use uicraft::{behaviors::FocusItem, prelude::*};
use uicraft_components::{
    radio_group::{
        measure_radio_width, radio_group_container_part, radio_group_semantics, radio_item_part,
        radio_item_part_in_set, radio_item_style,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_radio_group_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = radio_item_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::HOVER | PartStateFlags::PRESSED),
            (
                "selected",
                PartStateFlags::SELECTED | PartStateFlags::CHECKED,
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
                "{theme} {state} unselected outer ring vs surface ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, background)
            );
            assert!(
                meets_wcag(tokens.fg_muted, tokens.surface, WcagLevel::UiComponent),
                "{theme} {state} unselected outer ring vs inner well ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, tokens.surface)
            );
            assert!(
                meets_wcag(tokens.primary_bg, background, WcagLevel::UiComponent),
                "{theme} {state} selected outer fill vs surface ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, background)
            );
        }

        assert!(
            meets_wcag(tokens.primary_fg, tokens.primary_bg, WcagLevel::AaNormal),
            "{theme} selected inner dot contrast ({:.2}:1)",
            contrast_ratio(tokens.primary_fg, tokens.primary_bg)
        );

        let focused =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let ring = focused.focus_ring_color.expect("radio focus ring");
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
fn radio_group_renders_selected_unselected_disabled_circles_and_passes_aria_audit() {
    let tokens = GeistTokens::default();
    let group_id = NodeId(10);
    let ids = [NodeId(1), NodeId(2), NodeId(3)];
    let group = RadioGroup::new(
        vec![
            FocusItem::enabled(ids[0]),
            FocusItem::enabled(ids[1]),
            FocusItem::disabled(ids[2]),
        ],
        Orientation::Vertical,
        Some(ids[0]),
    );

    let row_bounds = |idx: usize| Rect {
        x: 16.0,
        y: 20.0 + idx as f64 * 40.0,
        width: 180.0,
        height: 32.0,
    };
    let expected_circle = |bounds: Rect| Rect {
        x: bounds.x + f64::from(tokens.pad_x),
        y: bounds.y + (bounds.height - f64::from(tokens.icon_size)) * 0.5,
        width: f64::from(tokens.icon_size),
        height: f64::from(tokens.icon_size),
    };
    let expected_dot = |circle: Rect| Rect {
        x: circle.x + (circle.width - 6.0) * 0.5,
        y: circle.y + (circle.height - 6.0) * 0.5,
        width: 6.0,
        height: 6.0,
    };
    let group_bounds = Rect {
        x: 16.0,
        y: 20.0,
        width: 180.0,
        height: 112.0,
    };
    let viewport = Size {
        width: 240.0,
        height: 180.0,
    };

    let mut tree = UnstyledTree::default();
    tree.add_overlay(
        radio_group_container_part(
            &group,
            group_id,
            "Execution backend",
            tokens.control_layout(180.0),
            &tokens,
        ),
        group_bounds,
    );
    let labels = ["Automatic", "GPU acceleration", "Remote cluster"];
    for (idx, (&id, label)) in ids.iter().zip(labels).enumerate() {
        let disabled = idx == 2;
        tree.add_overlay_child(
            group_id,
            radio_item_part(
                &group,
                id,
                label,
                disabled,
                tokens.control_layout(180.0),
                &tokens,
            ),
            row_bounds(idx),
        );
    }
    tree.compute_layout(viewport);

    assert_eq!(tree.cursor_for(Some(ids[0])), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ids[1])), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ids[2])), CursorIcon::NotAllowed);

    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    let group_node = semantics.find(group_id).unwrap();
    assert_eq!(group_node.role, Role::RadioGroup);
    assert_eq!(group_node.orientation, Some(Orientation::Vertical));
    assert_eq!(group_node.children, ids);

    for (idx, (&id, label)) in ids.iter().zip(labels).enumerate() {
        let node = semantics.find(id).unwrap();
        assert_eq!(node.role, Role::Radio);
        assert_eq!(node.label, label);
        assert_eq!(
            node.checked,
            Some(if idx == 0 {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            })
        );
        assert_eq!(node.disabled, idx == 2);
        assert_eq!(node.pos_in_set, Some(idx + 1));
        assert_eq!(node.set_size, Some(3));
    }

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(ids[0]));

    // Selected radio (ids[0]): 16x16 filled circle + 6x6 centered dot, no ASCII "(o)"
    let c0 = expected_circle(row_bounds(0));
    let d0 = expected_dot(c0);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == c0 && *radius == 8.0 && *color == tokens.primary_bg)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == d0 && *radius == 3.0 && *color == tokens.primary_fg)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "Automatic"
                && !text.contains("(o)")
                && style.overflow == TextOverflow::Ellipsis
                && style.rgb == GeistTokens::rgb(tokens.fg))
    }));

    // Unselected enabled radio (ids[1]): surface fill + 1.5px fg_muted stroke, no ASCII "( )"
    let c1 = expected_circle(row_bounds(1));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == c1 && *radius == 8.0 && *color == tokens.surface)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, radius, width, color }
            if *rect == c1 && *radius == 8.0 && *width == 1.5 && *color == tokens.fg_muted)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. }
            if text.as_ref() == "GPU acceleration" && !text.contains("( )"))
    }));

    // Disabled unselected radio (ids[2]): surface_disabled bg, no surface circle fill, border_disabled stroke
    let b2 = row_bounds(2);
    let c2 = expected_circle(b2);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == b2 && *color == tokens.surface_disabled)
    }));
    assert!(!scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == c2 && *color == tokens.surface)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, radius, width, color }
            if *rect == c2 && *radius == 8.0 && *width == 1.5 && *color == tokens.border_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "Remote cluster"
                && style.rgb == GeistTokens::rgb(tokens.fg_disabled))
    }));

    // Disabled selected radio renders muted primary fill + fg_disabled inner dot.
    let disabled_selected_group = RadioGroup::new(
        vec![
            FocusItem::disabled(NodeId(9)),
            FocusItem::enabled(NodeId(8)),
        ],
        Orientation::Horizontal,
        Some(NodeId(8)),
    );
    let mut ds_tree = UnstyledTree::default();
    let ds_group_id = NodeId(20);
    let ds_bounds = row_bounds(0);
    ds_tree.add_overlay(
        PartSpec::new(ds_group_id).semantics(radio_group_semantics(
            &disabled_selected_group,
            ds_group_id,
            "Locked",
            [NodeId(8), NodeId(9)],
        )),
        group_bounds,
    );
    ds_tree.add_overlay_child(
        ds_group_id,
        radio_item_part_in_set(
            &disabled_selected_group,
            NodeId(8),
            "Locked selected",
            true,
            1,
            2,
            tokens.control_layout(180.0),
            &tokens,
        ),
        ds_bounds,
    );
    ds_tree.add_overlay_child(
        ds_group_id,
        radio_item_part_in_set(
            &disabled_selected_group,
            NodeId(9),
            "Locked disabled",
            true,
            2,
            2,
            tokens.control_layout(180.0),
            &tokens,
        ),
        row_bounds(1),
    );
    ds_tree.compute_layout(viewport);
    let ds_sem = ds_tree.semantics_tree();
    assert!(audit_semantics_tree(&ds_sem).is_empty());
    assert_eq!(
        ds_sem.find(ds_group_id).unwrap().orientation,
        Some(Orientation::Horizontal)
    );
    assert_eq!(ds_sem.find(NodeId(8)).unwrap().pos_in_set, Some(1));
    assert_eq!(ds_sem.find(NodeId(8)).unwrap().set_size, Some(2));
    let mut ds_scene = Scene::new();
    ds_tree.paint(&mut PaintCx::new(viewport, &mut ds_scene), None);
    let ds_c0 = expected_circle(ds_bounds);
    let ds_d0 = expected_dot(ds_c0);
    assert!(ds_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == ds_c0 && *radius == 8.0 && *color == tokens.border_disabled)
    }));
    assert!(ds_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
            if *rect == ds_d0 && *radius == 3.0 && *color == tokens.fg_disabled)
    }));
}

#[test]
fn measure_radio_width_fits_label_on_one_line_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let group = RadioGroup::new(
        vec![FocusItem::enabled(NodeId(1))],
        Orientation::Vertical,
        Some(NodeId(1)),
    );
    let label = "GPU acceleration";
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 320.0,
        height: 120.0,
    };

    for scale in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
        let width = measure_radio_width(label, &tokens, &mut engine, scale);
        for x in [10.0, 10.25, 10.5, 10.75] {
            let bounds = Rect {
                x,
                y: 16.0,
                width,
                height: f64::from(tokens.ctrl_height),
            };
            let mut tree = UnstyledTree::default();
            tree.add_overlay(
                PartSpec::new(NodeId(10)).semantics(radio_group_semantics(
                    &group,
                    NodeId(10),
                    "Backend",
                    [NodeId(1)],
                )),
                bounds,
            );
            tree.add_overlay_child(
                NodeId(10),
                radio_item_part(
                    &group,
                    NodeId(1),
                    label,
                    false,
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
                .expect("radio label");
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
