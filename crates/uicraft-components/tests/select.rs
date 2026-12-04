use uicraft::prelude::*;
use uicraft_components::{
    icons::LucideIcon,
    select::{
        mount_select_popup_with_icons, select_popup_content_width, select_trigger_part,
        select_trigger_size, select_trigger_style,
    },
    tokens::{GeistTokens, LUCIDE_SUN_SVG},
};

#[test]
fn select_trigger_fits_only_the_displayed_label_and_its_icon() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let trigger_id = NodeId(1);
    let short = NodeId(3);
    let long = NodeId(4);
    let placeholder = "Choose one";
    let long_label = "Tăng tốc bằng bộ xử lý đồ họa";
    let viewport = Size {
        width: 450.0,
        height: 240.0,
    };
    for scale in [1.0, 1.1, 1.25, 1.33, 1.5, 1.75, 2.0] {
        let mut widths = Vec::new();
        for (selected, label) in [
            (Some(short), "Auto"),
            (None, placeholder),
            (Some(long), long_label),
        ] {
            let select = Select::new(
                trigger_id,
                NodeId(2),
                [(short, "Auto"), (long, long_label)].map(|(id, label)| SelectOption {
                    id,
                    value: label.into(),
                    label: label.into(),
                    disabled: false,
                }),
                selected,
                TimerId(1),
            );
            let size = select_trigger_size(&select, placeholder, &tokens, &mut engine, scale);
            widths.push(size.width);
            for x in [20.0, 20.2, 20.4, 20.6, 20.8] {
                let bounds = Rect {
                    x,
                    y: 15.0,
                    width: size.width,
                    height: size.height,
                };
                let mut tree = UnstyledTree::default();
                tree.begin_frame(Default::default(), None);
                tree.add_overlay(
                    select_trigger_part(
                        &select,
                        trigger_id,
                        placeholder,
                        Default::default(),
                        &tokens,
                    ),
                    bounds,
                );
                tree.compute_layout(viewport);
                assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
                let mut scene = Scene::new();
                tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
                let (rect, style, align) = scene
                    .commands()
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } if text.as_ref() == label => Some((*rect, *style, *align)),
                        _ => None,
                    })
                    .expect("displayed label");
                let icon_rect = scene
                    .commands()
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::DrawSvg { rect, icon, .. }
                            if *icon == LucideIcon::ChevronDown.icon() =>
                        {
                            Some(*rect)
                        }
                        _ => None,
                    })
                    .expect("Lucide disclosure icon");
                assert!(rect.x + rect.width <= icon_rect.x);
                assert_eq!(
                    rect.y + rect.height * 0.5,
                    icon_rect.y + icon_rect.height * 0.5
                );
                let glyphs = |engine: &mut TextEngine, rect| {
                    engine
                        .layout_glyphs(rect, label, style, align, scale)
                        .iter()
                        .map(|glyph| glyph.cache_key.glyph_id)
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    glyphs(&mut engine, rect),
                    glyphs(
                        &mut engine,
                        Rect {
                            width: rect.width + 64.0,
                            ..rect
                        }
                    ),
                    "scale {scale} at x={x}, {label}"
                );
            }
        }
        assert!(widths.windows(2).all(|pair| pair[0] < pair[1]));
    }
}

#[test]
fn geist_select_trigger_uses_the_shared_border_across_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];
    for (theme, tokens) in themes {
        let style = select_trigger_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("press", PartStateFlags::HOVER | PartStateFlags::PRESSED),
            ("open", PartStateFlags::HOVER | PartStateFlags::OPEN),
            ("focus", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(
                resolved.border_color,
                Some(tokens.border),
                "{theme} {state}"
            );
            assert_eq!(resolved.border_width, Some(1.0), "{theme} {state}");
            let Some(Background::Solid(background)) = resolved.background else {
                panic!("{theme} {state} must have a solid background");
            };
            assert_ne!(background, tokens.border, "{theme} {state}");
            assert!(
                meets_wcag(tokens.fg, background, WcagLevel::AaNormal),
                "{theme} {state} label contrast"
            );
        }
        let focused =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let ring = focused.focus_ring_color.expect("preset focus ring");
        assert!(meets_wcag(ring, tokens.surface, WcagLevel::UiComponent));
    }
}

#[test]
fn select_popup_fits_the_longest_option_and_shrinks_in_a_narrow_window() {
    let tokens = GeistTokens::default();
    let trigger_id = NodeId(1);
    let popup_id = NodeId(2);
    let icon_id = NodeId(4);
    let long_label = "Một lựa chọn có nội dung dài để kiểm tra chiều rộng";
    let mut select = Select::new(
        trigger_id,
        popup_id,
        [(NodeId(3), "Ngắn"), (icon_id, long_label)].map(|(id, label)| SelectOption {
            id,
            value: label.to_owned(),
            label: label.into(),
            disabled: false,
        }),
        Some(NodeId(3)),
        TimerId(1),
    );
    select.handle_event(
        &InputEvent::SemanticAction {
            target: trigger_id,
            action: SemanticAction::Click,
        },
        Timestamp(0),
    );
    let mut text_engine = TextEngine::new();
    let plain_width =
        select_popup_content_width(&select, &tokens, &mut text_engine, 1.25, |_| false);
    let width =
        select_popup_content_width(&select, &tokens, &mut text_engine, 1.25, |id| id == icon_id);
    assert_eq!(
        width - plain_width,
        f64::from(tokens.icon_size + tokens.gap)
    );
    let icon = SvgIcon::parse(LUCIDE_SUN_SVG).unwrap();
    let trigger = Rect {
        x: 20.0,
        y: 20.0,
        width: 32.0,
        height: 32.0,
    };
    for (viewport_width, expected_width) in [(width + 100.0, width), (112.0, 88.0)] {
        let viewport = Size {
            width: viewport_width,
            height: 240.0,
        };
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), Some(trigger_id));
        tree.add_overlay(
            select_trigger_part(&select, trigger_id, "Example", Default::default(), &tokens),
            trigger,
        );
        mount_select_popup_with_icons(
            &mut tree,
            &select,
            trigger,
            width,
            viewport,
            &tokens,
            |id| (id == icon_id).then(|| icon.clone()),
        );
        tree.compute_layout(viewport);
        let bounds = tree.bounds_of(popup_id).unwrap();
        assert_eq!(bounds.width, expected_width);
        assert!(bounds.x + bounds.width <= viewport.width - 12.0);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        assert!(scene.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::DrawText { text, style, .. }
                if text.as_ref() == long_label && style.overflow == TextOverflow::Ellipsis)
        }));
    }
}

#[test]
fn system_label_fits_on_one_line_at_fractional_scale() {
    let tokens = GeistTokens::default();
    let trigger_id = NodeId(1);
    let option_id = NodeId(3);
    let mut select = Select::new(
        trigger_id,
        NodeId(2),
        [SelectOption {
            id: option_id,
            value: "system".into(),
            label: "System".into(),
            disabled: false,
        }],
        Some(option_id),
        TimerId(1),
    );
    select.handle_event(
        &InputEvent::SemanticAction {
            target: trigger_id,
            action: SemanticAction::Click,
        },
        Timestamp(0),
    );
    let icon = SvgIcon::parse(LUCIDE_SUN_SVG).unwrap();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 300.0,
        height: 240.0,
    };
    for scale in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
        let width = select_popup_content_width(&select, &tokens, &mut engine, scale, |_| true);
        for x in [30.0, 30.2, 30.4, 30.6, 30.8] {
            let trigger = Rect {
                x,
                y: 20.0,
                width: 32.0,
                height: 32.0,
            };
            let mut tree = UnstyledTree::default();
            tree.begin_frame(Default::default(), Some(trigger_id));
            tree.add_overlay(
                select_trigger_part(&select, trigger_id, "Theme", Default::default(), &tokens),
                trigger,
            );
            mount_select_popup_with_icons(
                &mut tree,
                &select,
                trigger,
                width,
                viewport,
                &tokens,
                |_| Some(icon.clone()),
            );
            tree.compute_layout(viewport);
            assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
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
                    } if text.as_ref() == "System" => Some((*rect, text.as_ref(), *style, *align)),
                    _ => None,
                })
                .expect("System option label");
            let lines = engine.line_metrics(rect, text, style, align, scale);
            assert_eq!(lines.len(), 1, "scale {scale} at x={x}, width={width}");
            let full_rect = Rect {
                width: rect.width + 64.0,
                ..rect
            };
            let full_glyphs = engine
                .layout_glyphs(full_rect, text, style, align, scale)
                .iter()
                .map(|glyph| glyph.cache_key.glyph_id)
                .collect::<Vec<_>>();
            let fitted_glyphs = engine
                .layout_glyphs(rect, text, style, align, scale)
                .iter()
                .map(|glyph| glyph.cache_key.glyph_id)
                .collect::<Vec<_>>();
            assert_eq!(fitted_glyphs, full_glyphs, "scale {scale} at x={x}");
        }
    }
}
