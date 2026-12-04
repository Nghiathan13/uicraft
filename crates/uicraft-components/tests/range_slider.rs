use uicraft::prelude::*;
use uicraft_components::{
    range_slider::{
        range_slider_part, range_slider_style, range_slider_thumb_parts,
        range_slider_thumb_parts_with_value_text, range_slider_thumb_rects,
        range_slider_track_part, range_slider_track_rect,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_range_slider_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        // Track border & active range fill meet WCAG 1.4.11 Non-text Contrast (>= 3.0:1).
        for (bg_name, bg) in [
            ("track surface", tokens.surface),
            ("surface_elevated", tokens.surface_elevated),
            ("canvas", tokens.canvas),
        ] {
            assert!(
                meets_wcag(tokens.fg_muted, bg, WcagLevel::UiComponent),
                "{theme} track border vs {bg_name} ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, bg)
            );
            assert!(
                meets_wcag(tokens.primary_bg, bg, WcagLevel::UiComponent),
                "{theme} active range fill vs {bg_name} ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, bg)
            );
        }

        // Thumb fills & border contrast against each other and active range fill.
        for (state, thumb_fill) in [
            ("resting", tokens.surface_elevated),
            ("hover", tokens.surface_hover),
            ("dragging", tokens.surface_pressed),
        ] {
            assert!(
                meets_wcag(tokens.primary_bg, thumb_fill, WcagLevel::UiComponent),
                "{theme} {state} thumb border vs thumb fill ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, thumb_fill)
            );
            assert!(
                meets_wcag(thumb_fill, tokens.primary_bg, WcagLevel::UiComponent),
                "{theme} {state} thumb fill vs active range ({:.2}:1)",
                contrast_ratio(thumb_fill, tokens.primary_bg)
            );
        }

        // Focus ring contrast when enabled; disabled suppresses focus ring.
        let style = range_slider_style(&tokens);
        let focused =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(focused.focus_ring_width, Some(2.0));
        assert_eq!(focused.radius, Some(tokens.icon_size * 0.5));
        let ring = focused.focus_ring_color.expect("range slider focus ring");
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

        let disabled_focused = style.resolve(&PartState::new().with_flag(
            PartStateFlags::FOCUS_VISIBLE | PartStateFlags::DISABLED,
            true,
        ));
        assert_eq!(
            disabled_focused.focus_ring_width,
            Some(0.0),
            "{theme} disabled thumb must not render a focus ring"
        );
    }
}

#[test]
fn range_slider_track_and_thumb_rects_align_1_to_1_horizontal_and_vertical() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 320.0,
        height: 320.0,
    };
    let thumb_sz = f64::from(tokens.icon_size);

    // Horizontal at (0, 100) and (25, 75)
    let h_bounds = Rect {
        x: 20.0,
        y: 40.0,
        width: 216.0,
        height: f64::from(tokens.ctrl_height),
    };
    let h_track = range_slider_track_rect(h_bounds, Orientation::Horizontal, &tokens);
    assert_eq!(h_track.x, h_bounds.x + thumb_sz * 0.5);
    assert_eq!(h_track.width, h_bounds.width - thumb_sz);

    for (lo_val, hi_val) in [(0.0, 100.0), (25.0, 75.0)] {
        let mut slider = RangeSlider::new(NodeId(2), NodeId(3), 0.0, 100.0, 5.0, 40.0, 60.0)
            .with_min_gap(10.0)
            .with_track_id(NodeId(1));
        let lo_cx = h_track.x + h_track.width * (lo_val / 100.0);
        let hi_cx = h_track.x + h_track.width * (hi_val / 100.0);
        let cy = h_bounds.y + h_bounds.height * 0.5;

        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: lo_cx, y: cy },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            h_track,
        );
        slider.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: lo_cx, y: cy },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            h_track,
        );
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: hi_cx, y: cy },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            h_track,
        );
        slider.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: hi_cx, y: cy },
                button: PointerButton::Primary,
                target: Some(NodeId(3)),
            },
            h_track,
        );
        assert_eq!((slider.low(), slider.high()), (lo_val, hi_val));

        let thumb_rects = range_slider_thumb_rects(&slider, h_bounds, &tokens);
        assert_eq!(thumb_rects[0].x + thumb_rects[0].width * 0.5, lo_cx);
        assert_eq!(thumb_rects[1].x + thumb_rects[1].width * 0.5, hi_cx);

        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            range_slider_track_part(
                &slider,
                NodeId(1),
                tokens.control_layout(h_bounds.width as f32),
                &tokens,
            )
            .z_index(1),
            h_bounds,
        );
        let [lo_part, hi_part] = range_slider_thumb_parts(&slider, "Min", "Max", &tokens);
        tree.add_overlay(lo_part.z_index(2), thumb_rects[0]);
        tree.add_overlay(hi_part.z_index(2), thumb_rects[1]);
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

        for expected_thumb in thumb_rects {
            assert!(
                scene.commands().iter().any(|cmd| {
                    matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
                        if *rect == expected_thumb
                            && (*radius - (thumb_sz * 0.5) as f32).abs() < f32::EPSILON
                            && *color == tokens.surface_elevated)
                }),
                "horizontal thumb at ({lo_val}, {hi_val}) must align with {expected_thumb:?}"
            );
        }
    }

    // Vertical at (0, 100) and (25, 75)
    let v_bounds = Rect {
        x: 60.0,
        y: 20.0,
        width: f64::from(tokens.ctrl_height),
        height: 216.0,
    };
    let v_track = range_slider_track_rect(v_bounds, Orientation::Vertical, &tokens);
    assert_eq!(v_track.y, v_bounds.y + thumb_sz * 0.5);
    assert_eq!(v_track.height, v_bounds.height - thumb_sz);

    for (lo_val, hi_val) in [(0.0, 100.0), (25.0, 75.0)] {
        let mut slider = RangeSlider::new(NodeId(12), NodeId(13), 0.0, 100.0, 5.0, 40.0, 60.0)
            .with_min_gap(10.0)
            .with_orientation(Orientation::Vertical)
            .with_track_id(NodeId(11));
        let cx = v_bounds.x + v_bounds.width * 0.5;
        let lo_cy = v_track.y + v_track.height * (1.0 - lo_val / 100.0);
        let hi_cy = v_track.y + v_track.height * (1.0 - hi_val / 100.0);

        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: cx, y: lo_cy },
                button: PointerButton::Primary,
                target: Some(NodeId(11)),
            },
            v_track,
        );
        slider.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: cx, y: lo_cy },
                button: PointerButton::Primary,
                target: Some(NodeId(12)),
            },
            v_track,
        );
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: cx, y: hi_cy },
                button: PointerButton::Primary,
                target: Some(NodeId(11)),
            },
            v_track,
        );
        slider.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: cx, y: hi_cy },
                button: PointerButton::Primary,
                target: Some(NodeId(13)),
            },
            v_track,
        );
        assert_eq!((slider.low(), slider.high()), (lo_val, hi_val));

        let thumb_rects = range_slider_thumb_rects(&slider, v_bounds, &tokens);
        assert_eq!(thumb_rects[0].y + thumb_rects[0].height * 0.5, lo_cy);
        assert_eq!(thumb_rects[1].y + thumb_rects[1].height * 0.5, hi_cy);

        let mut tree = UnstyledTree::default();
        let v_layout = taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(v_bounds.width as f32),
                height: taffy::Dimension::length(v_bounds.height as f32),
            },
            ..Default::default()
        };
        tree.add_overlay(
            range_slider_track_part(&slider, NodeId(11), v_layout, &tokens).z_index(1),
            v_bounds,
        );
        let [lo_part, hi_part] = range_slider_thumb_parts(&slider, "Min", "Max", &tokens);
        tree.add_overlay(lo_part.z_index(2), thumb_rects[0]);
        tree.add_overlay(hi_part.z_index(2), thumb_rects[1]);
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

        for expected_thumb in thumb_rects {
            assert!(
                scene.commands().iter().any(|cmd| {
                    matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
                        if *rect == expected_thumb
                            && (*radius - (thumb_sz * 0.5) as f32).abs() < f32::EPSILON
                            && *color == tokens.surface_elevated)
                }),
                "vertical thumb at ({lo_val}, {hi_val}) must align with {expected_thumb:?}"
            );
        }
    }
}

#[test]
fn range_slider_exposes_aria_semantics_cursors_focus_rings_and_disabled_visuals() {
    let tokens = GeistTokens::default();
    let bounds = Rect {
        x: 16.0,
        y: 20.0,
        width: 240.0,
        height: f64::from(tokens.ctrl_height),
    };
    let viewport = Size {
        width: 300.0,
        height: 220.0,
    };

    // Enabled range slider: Pointer on track, Grab on thumbs, dynamic min/max & valuetext, focus ring on focused thumb only.
    let mut enabled =
        RangeSlider::new(NodeId(2), NodeId(3), 0.0, 100.0, 5.0, 25.0, 75.0).with_min_gap(10.0);
    let thumb_rects = range_slider_thumb_rects(&enabled, bounds, &tokens);

    let mut tree = UnstyledTree::default();
    tree.on_input_event(&InputEvent::KeyDown {
        key: Key::Tab,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    tree.set_focused(Some(NodeId(2)));
    tree.add_overlay(
        range_slider_track_part(
            &enabled,
            NodeId(1),
            tokens.control_layout(bounds.width as f32),
            &tokens,
        )
        .semantics(SemanticsNode::new(NodeId(1), Role::Group, "Price range"))
        .z_index(1),
        bounds,
    );
    let [lo_part, hi_part] = range_slider_thumb_parts_with_value_text(
        &enabled,
        "Minimum price",
        "$25",
        "Maximum price",
        "$75",
        &tokens,
    );
    tree.add_overlay_child(NodeId(1), lo_part.z_index(3), thumb_rects[0]);
    tree.add_overlay_child(NodeId(1), hi_part.z_index(2), thumb_rects[1]);
    tree.compute_layout(viewport);

    assert_eq!(tree.cursor_for(Some(NodeId(1))), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(NodeId(2))), CursorIcon::Grab);
    assert_eq!(tree.cursor_for(Some(NodeId(3))), CursorIcon::Grab);

    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());

    let group_node = semantics.find(NodeId(1)).unwrap();
    assert_eq!(group_node.role, Role::Group);
    assert_eq!(group_node.label, "Price range");
    assert_eq!(group_node.children, vec![NodeId(2), NodeId(3)]);

    let lo_node = semantics.find(NodeId(2)).unwrap();
    assert_eq!(lo_node.role, Role::Slider);
    assert_eq!(lo_node.label, "Minimum price");
    assert_eq!(lo_node.value, Some(25.0));
    assert_eq!(lo_node.value_text.as_deref(), Some("$25"));
    assert_eq!(lo_node.orientation, Some(Orientation::Horizontal));
    assert_eq!(
        lo_node.range,
        Some(NumericRange {
            min: 0.0,
            max: 65.0,
            step: 5.0
        })
    );
    assert!(!lo_node.disabled);

    let hi_node = semantics.find(NodeId(3)).unwrap();
    assert_eq!(hi_node.role, Role::Slider);
    assert_eq!(hi_node.label, "Maximum price");
    assert_eq!(hi_node.value, Some(75.0));
    assert_eq!(hi_node.value_text.as_deref(), Some("$75"));
    assert_eq!(hi_node.orientation, Some(Orientation::Horizontal));
    assert_eq!(
        hi_node.range,
        Some(NumericRange {
            min: 35.0,
            max: 100.0,
            step: 5.0
        })
    );
    assert!(!hi_node.disabled);

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    let expected_lo_ring = Rect {
        x: thumb_rects[0].x - 2.0,
        y: thumb_rects[0].y - 2.0,
        width: thumb_rects[0].width + 4.0,
        height: thumb_rects[0].height + 4.0,
    };
    let expected_hi_ring = Rect {
        x: thumb_rects[1].x - 2.0,
        y: thumb_rects[1].y - 2.0,
        width: thumb_rects[1].width + 4.0,
        height: thumb_rects[1].height + 4.0,
    };
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, width, color, .. }
            if *width == 2.0 && *color == tokens.ring && *rect == expected_lo_ring)
    }));
    assert!(!scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, width, color, .. }
            if *width == 2.0 && *color == tokens.ring && *rect == expected_hi_ring)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.primary_bg)
    }));

    // Dragging High thumb -> Grabbing + PRESSED on High ONLY; Low stays Grab & unpressed.
    let track = range_slider_track_rect(bounds, Orientation::Horizontal, &tokens);
    enabled.handle_event(
        &InputEvent::PointerDown {
            position: Point {
                x: track.x + track.width * 0.75,
                y: bounds.y + bounds.height * 0.5,
            },
            button: PointerButton::Primary,
            target: Some(NodeId(3)),
        },
        track,
    );
    let [lo_drag, hi_drag] = range_slider_thumb_parts(&enabled, "Minimum", "Maximum", &tokens);
    assert!(!lo_drag.state.is_pressed());
    assert!(hi_drag.state.is_pressed());
    let mut drag_tree = UnstyledTree::default();
    drag_tree.add_overlay(lo_drag, thumb_rects[0]);
    drag_tree.add_overlay(hi_drag, thumb_rects[1]);
    drag_tree.compute_layout(viewport);
    assert_eq!(drag_tree.cursor_for(Some(NodeId(2))), CursorIcon::Grab);
    assert_eq!(drag_tree.cursor_for(Some(NodeId(3))), CursorIcon::Grabbing);

    // Disabled vertical range slider: NotAllowed cursors, aria-disabled, aria-orientation="vertical", muted colors, no focus ring.
    let disabled = RangeSlider::new(NodeId(22), NodeId(23), 0.0, 100.0, 5.0, 20.0, 80.0)
        .with_min_gap(10.0)
        .with_orientation(Orientation::Vertical)
        .with_disabled(true);
    let d_bounds = Rect {
        x: 20.0,
        y: 16.0,
        width: f64::from(tokens.ctrl_height),
        height: 180.0,
    };
    let d_thumb_rects = range_slider_thumb_rects(&disabled, d_bounds, &tokens);
    let d_track = range_slider_track_part(
        &disabled,
        NodeId(21),
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(tokens.ctrl_height),
                height: taffy::Dimension::length(180.0),
            },
            ..Default::default()
        },
        &tokens,
    );
    let [d_lo, d_hi] = range_slider_thumb_parts_with_value_text(
        &disabled,
        "Locked min",
        "$20",
        "Locked max",
        "$80",
        &tokens,
    );
    assert!(d_track.state.is_disabled());
    assert!(d_lo.state.is_disabled());
    assert!(d_hi.state.is_disabled());
    assert!(!d_lo.state.is_pressed());
    assert!(!d_hi.state.is_pressed());

    let mut d_tree = UnstyledTree::default();
    d_tree.add_overlay(d_track.z_index(1), d_bounds);
    d_tree.add_overlay(d_lo.z_index(2), d_thumb_rects[0]);
    d_tree.add_overlay(d_hi.z_index(2), d_thumb_rects[1]);
    d_tree.compute_layout(viewport);
    assert_eq!(d_tree.cursor_for(Some(NodeId(21))), CursorIcon::NotAllowed);
    assert_eq!(d_tree.cursor_for(Some(NodeId(22))), CursorIcon::NotAllowed);
    assert_eq!(d_tree.cursor_for(Some(NodeId(23))), CursorIcon::NotAllowed);

    let d_sem = d_tree.semantics_tree();
    assert!(audit_semantics_tree(&d_sem).is_empty());
    let d_lo_sem = d_sem.find(NodeId(22)).unwrap();
    assert_eq!(d_lo_sem.orientation, Some(Orientation::Vertical));
    assert!(d_lo_sem.disabled);
    assert_eq!(d_lo_sem.value_text.as_deref(), Some("$20"));
    let d_hi_sem = d_sem.find(NodeId(23)).unwrap();
    assert_eq!(d_hi_sem.orientation, Some(Orientation::Vertical));
    assert!(d_hi_sem.disabled);
    assert_eq!(d_hi_sem.value_text.as_deref(), Some("$80"));

    let mut d_scene = Scene::new();
    d_tree.paint(&mut PaintCx::new(viewport, &mut d_scene), Some(NodeId(22)));
    assert!(d_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.surface_disabled)
    }));
    assert!(d_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.fg_disabled)
    }));
    assert!(!d_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.primary_bg)
    }));
    assert!(!d_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == tokens.ring)
    }));

    // Standalone range_slider_part also paints high-contrast track & thumbs cleanly.
    let mut standalone_tree = UnstyledTree::default();
    standalone_tree.add_overlay(
        range_slider_part(
            &enabled,
            NodeId(30),
            tokens.control_layout(bounds.width as f32),
            &tokens,
        ),
        bounds,
    );
    standalone_tree.compute_layout(viewport);
    let mut standalone_scene = Scene::new();
    standalone_tree.paint(&mut PaintCx::new(viewport, &mut standalone_scene), None);
    assert!(standalone_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.primary_bg)
    }));
}
