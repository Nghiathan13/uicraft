use uicraft::behaviors::HsvColor;
use uicraft::prelude::*;
use uicraft_components::{
    color_picker::{
        ColorPickerIds, color_alpha_slider_part, color_area_part, color_area_style,
        color_hue_slider_part, color_picker_panel_style, color_picker_size, color_swatch_part,
        mount_color_picker, mount_color_picker_with_ids,
    },
    slider::{slider_style, slider_track_rect},
    tokens::GeistTokens,
};

const ID_LABEL: NodeId = NodeId(9);
const ID_GROUP: NodeId = NodeId(10);
const ID_AREA: NodeId = NodeId(11);
const ID_HUE: NodeId = NodeId(12);
const ID_ALPHA: NodeId = NodeId(13);
const ID_SWATCH: NodeId = NodeId(14);
const ID_READOUT: NodeId = NodeId(15);

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn color_picker_meets_wcag_aa_contrast_across_all_themes_and_honors_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel_style = color_picker_panel_style(&tokens);
        let panel_resolved = panel_style.resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel_resolved.background else {
            panic!("{theme} color_picker panel must have a solid background");
        };
        let panel_fg = color_from_rgb(panel_resolved.text_color.expect("panel text color"));
        assert!(
            meets_wcag(panel_fg, panel_bg, WcagLevel::AaNormal),
            "{theme} panel fg vs bg ({:.2}:1)",
            contrast_ratio(panel_fg, panel_bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, panel_bg, WcagLevel::AaNormal),
            "{theme} readout fg_muted vs panel bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, panel_bg)
        );
        assert_eq!(panel_resolved.border_color, Some(tokens.border));
        assert_eq!(panel_resolved.border_width, Some(1.0));

        // 2D ColorArea focus ring & double-ring reticle contrast over both pure white and pure black.
        let area_style = color_area_style(&tokens);
        let area_focused =
            area_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(area_focused.focus_ring_width, Some(2.0));
        let area_ring = area_focused.focus_ring_color.expect("color area ring");
        assert!(
            meets_wcag(area_ring, tokens.surface, WcagLevel::UiComponent),
            "{theme} area focus ring vs surface ({:.2}:1)",
            contrast_ratio(area_ring, tokens.surface)
        );
        assert!(
            meets_wcag(area_ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} area focus ring vs canvas ({:.2}:1)",
            contrast_ratio(area_ring, tokens.canvas)
        );
        let area_disabled = area_style.resolve(&PartState::new().with_flag(
            PartStateFlags::FOCUS_VISIBLE | PartStateFlags::DISABLED,
            true,
        ));
        assert_eq!(area_disabled.focus_ring_width, Some(0.0));

        // Slider style & thumb contrast.
        let s_style = slider_style(&tokens);
        let s_focused =
            s_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(s_focused.focus_ring_width, Some(2.0));
        let s_ring = s_focused.focus_ring_color.expect("slider focus ring");
        assert!(meets_wcag(s_ring, tokens.surface, WcagLevel::UiComponent));
        for thumb_fill in [
            tokens.surface_elevated,
            tokens.surface_hover,
            tokens.surface_active,
        ] {
            assert!(
                meets_wcag(tokens.primary_bg, thumb_fill, WcagLevel::UiComponent),
                "{theme} slider thumb border vs fill ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, thumb_fill)
            );
        }

        // Verify double-ring reticle on ColorArea paints strokes meeting >= 3.0:1 over BOTH pure white & black.
        let cp = ColorPicker::new(
            ID_AREA,
            ID_HUE,
            ID_ALPHA,
            HsvColor::new(217.0, 0.78, 0.96, 1.0),
        );
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), None);
        mount_color_picker(
            &mut tree,
            &cp,
            ID_GROUP,
            "Accent color",
            None,
            ID_SWATCH,
            Point { x: 16.0, y: 16.0 },
            &tokens,
        );
        let vp = Size {
            width: 400.0,
            height: 400.0,
        };
        tree.compute_layout(vp);
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(vp, &mut scene), None);

        let area_bounds = tree.bounds_of(ID_AREA).unwrap();
        let reticle_colors: Vec<Color> = scene
            .commands()
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCmd::StrokeRoundedRect {
                    rect, width, color, ..
                } if (*width - 2.0).abs() < f32::EPSILON
                    && rect.width <= f64::from(tokens.icon_size) + 1.0
                    && area_bounds.contains(Point {
                        x: rect.x + rect.width * 0.5,
                        y: rect.y + rect.height * 0.5,
                    }) =>
                {
                    Some(*color)
                }
                _ => None,
            })
            .collect();
        assert_eq!(reticle_colors.len(), 2, "{theme} double-ring reticle");
        let pure_white = Color::from_rgb8(255, 255, 255);
        let pure_black = Color::from_rgb8(0, 0, 0);
        assert!(
            reticle_colors
                .iter()
                .any(|&c| meets_wcag(c, pure_white, WcagLevel::UiComponent)),
            "{theme} reticle must contrast against pure white"
        );
        assert!(
            reticle_colors
                .iter()
                .any(|&c| meets_wcag(c, pure_black, WcagLevel::UiComponent)),
            "{theme} reticle must contrast against pure black"
        );
    }

    // Override hooks for `[parts.color_picker.base]` and `[parts.color_area.base]`.
    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.color_picker.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6

        [parts.color_area.base]
        radius = 4
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_panel = color_picker_panel_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_panel.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom_panel.radius, Some(6.0));
    let custom_area = color_area_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(custom_area.radius, Some(4.0));
}

#[test]
fn color_picker_mounts_full_tree_passes_aria_audit_and_handles_disabled_state() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 480.0,
        height: 480.0,
    };
    let picker = ColorPicker::new(
        ID_AREA,
        ID_HUE,
        ID_ALPHA,
        HsvColor::new(217.0, 0.78, 0.96, 1.0),
    );
    let expected_size = color_picker_size(&tokens);

    // 1. Enabled mount with external label & separate readout_id.
    let mut tree = UnstyledTree::default();
    tree.on_input_event(&InputEvent::KeyDown {
        key: Key::Tab,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    tree.begin_frame(Default::default(), Some(ID_AREA));
    tree.add_overlay(
        PartSpec::new(ID_LABEL).semantics(SemanticsNode::new(
            ID_LABEL,
            Role::Label,
            "Accent color",
        )),
        Rect {
            x: 24.0,
            y: 12.0,
            width: expected_size.width,
            height: f64::from(tokens.line_height),
        },
    );
    let panel_rect = mount_color_picker_with_ids(
        &mut tree,
        &picker,
        ColorPickerIds {
            group_id: ID_GROUP,
            swatch_id: ID_SWATCH,
            readout_id: ID_READOUT,
        },
        "Accent color",
        Some(ID_LABEL),
        Point { x: 24.0, y: 36.0 },
        &tokens,
    );
    assert_eq!(panel_rect.width, expected_size.width);
    assert_eq!(panel_rect.height, expected_size.height);
    tree.compute_layout(viewport);

    let sem = tree.semantics_tree();
    assert!(audit_semantics_tree(&sem).is_empty());

    let grp = sem.find(ID_GROUP).unwrap();
    assert_eq!(grp.role, Role::Group);
    assert_eq!(grp.labelled_by, [ID_LABEL]);
    assert_eq!(grp.value_text.as_deref(), Some(picker.hex().as_str()));
    assert_eq!(grp.children, [ID_AREA, ID_HUE, ID_ALPHA]);
    assert!(!grp.disabled);

    let area = sem.find(ID_AREA).unwrap();
    assert_eq!(area.role, Role::Slider);
    assert_eq!(area.label, "Color saturation and brightness");
    assert_eq!(area.value, Some(78.0));
    assert_eq!(
        area.range,
        Some(NumericRange {
            min: 0.0,
            max: 100.0,
            step: 5.0
        })
    );
    assert_eq!(
        area.value_text.as_deref(),
        Some(picker.area_value_text().as_str())
    );
    assert!(!area.disabled);

    let hue = sem.find(ID_HUE).unwrap();
    assert_eq!(hue.role, Role::Slider);
    assert_eq!(hue.label, "Hue");
    assert_eq!(hue.orientation, Some(Orientation::Horizontal));
    assert_eq!(hue.value, Some(217.0));
    assert_eq!(hue.value_text.as_deref(), Some("217°"));
    assert_eq!(
        hue.range,
        Some(NumericRange {
            min: 0.0,
            max: 360.0,
            step: 1.0
        })
    );

    let alpha = sem.find(ID_ALPHA).unwrap();
    assert_eq!(alpha.role, Role::Slider);
    assert_eq!(alpha.label, "Alpha");
    assert_eq!(alpha.orientation, Some(Orientation::Horizontal));
    assert_eq!(alpha.value, Some(100.0));
    assert_eq!(alpha.value_text.as_deref(), Some("100%"));
    assert_eq!(
        alpha.range,
        Some(NumericRange {
            min: 0.0,
            max: 100.0,
            step: 1.0
        })
    );

    assert_eq!(tree.cursor_for(Some(ID_AREA)), CursorIcon::Crosshair);
    assert_eq!(tree.cursor_for(Some(ID_HUE)), CursorIcon::Grab);
    assert_eq!(tree.cursor_for(Some(ID_ALPHA)), CursorIcon::Grab);

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == tokens.ring)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == picker.hex())
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.starts_with("hsl(217°"))
    }));

    // 2. Disabled ColorPicker: NotAllowed cursors, aria-disabled, no focus ring, muted colors.
    let disabled_picker = picker.clone().with_disabled(true);
    let mut d_tree = UnstyledTree::default();
    d_tree.begin_frame(Default::default(), None);
    mount_color_picker(
        &mut d_tree,
        &disabled_picker,
        ID_GROUP,
        "Accent color",
        None,
        ID_SWATCH,
        Point { x: 24.0, y: 24.0 },
        &tokens,
    );
    d_tree.compute_layout(viewport);
    let d_sem = d_tree.semantics_tree();
    assert!(audit_semantics_tree(&d_sem).is_empty());
    assert!(d_sem.find(ID_GROUP).unwrap().disabled);
    assert!(d_sem.find(ID_AREA).unwrap().disabled);
    assert!(d_sem.find(ID_HUE).unwrap().disabled);
    assert!(d_sem.find(ID_ALPHA).unwrap().disabled);
    assert_eq!(d_tree.cursor_for(Some(ID_AREA)), CursorIcon::NotAllowed);
    assert_eq!(d_tree.cursor_for(Some(ID_HUE)), CursorIcon::NotAllowed);
    assert_eq!(d_tree.cursor_for(Some(ID_ALPHA)), CursorIcon::NotAllowed);

    let mut d_scene = Scene::new();
    d_tree.paint(&mut PaintCx::new(viewport, &mut d_scene), Some(ID_HUE));
    assert!(d_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.surface_disabled)
    }));
    assert!(!d_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == tokens.ring)
    }));

    // 3. Backwards-compatible color_swatch_part renders cleanly.
    let mut swatch_tree = UnstyledTree::default();
    swatch_tree.begin_frame(Default::default(), None);
    swatch_tree.add_overlay(
        color_swatch_part(&picker, ID_SWATCH, tokens.control_layout(160.0), &tokens),
        Rect {
            x: 10.0,
            y: 10.0,
            width: 160.0,
            height: f64::from(tokens.ctrl_height),
        },
    );
    swatch_tree.compute_layout(viewport);
    let mut swatch_scene = Scene::new();
    swatch_tree.paint(&mut PaintCx::new(viewport, &mut swatch_scene), None);
    assert!(swatch_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == picker.hex())
    }));
}

#[test]
fn color_picker_2d_area_and_sliders_align_1_to_1_with_pointer_and_paint() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 400.0,
        height: 400.0,
    };
    let thumb_sz = f64::from(tokens.icon_size);

    let area_bounds = Rect {
        x: 20.0,
        y: 20.0,
        width: 240.0,
        height: 120.0,
    };
    let hue_bounds = Rect {
        x: 20.0,
        y: 150.0,
        width: 240.0,
        height: 24.0,
    };
    let alpha_bounds = Rect {
        x: 20.0,
        y: 184.0,
        width: 240.0,
        height: 24.0,
    };
    let hue_track = slider_track_rect(hue_bounds, Orientation::Horizontal, &tokens);
    let alpha_track = slider_track_rect(alpha_bounds, Orientation::Horizontal, &tokens);

    let mut cp = ColorPicker::new(ID_AREA, ID_HUE, ID_ALPHA, HsvColor::new(0.0, 0.5, 0.5, 1.0));

    // 2D ColorArea click at top-right (s=1, v=1) and center (s=0.5, v=0.5).
    cp.handle_event(
        &InputEvent::PointerDown {
            position: Point {
                x: area_bounds.x + area_bounds.width,
                y: area_bounds.y,
            },
            button: PointerButton::Primary,
            target: Some(ID_AREA),
        },
        area_bounds,
        hue_track,
        alpha_track,
    );
    assert!((cp.color().s - 1.0).abs() < 1e-6);
    assert!((cp.color().v - 1.0).abs() < 1e-6);
    assert!(cp.is_area_dragging());

    let mut drag_tree = UnstyledTree::default();
    drag_tree.add_overlay(
        color_area_part(
            &cp,
            taffy::Style {
                size: taffy::Size {
                    width: taffy::Dimension::length(area_bounds.width as f32),
                    height: taffy::Dimension::length(area_bounds.height as f32),
                },
                ..Default::default()
            },
            &tokens,
        ),
        area_bounds,
    );
    drag_tree.compute_layout(viewport);
    assert_eq!(drag_tree.cursor_for(Some(ID_AREA)), CursorIcon::Grabbing);

    cp.handle_event(
        &InputEvent::PointerUp {
            position: Point {
                x: area_bounds.x + area_bounds.width,
                y: area_bounds.y,
            },
            button: PointerButton::Primary,
            target: Some(ID_AREA),
        },
        area_bounds,
        hue_track,
        alpha_track,
    );

    // Hue 1:1 alignment at 0°, 180°, 360° & Alpha 1:1 alignment at 0%, 50%, 100%.
    for (hue_deg, frac) in [(0.0, 0.0), (180.0, 0.5), (360.0, 1.0)] {
        let cx = hue_track.x + hue_track.width * frac;
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point {
                    x: cx,
                    y: hue_bounds.y + hue_bounds.height * 0.5,
                },
                button: PointerButton::Primary,
                target: Some(ID_HUE),
            },
            area_bounds,
            hue_track,
            alpha_track,
        );
        assert_eq!(cp.hue_slider().value(), hue_deg);

        let mut t = UnstyledTree::default();
        t.add_overlay(
            color_hue_slider_part(
                &cp,
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(hue_bounds.width as f32),
                        height: taffy::Dimension::length(hue_bounds.height as f32),
                    },
                    ..Default::default()
                },
                &tokens,
            ),
            hue_bounds,
        );
        t.compute_layout(viewport);
        let mut s = Scene::new();
        t.paint(&mut PaintCx::new(viewport, &mut s), None);
        let expected_thumb = Rect {
            x: cx - thumb_sz * 0.5,
            y: hue_bounds.y + (hue_bounds.height - thumb_sz) * 0.5,
            width: thumb_sz,
            height: thumb_sz,
        };
        assert!(s.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
                if *rect == expected_thumb && *color == tokens.surface_pressed)
        }));
        cp.handle_event(
            &InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(ID_HUE),
            },
            area_bounds,
            hue_track,
            alpha_track,
        );
    }

    for (alpha_pct, frac) in [(0.0, 0.0), (50.0, 0.5), (100.0, 1.0)] {
        let cx = alpha_track.x + alpha_track.width * frac;
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point {
                    x: cx,
                    y: alpha_bounds.y + alpha_bounds.height * 0.5,
                },
                button: PointerButton::Primary,
                target: Some(ID_ALPHA),
            },
            area_bounds,
            hue_track,
            alpha_track,
        );
        assert_eq!(cp.alpha_slider().value(), alpha_pct);

        let mut t = UnstyledTree::default();
        t.add_overlay(
            color_alpha_slider_part(
                &cp,
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(alpha_bounds.width as f32),
                        height: taffy::Dimension::length(alpha_bounds.height as f32),
                    },
                    ..Default::default()
                },
                &tokens,
            ),
            alpha_bounds,
        );
        t.compute_layout(viewport);
        let mut s = Scene::new();
        t.paint(&mut PaintCx::new(viewport, &mut s), None);
        let expected_thumb = Rect {
            x: cx - thumb_sz * 0.5,
            y: alpha_bounds.y + (alpha_bounds.height - thumb_sz) * 0.5,
            width: thumb_sz,
            height: thumb_sz,
        };
        assert!(s.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
                if *rect == expected_thumb && *color == tokens.surface_pressed)
        }));
        cp.handle_event(
            &InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(ID_ALPHA),
            },
            area_bounds,
            hue_track,
            alpha_track,
        );
    }
}

#[test]
fn color_picker_readout_text_fits_without_clipping_across_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 640.0,
        height: 480.0,
    };

    let worst_case = ColorPicker::new(
        ID_AREA,
        ID_HUE,
        ID_ALPHA,
        HsvColor::new(359.0, 1.0, 1.0, 1.0),
    );
    let accent = ColorPicker::new(
        ID_AREA,
        ID_HUE,
        ID_ALPHA,
        HsvColor::new(217.0, 0.78, 0.96, 1.0),
    );

    for picker in [&worst_case, &accent] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for x in [16.0, 16.25, 16.5, 16.75] {
                let mut tree = UnstyledTree::default();
                tree.begin_frame(Default::default(), None);
                mount_color_picker(
                    &mut tree,
                    picker,
                    ID_GROUP,
                    "Accent color",
                    None,
                    ID_SWATCH,
                    Point { x, y: 20.0 },
                    &tokens,
                );
                tree.compute_layout(viewport);
                let mut scene = Scene::new();
                tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

                let text_cmds: Vec<_> = scene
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
                assert_eq!(
                    text_cmds.len(),
                    2,
                    "expected HEX and HSL readout draw commands"
                );
                for (rect, text, style, align) in text_cmds {
                    assert_eq!(
                        engine.line_metrics(rect, text, style, align, scale).len(),
                        1,
                        "wrapped at scale={scale}, x={x}, text={text}"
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
                        "clipped at scale={scale}, x={x}, text={text}"
                    );
                }
            }
        }
    }
}
