use uicraft::prelude::*;
use uicraft_components::{
    listbox::{
        listbox_container_part, listbox_container_style, listbox_height, listbox_option_part,
        listbox_option_style, measure_listbox_width, mount_listbox,
    },
    tokens::GeistTokens,
};

const ID_LABEL: NodeId = NodeId(9);
const ID_LISTBOX: NodeId = NodeId(10);
const OPTION_IDS: [NodeId; 5] = [NodeId(20), NodeId(21), NodeId(22), NodeId(23), NodeId(24)];

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_listbox(mode: SelectionMode) -> Listbox {
    Listbox::new(
        [
            ListboxItem {
                id: OPTION_IDS[0],
                label: "GPU acceleration".into(),
                disabled: false,
            },
            ListboxItem {
                id: OPTION_IDS[1],
                label: "Taffy Flexbox layout".into(),
                disabled: false,
            },
            ListboxItem {
                id: OPTION_IDS[2],
                label: "Legacy OpenGL backend".into(),
                disabled: true,
            },
            ListboxItem {
                id: OPTION_IDS[3],
                label: "AccessKit screen reader".into(),
                disabled: false,
            },
            ListboxItem {
                id: OPTION_IDS[4],
                label: "WAI-ARIA 1.2 audit".into(),
                disabled: false,
            },
        ],
        mode,
        TimerId(1),
    )
}

#[test]
fn listbox_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let container = listbox_container_style(&tokens).resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} listbox container must have a solid background");
        };
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));

        let option_style = listbox_option_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("focused", PartStateFlags::FOCUSED),
            ("pressed", PartStateFlags::PRESSED),
            ("selected", PartStateFlags::SELECTED),
            (
                "selected+hover",
                PartStateFlags::SELECTED | PartStateFlags::HOVER,
            ),
            (
                "focused+focus-visible",
                PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
            ),
            (
                "selected+focus-visible",
                PartStateFlags::SELECTED | PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = option_style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(resolved.text_align, Some(TextAlign::Left));
            assert_eq!(resolved.radius, Some(tokens.radius_ctrl));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => container_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("option text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} option {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg, bg, WcagLevel::UiComponent),
                "{theme} checkmark vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("option focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert_eq!(resolved.focus_ring_offset, Some(-1.0));
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} option focus ring vs option bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
                assert!(
                    meets_wcag(ring, container_bg, WcagLevel::UiComponent),
                    "{theme} option focus ring vs container bg ({:.2}:1)",
                    contrast_ratio(ring, container_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} option focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let disabled = option_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            disabled.background,
            Some(Background::Solid(Color::TRANSPARENT))
        );
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(disabled.focus_ring_width, Some(0.0));
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.listbox.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6

        [parts.listbox_option.base]
        bg = "#00000000"
        text_color = "#fafafa"
        text_align = "left"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_container = listbox_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_container.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom_container.radius, Some(6.0));
}

#[test]
fn listbox_mounts_single_and_multi_select_with_wai_aria_vector_checkmarks_and_cursors() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 640.0,
        height: 480.0,
    };

    for (mode, expected_multi) in [
        (SelectionMode::Single, false),
        (SelectionMode::Multiple, true),
    ] {
        let mut lb = sample_listbox(mode);
        lb.set_focused(Some(OPTION_IDS[1]));
        if expected_multi {
            lb.select_all();
        }
        let width = measure_listbox_width(&lb, &tokens, &mut engine, 1.0);
        let height = listbox_height(&lb, &tokens);
        let bounds = Rect {
            x: 24.0,
            y: 48.0,
            width,
            height,
        };

        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), lb.focused());
        tree.add_overlay(
            PartSpec::new(ID_LABEL)
                .z_index(1)
                .semantics(SemanticsNode::new(
                    ID_LABEL,
                    Role::Label,
                    "Enabled capabilities",
                )),
            Rect {
                x: 24.0,
                y: 20.0,
                width,
                height: f64::from(tokens.line_height),
            },
        );
        mount_listbox(
            &mut tree,
            &lb,
            ID_LISTBOX,
            "Enabled capabilities",
            Some(ID_LABEL),
            bounds,
            &tokens,
        );
        tree.compute_layout(viewport);

        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");

        let list_sem = semantics.find(ID_LISTBOX).unwrap();
        assert_eq!(list_sem.role, Role::Listbox);
        assert_eq!(list_sem.multiselectable, expected_multi);
        assert_eq!(list_sem.orientation, Some(Orientation::Vertical));
        assert_eq!(list_sem.labelled_by, [ID_LABEL]);
        assert_eq!(list_sem.set_size, Some(5));
        assert_eq!(list_sem.children, OPTION_IDS);

        for (idx, &opt_id) in OPTION_IDS.iter().enumerate() {
            let opt = semantics.find(opt_id).unwrap();
            assert_eq!(opt.role, Role::ListboxOption);
            assert_eq!(opt.pos_in_set, Some(idx + 1));
            assert_eq!(opt.set_size, Some(5));
            assert_eq!(opt.disabled, idx == 2);
            let expected_selected = if expected_multi { idx != 2 } else { idx == 0 };
            assert_eq!(opt.selected, Some(expected_selected));
        }

        assert_eq!(tree.cursor_for(Some(OPTION_IDS[0])), CursorIcon::Pointer);
        assert_eq!(tree.cursor_for(Some(OPTION_IDS[2])), CursorIcon::NotAllowed);

        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        let svg_count = scene
            .commands()
            .iter()
            .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
            .count();
        assert_eq!(svg_count, if expected_multi { 4 } else { 1 });
        assert!(
            !scene
                .commands()
                .iter()
                .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('✓'))),
            "must never render raw ASCII checkmark"
        );
        assert!(scene.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::DrawText { style, .. } if style.overflow == TextOverflow::Ellipsis)
        }));
        let focused_bounds = semantics.find(OPTION_IDS[1]).unwrap().bounds;
        assert!(scene.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, rect, .. }
                if *width == 2.0 && *color == tokens.ring && rect.width < focused_bounds.width)
        }));
    }

    // Standalone container + option part builders remain compatible and pass WAI-ARIA audit.
    let lb = sample_listbox(SelectionMode::Single);
    let mut direct_tree = UnstyledTree::default();
    direct_tree.begin_frame(Default::default(), None);
    direct_tree.add_overlay(
        listbox_container_part(&lb, ID_LISTBOX, "Options", &tokens),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: listbox_height(&lb, &tokens),
        },
    );
    for (idx, item) in lb.items().iter().enumerate() {
        direct_tree.add_overlay_child(
            ID_LISTBOX,
            listbox_option_part(
                &lb,
                item.id,
                item.label.clone(),
                tokens.control_layout(232.0),
                &tokens,
            ),
            Rect {
                x: 4.0,
                y: 4.0 + idx as f64 * 32.0,
                width: 232.0,
                height: 32.0,
            },
        );
    }
    direct_tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&direct_tree.semantics_tree()).is_empty());
    assert_eq!(
        direct_tree.cursor_for(Some(OPTION_IDS[2])),
        CursorIcon::NotAllowed
    );
}

#[test]
fn measure_listbox_width_fits_all_labels_without_clipping_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let lb = sample_listbox(SelectionMode::Multiple);
    let viewport = Size {
        width: 560.0,
        height: 400.0,
    };
    let height = listbox_height(&lb, &tokens);

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let width = measure_listbox_width(&lb, &tokens, &mut engine, scale);
        for x in [10.0, 10.25, 10.5, 10.75] {
            let mut tree = UnstyledTree::default();
            tree.begin_frame(Default::default(), lb.focus_stop());
            mount_listbox(
                &mut tree,
                &lb,
                ID_LISTBOX,
                "Enabled capabilities",
                None,
                Rect {
                    x,
                    y: 16.0,
                    width,
                    height,
                },
                &tokens,
            );
            tree.compute_layout(viewport);
            assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

            let mut scene = Scene::new();
            tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
            for item in lb.items() {
                let (rect, text, style, align) = scene
                    .commands()
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } if text.as_ref() == item.label => {
                            Some((*rect, text.as_ref(), *style, *align))
                        }
                        _ => None,
                    })
                    .expect("listbox option label draw command");
                let lines = engine.line_metrics(rect, text, style, align, scale);
                assert_eq!(lines.len(), 1, "scale {scale} x={x} label={text}");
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
                    "clipped at scale={scale}, x={x}, label={text}"
                );
            }
        }
    }
}
