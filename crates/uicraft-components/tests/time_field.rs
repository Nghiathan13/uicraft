use uicraft::prelude::*;
use uicraft_components::{
    time_field::{
        mount_time_field_segments, time_field_part, time_field_segment_style, time_field_size,
        time_field_size_for_width, time_field_style,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_time_field_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let input_style = time_field_style(&tokens);
        let resting = input_style.resolve(&PartState::new());
        let Some(Background::Solid(bg)) = resting.background else {
            panic!("{theme} time_field resting must have a solid background");
        };
        assert_eq!(resting.border_width, Some(1.0), "{theme} resting border");
        assert_eq!(
            resting.border_color,
            Some(tokens.border),
            "{theme} resting border color"
        );

        let input_focused =
            input_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(input_focused.focus_ring_width, Some(2.0));
        let input_ring = input_focused
            .focus_ring_color
            .expect("time_field focus ring");
        assert!(
            meets_wcag(input_ring, bg, WcagLevel::UiComponent),
            "{theme} input focus ring vs bg ({:.2}:1)",
            contrast_ratio(input_ring, bg)
        );
        assert!(
            meets_wcag(input_ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} input focus ring vs canvas ({:.2}:1)",
            contrast_ratio(input_ring, tokens.canvas)
        );
        assert_eq!(input_focused.border_color, Some(tokens.border));

        let invalid =
            input_style.resolve(&PartState::new().with_flag(PartStateFlags::INVALID, true));
        let invalid_border = invalid.border_color.expect("time_field invalid border");
        assert_eq!(invalid_border, tokens.danger);
        assert!(
            meets_wcag(invalid_border, bg, WcagLevel::UiComponent),
            "{theme} time_field invalid border vs bg ({:.2}:1)",
            contrast_ratio(invalid_border, bg)
        );
        assert!(
            meets_wcag(invalid_border, tokens.canvas, WcagLevel::UiComponent),
            "{theme} time_field invalid border vs canvas ({:.2}:1)",
            contrast_ratio(invalid_border, tokens.canvas)
        );

        let disabled =
            input_style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );

        // Colon separator contrast against both input resting background and surface.
        assert!(
            meets_wcag(tokens.fg_muted, bg, WcagLevel::AaNormal),
            "{theme} colon contrast vs input bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, tokens.surface, WcagLevel::AaNormal),
            "{theme} colon contrast vs surface ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, tokens.surface)
        );

        // Segment text and focus ring contrast across resting, hover, and focused states.
        let seg_style = time_field_segment_style(&tokens);
        let seg_resting = seg_style.resolve(&PartState::new());
        assert_eq!(seg_resting.font_family, Some(FontFamily::Monospace));
        let (r, g, b) = seg_resting.text_color.expect("segment text color");
        let seg_fg = Color::from_rgb8(r, g, b);
        for (surface_name, surface_bg) in [
            ("input bg", bg),
            ("surface", tokens.surface),
            ("surface_hover", tokens.surface_hover),
            ("surface_active", tokens.surface_active),
        ] {
            assert!(
                meets_wcag(seg_fg, surface_bg, WcagLevel::AaNormal),
                "{theme} segment text vs {surface_name} ({:.2}:1)",
                contrast_ratio(seg_fg, surface_bg)
            );
        }

        let seg_hover = seg_style.resolve(&PartState::new().with_flag(PartStateFlags::HOVER, true));
        assert_eq!(
            seg_hover.background,
            Some(Background::Solid(tokens.surface_hover))
        );
        let seg_focused =
            seg_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUSED, true));
        assert_eq!(
            seg_focused.background,
            Some(Background::Solid(tokens.surface_active))
        );

        let seg_focus_vis =
            seg_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(seg_focus_vis.focus_ring_width, Some(2.0));
        let seg_ring = seg_focus_vis.focus_ring_color.expect("segment focus ring");
        for (surface_name, surface_bg) in [
            ("input bg", bg),
            ("surface", tokens.surface),
            ("surface_active", tokens.surface_active),
            ("canvas", tokens.canvas),
        ] {
            assert!(
                meets_wcag(seg_ring, surface_bg, WcagLevel::UiComponent),
                "{theme} segment focus ring vs {surface_name} ({:.2}:1)",
                contrast_ratio(seg_ring, surface_bg)
            );
        }

        let seg_disabled = seg_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            seg_disabled.background,
            Some(Background::Solid(Color::TRANSPARENT))
        );
        assert_eq!(
            seg_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(
            seg_disabled.focus_ring_width,
            Some(0.0),
            "{theme} disabled segment must suppress focus ring"
        );
    }
}

#[test]
fn mount_time_field_segments_publishes_wai_aria_bounds_cursors_and_painting() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 420.0,
        height: 360.0,
    };

    let mut h24 = TimeField::new(NodeId(10), TimeValue::new(14, 30, 5))
        .with_hour_cycle(HourCycle::H24)
        .with_seconds(true);
    let h24_ids = [NodeId(11), NodeId(12), NodeId(13), NodeId(14)];
    let _ = h24.set_segment_focused(h24_ids, Some(h24_ids[0]));

    let h12 = TimeField::new(NodeId(20), TimeValue::new(9, 15, 0))
        .with_hour_cycle(HourCycle::H12)
        .with_seconds(false);
    let h12_ids = [NodeId(21), NodeId(22), NodeId(23), NodeId(24)];

    let readonly = TimeField::new(NodeId(30), TimeValue::new(8, 0, 0)).with_read_only(true);
    let ro_ids = [NodeId(31), NodeId(32), NodeId(33), NodeId(34)];

    let disabled = TimeField::new(NodeId(40), TimeValue::new(18, 45, 0))
        .with_seconds(true)
        .with_disabled(true);
    let dis_ids = [NodeId(41), NodeId(42), NodeId(43), NodeId(44)];

    let h24_size = time_field_size(&h24, &tokens);
    let h12_size = time_field_size(&h12, &tokens);
    let ro_size = time_field_size(&readonly, &tokens);
    let dis_size = time_field_size(&disabled, &tokens);

    let h24_bounds = Rect {
        x: 20.0,
        y: 36.0,
        width: h24_size.width,
        height: h24_size.height,
    };
    let h12_bounds = Rect {
        x: 20.0,
        y: 108.0,
        width: h12_size.width,
        height: h12_size.height,
    };
    let ro_bounds = Rect {
        x: 20.0,
        y: 180.0,
        width: ro_size.width,
        height: ro_size.height,
    };
    let dis_bounds = Rect {
        x: 20.0,
        y: 252.0,
        width: dis_size.width,
        height: dis_size.height,
    };

    let mut tree = UnstyledTree::default();
    tree.begin_frame(taffy::Style::default(), Some(h24_ids[0]));
    for (label_id, label_text, y) in [
        (NodeId(1), "Meeting time", 16.0),
        (NodeId(2), "Reminder", 88.0),
        (NodeId(3), "Cutoff", 160.0),
        (NodeId(4), "Locked time", 232.0),
    ] {
        tree.add_overlay(
            PartSpec::new(label_id).semantics(SemanticsNode::new(
                label_id,
                Role::Label,
                label_text,
            )),
            Rect {
                x: 20.0,
                y,
                width: 140.0,
                height: f64::from(tokens.line_height),
            },
        );
    }
    mount_time_field_segments(
        &mut tree,
        &h24,
        h24_ids,
        "Meeting time",
        Some(NodeId(1)),
        h24_bounds,
        &tokens,
    );
    mount_time_field_segments(
        &mut tree,
        &h12,
        h12_ids,
        "Reminder",
        Some(NodeId(2)),
        h12_bounds,
        &tokens,
    );
    mount_time_field_segments(
        &mut tree,
        &readonly,
        ro_ids,
        "Cutoff",
        Some(NodeId(3)),
        ro_bounds,
        &tokens,
    );
    mount_time_field_segments(
        &mut tree,
        &disabled,
        dis_ids,
        "Locked time",
        Some(NodeId(4)),
        dis_bounds,
        &tokens,
    );
    tree.compute_layout(viewport);

    // Hit-testing segments vs colon gap, plus cursor icons.
    let cell = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    assert_eq!(
        tree.hit_test(Point {
            x: h24_bounds.x + cell * 0.5,
            y: h24_bounds.y + cell * 0.5,
        }),
        Some(h24_ids[0])
    );
    assert_eq!(
        tree.hit_test(Point {
            x: h24_bounds.x + cell + gap * 0.5,
            y: h24_bounds.y + cell * 0.5,
        }),
        Some(h24.id())
    );
    assert_eq!(tree.cursor_for(Some(h24.id())), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(h24_ids[0])), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(ro_ids[0])), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(readonly.id())), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(dis_ids[0])), CursorIcon::NotAllowed);
    assert_eq!(tree.cursor_for(Some(disabled.id())), CursorIcon::NotAllowed);

    // Single-part helper aligns cursor and text_input flags too.
    let mut single_tree = UnstyledTree::default();
    single_tree.add_overlay(
        time_field_part(&readonly, "Cutoff", tokens.control_layout(120.0), &tokens),
        ro_bounds,
    );
    single_tree.add_overlay(
        time_field_part(&disabled, "Locked", tokens.control_layout(120.0), &tokens),
        dis_bounds,
    );
    single_tree.compute_layout(viewport);
    assert_eq!(
        single_tree.cursor_for(Some(readonly.id())),
        CursorIcon::Default
    );
    assert_eq!(
        single_tree.cursor_for(Some(disabled.id())),
        CursorIcon::NotAllowed
    );

    // Semantics verification for H24, H12, read-only, and disabled.
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());

    let h24_group = semantics.find(h24.id()).unwrap();
    assert_eq!(h24_group.role, Role::Group);
    assert_eq!(h24_group.labelled_by, [NodeId(1)]);
    assert_eq!(h24_group.children, [h24_ids[0], h24_ids[1], h24_ids[2]]);
    assert!(!h24_group.disabled);

    let h24_hour = semantics.find(h24_ids[0]).unwrap();
    assert_eq!(h24_hour.role, Role::SpinButton);
    assert_eq!(h24_hour.label, "Hour");
    assert_eq!(h24_hour.value, Some(14.0));
    let r = h24_hour.range.unwrap();
    assert_eq!((r.min, r.max, r.step), (0.0, 23.0, 1.0));
    assert!(!h24_hour.disabled);
    assert!(!h24_hour.read_only);
    assert_eq!(h24_hour.bounds.width, cell);

    let h12_group = semantics.find(h12.id()).unwrap();
    assert_eq!(h12_group.role, Role::Group);
    assert_eq!(h12_group.labelled_by, [NodeId(2)]);
    assert_eq!(h12_group.children, [h12_ids[0], h12_ids[1], h12_ids[3]]);
    let h12_hour = semantics.find(h12_ids[0]).unwrap();
    let h12_range = h12_hour.range.unwrap();
    assert_eq!(h12_hour.value, Some(9.0));
    assert_eq!((h12_range.min, h12_range.max), (1.0, 12.0));
    let h12_period = semantics.find(h12_ids[3]).unwrap();
    assert_eq!(h12_period.role, Role::SpinButton);
    assert_eq!(h12_period.label, "Day period");
    assert_eq!(h12_period.value, Some(0.0));
    assert_eq!(h12_period.value_text.as_deref(), Some("AM"));
    assert_eq!(
        (h12_period.range.unwrap().min, h12_period.range.unwrap().max),
        (0.0, 1.0)
    );

    let ro_hour = semantics.find(ro_ids[0]).unwrap();
    assert!(ro_hour.read_only);
    assert!(!ro_hour.disabled);

    let dis_group = semantics.find(disabled.id()).unwrap();
    assert!(dis_group.disabled);
    let dis_hour = semantics.find(dis_ids[0]).unwrap();
    assert!(dis_hour.disabled);

    // Paint checks: focus ring & active fill on h24_ids[0], monospace segments, disabled vs muted colons.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    let hour_rect = h24_hour.bounds;
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == hour_rect && *color == tokens.surface_active)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, width, color, .. }
            if *width == 2.0 && *color == tokens.ring && rect.x == hour_rect.x - 2.0)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if rect.x == hour_rect.x && rect.width == hour_rect.width
                && rect.y + rect.height * 0.5 == hour_rect.y + hour_rect.height * 0.5
                && text.as_ref() == "14" && style.family == FontFamily::Monospace)
    }));
    let enabled_colon_x = h24_bounds.x + cell;
    let disabled_colon_x = dis_bounds.x + cell;
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if text.as_ref() == ":"
                && (rect.x - enabled_colon_x).abs() < 0.001
                && rect.y + rect.height * 0.5 == h24_bounds.y + h24_bounds.height * 0.5
                && style.rgb == GeistTokens::rgb(tokens.fg_muted))
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, style, .. }
            if text.as_ref() == ":"
                && (rect.x - disabled_colon_x).abs() < 0.001
                && rect.y + rect.height * 0.5 == dis_bounds.y + dis_bounds.height * 0.5
                && style.rgb == GeistTokens::rgb(tokens.fg_disabled))
    }));
}

#[test]
fn narrow_time_field_wraps_whole_segments_with_full_hit_targets() {
    let tokens = GeistTokens::default();
    let field = TimeField::new(NodeId(10), TimeValue::new(14, 30, 6))
        .with_hour_cycle(HourCycle::H12)
        .with_seconds(true);
    let ids = [NodeId(11), NodeId(12), NodeId(13), NodeId(14)];
    let size = time_field_size_for_width(&field, 64.0, &tokens);
    assert_eq!(
        size,
        Size {
            width: 64.0,
            height: 72.0
        }
    );
    let mut tree = UnstyledTree::default();
    mount_time_field_segments(
        &mut tree,
        &field,
        ids,
        "Time",
        None,
        Rect {
            width: size.width,
            height: size.height,
            ..Rect::default()
        },
        &tokens,
    );
    tree.compute_layout(size);
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    let bounds = ids.map(|id| semantics.find(id).unwrap().bounds);
    assert_eq!(bounds[0].y, bounds[1].y);
    assert_eq!(bounds[2].y, bounds[3].y);
    assert!(bounds[2].y > bounds[0].y + bounds[0].height);
    for (id, rect) in ids.into_iter().zip(bounds) {
        assert_eq!((rect.width, rect.height), (28.0, 32.0));
        assert_eq!(
            tree.hit_test(Point {
                x: rect.x + rect.width * 0.5,
                y: rect.y + rect.height * 0.5
            }),
            Some(id)
        );
    }
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(size, &mut scene), None);
    let mut engine = TextEngine::new();
    for expected in ["02", "30", "06", "PM"] {
        let (rect, style, align) = scene
            .commands()
            .iter()
            .find_map(|command| match command {
                DrawCmd::DrawText {
                    rect,
                    text,
                    style,
                    align,
                } if text.as_ref() == expected => Some((*rect, *style, *align)),
                _ => None,
            })
            .unwrap();
        for scale in [1.0, 1.25, 2.0] {
            let lines = engine.line_metrics(rect, expected, style, align, scale);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].byte_range, 0..expected.len());
        }
    }
}

#[test]
fn time_field_size_fits_monospace_segments_and_colons_without_clipping_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 320.0,
        height: 120.0,
    };
    let ids = [NodeId(101), NodeId(102), NodeId(103), NodeId(104)];

    let h24 = TimeField::new(NodeId(100), TimeValue::new(23, 59, 59))
        .with_hour_cycle(HourCycle::H24)
        .with_seconds(true);
    let h12_pm = TimeField::new(NodeId(200), TimeValue::new(12, 59, 59))
        .with_hour_cycle(HourCycle::H12)
        .with_seconds(true);
    let h12_am = TimeField::new(NodeId(300), TimeValue::new(0, 8, 9))
        .with_hour_cycle(HourCycle::H12)
        .with_seconds(true);

    for (name, field) in [("h24", &h24), ("h12_pm", &h12_pm), ("h12_am", &h12_am)] {
        let size = time_field_size(field, &tokens);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for x in [10.0, 10.25, 10.5, 10.75] {
                let bounds = Rect {
                    x,
                    y: 16.0,
                    width: size.width,
                    height: size.height,
                };
                let mut tree = UnstyledTree::default();
                mount_time_field_segments(&mut tree, field, ids, "Time", None, bounds, &tokens);
                tree.compute_layout(viewport);
                let mut scene = Scene::new();
                tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

                let drawn_texts: Vec<_> = scene
                    .commands()
                    .iter()
                    .filter_map(|cmd| match cmd {
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } => Some((*rect, text.as_ref(), *style, *align)),
                        _ => None,
                    })
                    .collect();

                // Verify every segment string and colon separator fits on one line with zero clipped glyphs.
                for segment in field.segments() {
                    let expected = field.segment_text(segment);
                    let (rect, text, style, align) = drawn_texts
                        .iter()
                        .find(|(_, text, _, _)| *text == expected)
                        .copied()
                        .unwrap_or_else(|| panic!("{name} missing segment text {expected}"));
                    assert_eq!(style.family, FontFamily::Monospace);
                    assert_eq!(
                        engine.line_metrics(rect, text, style, align, scale).len(),
                        1,
                        "{name} segment {expected} wrapped at scale={scale} x={x}"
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
                        "{name} segment {expected} clipped at scale={scale} x={x}"
                    );
                }

                let colons: Vec<_> = drawn_texts
                    .iter()
                    .copied()
                    .filter(|(_, text, _, _)| *text == ":")
                    .collect();
                assert_eq!(colons.len(), 2, "{name} expected 2 colon separators");
                for (rect, text, style, align) in colons {
                    assert_eq!(
                        engine.line_metrics(rect, text, style, align, scale).len(),
                        1,
                        "{name} colon wrapped at scale={scale} x={x}"
                    );
                    let full_rect = Rect {
                        width: rect.width + 32.0,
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
                        "{name} colon clipped at scale={scale} x={x}"
                    );
                }
            }
        }
    }
}
