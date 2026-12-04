use uicraft::prelude::*;
use uicraft_components::{
    slider::{slider_part, slider_part_with_value_text, slider_style, slider_track_rect},
    tokens::GeistTokens,
};

#[test]
fn geist_slider_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        // Track border & filled active bar meet WCAG 1.4.11 Non-text Contrast (>= 3.0:1).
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
                "{theme} filled range vs {bg_name} ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, bg)
            );
        }

        // Thumb fill & border contrast against each other, filled range, and canvas/surface.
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
                "{theme} {state} thumb fill vs filled range ({:.2}:1)",
                contrast_ratio(thumb_fill, tokens.primary_bg)
            );
        }

        // Focus ring contrast when enabled; disabled suppresses focus ring.
        let style = slider_style(&tokens);
        let focused =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(focused.focus_ring_width, Some(2.0));
        let ring = focused.focus_ring_color.expect("slider focus ring");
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
            "{theme} disabled slider must not render a focus ring"
        );
    }
}

#[test]
fn slider_track_rect_aligns_thumb_center_at_0_50_and_100_percent() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 320.0,
        height: 320.0,
    };
    let thumb_sz = f64::from(tokens.icon_size);

    // Horizontal: 0%, 50%, 100%
    let h_bounds = Rect {
        x: 20.0,
        y: 40.0,
        width: 216.0,
        height: f64::from(tokens.ctrl_height),
    };
    let h_track = slider_track_rect(h_bounds, Orientation::Horizontal, &tokens);
    assert_eq!(h_track.x, h_bounds.x + thumb_sz * 0.5);
    assert_eq!(h_track.width, h_bounds.width - thumb_sz);

    for (val, expected_cx) in [
        (0.0, h_track.x),
        (50.0, h_track.x + h_track.width * 0.5),
        (100.0, h_track.x + h_track.width),
    ] {
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 5.0, 25.0);
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point {
                    x: expected_cx,
                    y: h_bounds.y + h_bounds.height * 0.5,
                },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            h_track,
        );
        assert_eq!(
            slider.value(),
            val,
            "pointer click at thumb center must match painted value {val}"
        );

        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            slider_part(
                &slider,
                "Volume",
                tokens.control_layout(h_bounds.width as f32),
                &tokens,
            ),
            h_bounds,
        );
        tree.compute_layout(viewport);
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

        let expected_thumb = Rect {
            x: expected_cx - thumb_sz * 0.5,
            y: h_bounds.y + (h_bounds.height - thumb_sz) * 0.5,
            width: thumb_sz,
            height: thumb_sz,
        };
        assert!(
            scene.commands().iter().any(|cmd| {
                matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
                    if *rect == expected_thumb
                        && (*radius - (thumb_sz * 0.5) as f32).abs() < f32::EPSILON
                        && *color == tokens.surface_pressed)
            }),
            "dragging horizontal thumb at {val}% must align with {expected_thumb:?}"
        );
    }

    // Vertical: 0% (bottom), 50% (middle), 100% (top)
    let v_bounds = Rect {
        x: 60.0,
        y: 20.0,
        width: f64::from(tokens.ctrl_height),
        height: 216.0,
    };
    let v_track = slider_track_rect(v_bounds, Orientation::Vertical, &tokens);
    assert_eq!(v_track.y, v_bounds.y + thumb_sz * 0.5);
    assert_eq!(v_track.height, v_bounds.height - thumb_sz);

    for (val, expected_cy) in [
        (0.0, v_track.y + v_track.height),
        (50.0, v_track.y + v_track.height * 0.5),
        (100.0, v_track.y),
    ] {
        let mut slider =
            Slider::new(NodeId(2), 0.0, 100.0, 5.0, 25.0).with_orientation(Orientation::Vertical);
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point {
                    x: v_bounds.x + v_bounds.width * 0.5,
                    y: expected_cy,
                },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            v_track,
        );
        assert_eq!(
            slider.value(),
            val,
            "vertical pointer click at thumb center must match painted value {val}"
        );

        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            slider_part(
                &slider,
                "Gain",
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(v_bounds.width as f32),
                        height: taffy::Dimension::length(v_bounds.height as f32),
                    },
                    ..Default::default()
                },
                &tokens,
            ),
            v_bounds,
        );
        tree.compute_layout(viewport);
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

        let expected_thumb = Rect {
            x: v_bounds.x + (v_bounds.width - thumb_sz) * 0.5,
            y: expected_cy - thumb_sz * 0.5,
            width: thumb_sz,
            height: thumb_sz,
        };
        assert!(
            scene.commands().iter().any(|cmd| {
                matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, color }
                    if *rect == expected_thumb
                        && (*radius - (thumb_sz * 0.5) as f32).abs() < f32::EPSILON
                        && *color == tokens.surface_pressed)
            }),
            "dragging vertical thumb at {val}% must align with {expected_thumb:?}"
        );
    }
}

#[test]
fn slider_exposes_aria_semantics_cursors_and_disabled_visuals() {
    let tokens = GeistTokens::default();
    let bounds = Rect {
        x: 16.0,
        y: 20.0,
        width: 240.0,
        height: f64::from(tokens.ctrl_height),
    };
    let viewport = Size {
        width: 300.0,
        height: 160.0,
    };

    // Enabled resting slider: Grab cursor + full ARIA numeric & valuetext + focus ring on FOCUS_VISIBLE.
    let mut enabled = Slider::new(NodeId(1), 0.0, 100.0, 5.0, 50.0);
    let mut tree = UnstyledTree::default();
    tree.on_input_event(&InputEvent::KeyDown {
        key: Key::Tab,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    tree.set_focused(Some(NodeId(1)));
    tree.add_overlay(
        slider_part_with_value_text(
            &enabled,
            "Volume",
            "50%",
            tokens.control_layout(bounds.width as f32),
            &tokens,
        ),
        bounds,
    );
    tree.compute_layout(viewport);
    assert_eq!(tree.cursor_for(Some(NodeId(1))), CursorIcon::Grab);

    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    let node = semantics.find(NodeId(1)).unwrap();
    assert_eq!(node.role, Role::Slider);
    assert_eq!(node.label, "Volume");
    assert_eq!(node.value, Some(50.0));
    assert_eq!(node.value_text.as_deref(), Some("50%"));
    assert_eq!(node.orientation, Some(Orientation::Horizontal));
    assert_eq!(
        node.range,
        Some(NumericRange {
            min: 0.0,
            max: 100.0,
            step: 5.0,
        })
    );
    assert!(!node.disabled);

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == tokens.ring)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.primary_bg)
    }));

    // Dragging slider -> Grabbing cursor + PRESSED flag -> surface_pressed thumb.
    let track = slider_track_rect(bounds, Orientation::Horizontal, &tokens);
    enabled.handle_event(
        &InputEvent::PointerDown {
            position: Point {
                x: track.x + track.width * 0.5,
                y: bounds.y + bounds.height * 0.5,
            },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        },
        track,
    );
    let dragging_part = slider_part_with_value_text(
        &enabled,
        "Volume",
        "50%",
        tokens.control_layout(bounds.width as f32),
        &tokens,
    );
    assert!(dragging_part.state.is_pressed());
    assert!(!dragging_part.state.is_disabled());
    let mut drag_tree = UnstyledTree::default();
    drag_tree.add_overlay(dragging_part, bounds);
    drag_tree.compute_layout(viewport);
    assert_eq!(drag_tree.cursor_for(Some(NodeId(1))), CursorIcon::Grabbing);

    // Disabled vertical slider: NotAllowed cursor, aria-disabled, aria-orientation="vertical", muted colors.
    let disabled = Slider::new(NodeId(2), 0.0, 100.0, 5.0, 75.0)
        .with_orientation(Orientation::Vertical)
        .with_disabled(true);
    let disabled_part = slider_part_with_value_text(
        &disabled,
        "Locked limit",
        "75%",
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(tokens.ctrl_height),
                height: taffy::Dimension::length(180.0),
            },
            ..Default::default()
        },
        &tokens,
    );
    assert!(disabled_part.state.is_disabled());
    assert!(!disabled_part.state.is_pressed());

    let mut disabled_tree = UnstyledTree::default();
    disabled_tree.add_overlay(
        disabled_part,
        Rect {
            x: 20.0,
            y: 16.0,
            width: f64::from(tokens.ctrl_height),
            height: 180.0,
        },
    );
    disabled_tree.compute_layout(viewport);
    assert_eq!(
        disabled_tree.cursor_for(Some(NodeId(2))),
        CursorIcon::NotAllowed
    );

    let disabled_sem = disabled_tree.semantics_tree();
    assert!(audit_semantics_tree(&disabled_sem).is_empty());
    let disabled_node = disabled_sem.find(NodeId(2)).unwrap();
    assert_eq!(disabled_node.role, Role::Slider);
    assert_eq!(disabled_node.label, "Locked limit");
    assert_eq!(disabled_node.value, Some(75.0));
    assert_eq!(disabled_node.value_text.as_deref(), Some("75%"));
    assert_eq!(disabled_node.orientation, Some(Orientation::Vertical));
    assert!(disabled_node.disabled);

    let mut disabled_scene = Scene::new();
    disabled_tree.paint(
        &mut PaintCx::new(viewport, &mut disabled_scene),
        Some(NodeId(2)),
    );
    assert!(disabled_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.surface_disabled)
    }));
    assert!(disabled_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.fg_disabled)
    }));
    assert!(!disabled_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.primary_bg)
    }));
    assert!(!disabled_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == tokens.ring)
    }));
}
