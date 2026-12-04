use uicraft::prelude::*;
use uicraft_components::{
    combobox::{
        combobox_input_part, combobox_input_part_labelled, combobox_input_style,
        combobox_option_part, combobox_option_style, combobox_popup_style, combobox_tag_part,
        combobox_tag_style, measure_combobox_popup_width, measure_combobox_tag_width,
        mount_combobox_popup,
    },
    tokens::GeistTokens,
};

const ID_LABEL: NodeId = NodeId(9);
const ID_INPUT: NodeId = NodeId(10);
const ID_POPUP: NodeId = NodeId(11);
const ITEM_IDS: [NodeId; 5] = [NodeId(20), NodeId(21), NodeId(22), NodeId(23), NodeId(24)];
const TAG_IDS: [NodeId; 5] = [NodeId(30), NodeId(31), NodeId(32), NodeId(33), NodeId(34)];

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_items() -> Vec<ComboboxItem> {
    vec![
        ComboboxItem {
            id: ITEM_IDS[0],
            label: "RovingFocus".into(),
            disabled: false,
        },
        ComboboxItem {
            id: ITEM_IDS[1],
            label: "SafePolygon".into(),
            disabled: false,
        },
        ComboboxItem {
            id: ITEM_IDS[2],
            label: "FocusVisible".into(),
            disabled: false,
        },
        ComboboxItem {
            id: ITEM_IDS[3],
            label: "LegacyDrag".into(),
            disabled: true,
        },
        ComboboxItem {
            id: ITEM_IDS[4],
            label: "CrossContainerDnd".into(),
            disabled: false,
        },
    ]
}

fn sample_combobox(multi: bool) -> Combobox {
    if multi {
        Combobox::new_multi(ID_INPUT, ID_POPUP, sample_items())
    } else {
        Combobox::new(ID_INPUT, ID_POPUP, sample_items())
    }
}

#[test]
fn combobox_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        // 1. Input style across resting, hover, open, focused, focus-visible, invalid, disabled.
        let input_style = combobox_input_style(&tokens);
        let resting = input_style.resolve(&PartState::new());
        assert_eq!(resting.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(input_bg)) = resting.background else {
            panic!("{theme} combobox input must have a solid background");
        };
        assert!(
            meets_wcag(tokens.fg, input_bg, WcagLevel::AaNormal),
            "{theme} combobox input fg vs bg ({:.2}:1)",
            contrast_ratio(tokens.fg, input_bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, input_bg, WcagLevel::AaNormal),
            "{theme} combobox placeholder vs bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, input_bg)
        );
        assert!(
            meets_wcag(tokens.fg, input_bg, WcagLevel::UiComponent),
            "{theme} combobox caret vs bg ({:.2}:1)",
            contrast_ratio(tokens.fg, input_bg)
        );

        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("open", PartStateFlags::OPEN),
            ("focused", PartStateFlags::FOCUSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
            ("invalid", PartStateFlags::INVALID),
        ] {
            let resolved = input_style.resolve(&PartState::new().with_flag(flags, true));
            let bg = match resolved.background {
                Some(Background::Solid(c)) => c,
                _ => input_bg,
            };
            let border = resolved.border_color.expect("combobox input border");
            let expected_border = if flags.contains(PartStateFlags::INVALID) {
                tokens.danger
            } else {
                tokens.border_input
            };
            assert_eq!(border, expected_border, "{theme} input {state} border");
            assert!(
                meets_wcag(border, tokens.canvas, WcagLevel::UiComponent),
                "{theme} input {state} border vs canvas ({:.2}:1)",
                contrast_ratio(border, tokens.canvas)
            );
            assert!(
                meets_wcag(border, tokens.surface, WcagLevel::UiComponent),
                "{theme} input {state} border vs surface ({:.2}:1)",
                contrast_ratio(border, tokens.surface)
            );
            assert!(
                meets_wcag(border, bg, WcagLevel::UiComponent),
                "{theme} input {state} border vs bg ({:.2}:1)",
                contrast_ratio(border, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("input focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} input focus ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} input focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let input_disabled = input_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            input_disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(input_disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            input_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(input_disabled.focus_ring_width, Some(0.0));

        // 2. Popup surface border >= 3.0:1 & empty state >= 4.5:1.
        let popup = combobox_popup_style(&tokens).resolve(&PartState::new());
        assert_eq!(popup.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(popup_bg)) = popup.background else {
            panic!("{theme} combobox popup must have a solid background");
        };
        assert_eq!(popup.border_color, Some(tokens.border_strong));
        assert_eq!(popup.border_width, Some(1.0));
        assert!(
            meets_wcag(tokens.fg_muted, popup_bg, WcagLevel::AaNormal),
            "{theme} popup empty-state fg_muted vs popup_bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, popup_bg)
        );

        // 3. Option rows across resting, highlighted, hover, pressed, selected.
        let option_style = combobox_option_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("highlighted", PartStateFlags::HIGHLIGHTED),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("selected", PartStateFlags::SELECTED),
            (
                "selected+highlighted",
                PartStateFlags::SELECTED | PartStateFlags::HIGHLIGHTED,
            ),
        ] {
            let resolved = option_style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(resolved.text_align, Some(TextAlign::Left));
            assert_eq!(resolved.radius, Some(tokens.radius_ctrl));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => popup_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("option text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} option {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg, bg, WcagLevel::UiComponent),
                "{theme} option {state} checkmark vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg, bg)
            );
        }
        let opt_disabled =
            option_style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            opt_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );

        // 4. Removable tag chips across resting, hover, pressed, focus-visible, disabled.
        let tag_style = combobox_tag_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = tag_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} tag {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("tag text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} tag {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert_eq!(resolved.border_color, Some(tokens.border));
            assert_eq!(resolved.border_width, Some(1.0));
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("tag focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} tag focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }
        let tag_disabled = tag_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            tag_disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(
            tag_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(tag_disabled.focus_ring_width, Some(0.0));
    }

    // Per-component TOML overrides win over defaults.
    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.combobox.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6

        [parts.combobox_popup.base]
        bg = "#101014"
        border_width = 1
        border_color = "#737373"

        [parts.combobox_tag.base]
        bg = "#1c1c22"
        border_width = 1
        border_color = "#737373"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    assert_eq!(
        combobox_input_style(&custom_tokens)
            .resolve(&PartState::new())
            .background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(
        combobox_popup_style(&custom_tokens)
            .resolve(&PartState::new())
            .background,
        Some(Background::Solid(Color::from_rgb8(0x10, 0x10, 0x14)))
    );
    assert_eq!(
        combobox_tag_style(&custom_tokens)
            .resolve(&PartState::new())
            .background,
        Some(Background::Solid(Color::from_rgb8(0x1c, 0x1c, 0x22)))
    );
}

#[test]
fn combobox_mounts_closed_open_filtered_empty_disabled_and_multi_tags_with_wai_aria_audit() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 800.0,
        height: 600.0,
    };
    let anchor = Rect {
        x: 40.0,
        y: 80.0,
        width: 260.0,
        height: f64::from(tokens.ctrl_height),
    };

    let mut combo = sample_combobox(true);
    let popup_w = measure_combobox_popup_width(&combo, &tokens, &mut engine, 1.0);

    let mut mount_and_audit =
        |combo: &Combobox, anchor_rect: Rect, width: f64, vp: Size, focused: Option<NodeId>| {
            let mut tree = UnstyledTree::default();
            tree.on_input_event(&InputEvent::KeyDown {
                key: Key::Tab,
                repeat: false,
                modifiers: Modifiers::default(),
            });
            tree.begin_frame(Default::default(), focused);
            tree.add_overlay(
                PartSpec::new(ID_LABEL)
                    .z_index(1)
                    .semantics(SemanticsNode::new(ID_LABEL, Role::Label, "UI primitives")),
                Rect {
                    x: anchor_rect.x,
                    y: anchor_rect.y - 24.0,
                    width: anchor_rect.width,
                    height: f64::from(tokens.line_height),
                },
            );
            tree.add_overlay(
                combobox_input_part_labelled(
                    combo,
                    "UI primitives",
                    Some(ID_LABEL),
                    "Filter primitives...",
                    tokens.control_layout(anchor_rect.width as f32),
                    &tokens,
                )
                .z_index(1),
                anchor_rect,
            );
            for (idx, item) in combo.selected_items().into_iter().enumerate() {
                let tag_w = measure_combobox_tag_width(&item.label, &tokens, &mut engine, 1.0);
                tree.add_overlay(
                    combobox_tag_part(
                        TAG_IDS[idx],
                        &item.label,
                        combo.is_disabled(),
                        false,
                        tokens.control_layout(tag_w as f32),
                        &tokens,
                    )
                    .z_index(1),
                    Rect {
                        x: anchor_rect.x + idx as f64 * 128.0,
                        y: anchor_rect.y - 64.0,
                        width: tag_w,
                        height: f64::from(tokens.ctrl_height),
                    },
                );
            }
            mount_combobox_popup(
                &mut tree,
                combo,
                "UI primitives",
                anchor_rect,
                width.max(anchor_rect.width),
                vp,
                &tokens,
            );
            tree.compute_layout(vp);
            tree.prepare_text_parts(&mut engine, 1.0);
            let semantics = tree.semantics_tree();
            let violations = audit_semantics_tree(&semantics);
            assert!(violations.is_empty(), "ARIA violations: {violations:?}");
            (tree, semantics)
        };

    // 1. Closed state.
    let (closed_tree, closed_sem) = mount_and_audit(&combo, anchor, popup_w, viewport, None);
    let closed_input = closed_sem.find(ID_INPUT).unwrap();
    assert_eq!(closed_input.role, Role::ComboBox);
    assert_eq!(closed_input.labelled_by, [ID_LABEL]);
    assert_eq!(closed_input.expanded, Some(false));
    assert!(closed_input.controls.is_empty());
    assert_eq!(closed_input.active_descendant, None);
    assert_eq!(
        closed_input.placeholder.as_deref(),
        Some("Filter primitives...")
    );
    assert!(closed_sem.find(ID_POPUP).is_none());
    assert_eq!(closed_tree.cursor_for(Some(ID_INPUT)), CursorIcon::Text);

    // 2. Open + multi-select state.
    combo.handle_event(&InputEvent::SemanticAction {
        target: ID_INPUT,
        action: SemanticAction::Click,
    });
    combo.handle_event(&InputEvent::KeyDown {
        key: Key::Enter,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let (mut open_tree, open_sem) =
        mount_and_audit(&combo, anchor, popup_w, viewport, Some(ID_INPUT));
    let open_input = open_sem.find(ID_INPUT).unwrap();
    assert_eq!(open_input.expanded, Some(true));
    assert_eq!(open_input.controls, [ID_POPUP]);
    assert_eq!(open_input.active_descendant, Some(ITEM_IDS[0]));

    let listbox = open_sem.find(ID_POPUP).unwrap();
    assert_eq!(listbox.role, Role::Listbox);
    assert!(listbox.multiselectable);
    assert_eq!(listbox.orientation, Some(Orientation::Vertical));
    assert_eq!(listbox.set_size, Some(5));
    assert_eq!(listbox.children, ITEM_IDS);

    let tag_btn = open_sem.find(TAG_IDS[0]).unwrap();
    assert_eq!(tag_btn.role, Role::Button);
    assert_eq!(tag_btn.label, "Remove RovingFocus");
    assert_eq!(open_tree.cursor_for(Some(TAG_IDS[0])), CursorIcon::Pointer);
    assert_eq!(open_tree.cursor_for(Some(ITEM_IDS[0])), CursorIcon::Pointer);
    assert_eq!(
        open_tree.cursor_for(Some(ITEM_IDS[3])),
        CursorIcon::NotAllowed
    );

    let mut open_scene = Scene::new();
    open_tree.paint(&mut PaintCx::new(viewport, &mut open_scene), None);
    // Vector SVGs: chevron on input + vector × on tag chip + checkmark on selected option = 3 SVGs; 0 raw ASCII ✓ or ×.
    let svg_count = open_scene
        .commands()
        .iter()
        .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
        .count();
    assert_eq!(svg_count, 3);
    assert!(!open_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('✓') || text.contains('×'))
    }));
    // Focused input paints caret bar & focus ring.
    assert!(open_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == tokens.ring)
    }));

    // 3. Filtered state ("poly").
    combo.set_query("poly");
    let (_, filtered_sem) = mount_and_audit(&combo, anchor, popup_w, viewport, Some(ID_INPUT));
    assert_eq!(filtered_sem.find(ID_POPUP).unwrap().set_size, Some(1));
    assert_eq!(
        filtered_sem.find(ID_INPUT).unwrap().active_descendant,
        Some(ITEM_IDS[1])
    );

    // 4. Empty match state ("zzz").
    combo.set_query("zzz");
    let (mut empty_tree, empty_sem) =
        mount_and_audit(&combo, anchor, popup_w, viewport, Some(ID_INPUT));
    assert_eq!(empty_sem.find(ID_POPUP).unwrap().set_size, Some(0));
    assert!(empty_sem.find(ID_POPUP).unwrap().children.is_empty());
    assert_eq!(empty_sem.find(ID_INPUT).unwrap().active_descendant, None);
    let mut empty_scene = Scene::new();
    empty_tree.paint(&mut PaintCx::new(viewport, &mut empty_scene), None);
    assert!(empty_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "No matching options"
                && style.rgb == GeistTokens::rgb(tokens.fg_muted))
    }));

    // 5. Disabled state.
    let disabled = sample_combobox(false).with_disabled(true);
    let (dis_tree, dis_sem) = mount_and_audit(&disabled, anchor, popup_w, viewport, None);
    assert!(dis_sem.find(ID_INPUT).unwrap().disabled);
    assert_eq!(dis_tree.cursor_for(Some(ID_INPUT)), CursorIcon::NotAllowed);

    // 6. Auto-flip above near bottom edge & clamp horizontally near right edge + narrow viewport width clamping.
    let edge_anchor = Rect {
        x: viewport.width - 80.0,
        y: viewport.height - 48.0,
        width: 260.0,
        height: 32.0,
    };
    combo.set_query("");
    let (_, edge_sem) = mount_and_audit(&combo, edge_anchor, popup_w, viewport, Some(ID_INPUT));
    let flipped = edge_sem.find(ID_POPUP).unwrap().bounds;
    assert!(flipped.y + flipped.height < edge_anchor.y);
    assert!(flipped.x + flipped.width <= viewport.width - 12.0);
    assert!(flipped.x >= 12.0);

    let narrow_vp = Size {
        width: 120.0,
        height: 240.0,
    };
    let narrow_anchor = Rect {
        x: 16.0,
        y: 16.0,
        width: 80.0,
        height: 32.0,
    };
    let (_, narrow_sem) =
        mount_and_audit(&combo, narrow_anchor, popup_w, narrow_vp, Some(ID_INPUT));
    let narrow_popup = narrow_sem.find(ID_POPUP).unwrap().bounds;
    assert!(narrow_popup.width <= 96.0);
    assert!(narrow_popup.x + narrow_popup.width <= narrow_vp.width - 12.0);

    // 7. Standalone `combobox_input_part` and `combobox_option_part` remain compatible.
    let mut direct_tree = UnstyledTree::default();
    let open_single = {
        let mut s = sample_combobox(false);
        s.open();
        s
    };
    direct_tree.begin_frame(Default::default(), None);
    direct_tree.add_overlay(
        combobox_input_part(
            &open_single,
            "Pick...",
            tokens.control_layout(220.0),
            &tokens,
        ),
        Rect {
            x: 16.0,
            y: 16.0,
            width: 220.0,
            height: 32.0,
        },
    );
    direct_tree.add_overlay(
        PartSpec::new(ID_POPUP).semantics(
            SemanticsNode::new(ID_POPUP, Role::Listbox, "Options")
                .with_orientation(Orientation::Vertical),
        ),
        Rect {
            x: 16.0,
            y: 54.0,
            width: 220.0,
            height: 168.0,
        },
    );
    for (idx, item) in open_single.items().iter().enumerate() {
        direct_tree.add_overlay_child(
            ID_POPUP,
            combobox_option_part(&open_single, item, tokens.control_layout(212.0), &tokens),
            Rect {
                x: 20.0,
                y: 58.0 + idx as f64 * 32.0,
                width: 212.0,
                height: 32.0,
            },
        );
    }
    direct_tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&direct_tree.semantics_tree()).is_empty());
    assert_eq!(
        direct_tree.cursor_for(Some(ITEM_IDS[3])),
        CursorIcon::NotAllowed
    );
}

#[test]
fn combobox_popup_and_tag_widths_fit_without_clipping_at_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut combo = sample_combobox(true);
    combo.open();
    let viewport = Size {
        width: 640.0,
        height: 480.0,
    };

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let popup_w = measure_combobox_popup_width(&combo, &tokens, &mut engine, scale);
        for x in [10.0, 10.25, 10.5, 10.75] {
            let anchor = Rect {
                x,
                y: 48.0,
                width: popup_w,
                height: f64::from(tokens.ctrl_height),
            };
            let mut tree = UnstyledTree::default();
            tree.begin_frame(Default::default(), Some(ID_INPUT));
            tree.add_overlay(
                combobox_input_part(
                    &combo,
                    "Filter primitives...",
                    tokens.control_layout(popup_w as f32),
                    &tokens,
                ),
                anchor,
            );
            mount_combobox_popup(
                &mut tree,
                &combo,
                "UI primitives",
                anchor,
                popup_w,
                viewport,
                &tokens,
            );
            for (idx, item) in combo.items().iter().enumerate() {
                let tag_w = measure_combobox_tag_width(&item.label, &tokens, &mut engine, scale);
                tree.add_overlay(
                    combobox_tag_part(
                        TAG_IDS[idx],
                        &item.label,
                        false,
                        false,
                        tokens.control_layout(tag_w as f32),
                        &tokens,
                    ),
                    Rect {
                        x,
                        y: 260.0 + idx as f64 * 36.0,
                        width: tag_w,
                        height: f64::from(tokens.ctrl_height),
                    },
                );
            }
            tree.compute_layout(viewport);
            assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

            let mut scene = Scene::new();
            tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
            for item in combo.items() {
                let matches: Vec<_> = scene
                    .commands()
                    .iter()
                    .filter_map(|cmd| match cmd {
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
                    .collect();
                assert_eq!(
                    matches.len(),
                    2,
                    "popup option + tag chip for {}",
                    item.label
                );
                for (rect, text, style, align) in matches {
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

            // Empty state text ("No matching options") also fits without clipping at fractional scales.
            let mut empty_combo = sample_combobox(true);
            empty_combo.open();
            empty_combo.set_query("zzz");
            let mut empty_tree = UnstyledTree::default();
            empty_tree.begin_frame(Default::default(), Some(ID_INPUT));
            empty_tree.add_overlay(
                combobox_input_part(
                    &empty_combo,
                    "Filter primitives...",
                    tokens.control_layout(popup_w as f32),
                    &tokens,
                ),
                anchor,
            );
            mount_combobox_popup(
                &mut empty_tree,
                &empty_combo,
                "UI primitives",
                anchor,
                popup_w,
                viewport,
                &tokens,
            );
            empty_tree.compute_layout(viewport);
            let mut empty_scene = Scene::new();
            empty_tree.paint(&mut PaintCx::new(viewport, &mut empty_scene), None);
            let (rect, text, style, align) = empty_scene
                .commands()
                .iter()
                .find_map(|cmd| match cmd {
                    DrawCmd::DrawText {
                        rect,
                        text,
                        style,
                        align,
                    } if text.as_ref() == "No matching options" => {
                        Some((*rect, text.as_ref(), *style, *align))
                    }
                    _ => None,
                })
                .expect("empty state text");
            assert_eq!(
                engine.line_metrics(rect, text, style, align, scale).len(),
                1
            );
            let full_glyphs: Vec<_> = engine
                .layout_glyphs(
                    Rect {
                        width: rect.width + 64.0,
                        ..rect
                    },
                    text,
                    style,
                    align,
                    scale,
                )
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
                "empty state clipped at scale={scale} x={x}"
            );
        }
    }
}
