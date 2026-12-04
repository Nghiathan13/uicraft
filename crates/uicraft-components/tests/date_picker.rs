use uicraft::prelude::*;
use uicraft_components::{
    calendar::{CalendarIds, calendar_size},
    date_picker::{
        date_picker_trigger_part, date_picker_trigger_part_labelled, date_picker_trigger_style,
        measure_date_picker_trigger_width, mount_date_picker_popup,
    },
    tokens::GeistTokens,
};

const ID_LABEL: NodeId = NodeId(9);
const ID_TRIGGER: NodeId = NodeId(10);
const ID_POPUP: NodeId = NodeId(11);
const ID_BG_OVERLAY: NodeId = NodeId(900);

fn sample_calendar_ids() -> CalendarIds {
    CalendarIds {
        panel_id: NodeId(100),
        heading_id: NodeId(101),
        prev_id: NodeId(102),
        next_id: NodeId(103),
        grid_id: NodeId(104),
        weekday_ids: [
            NodeId(110),
            NodeId(111),
            NodeId(112),
            NodeId(113),
            NodeId(114),
            NodeId(115),
            NodeId(116),
        ],
    }
}

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn date_picker_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = date_picker_trigger_style(&tokens);
        let resting = style.resolve(&PartState::new());
        assert_eq!(resting.radius, Some(tokens.radius_ctrl));
        assert_eq!(resting.text_align, Some(TextAlign::Left));

        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("open", PartStateFlags::OPEN),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
            (
                "open+focus-visible",
                PartStateFlags::OPEN | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} date_picker {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("trigger text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} trigger {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg_muted, bg, WcagLevel::AaNormal),
                "{theme} trigger {state} placeholder/icon fg_muted vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, bg)
            );

            assert_eq!(resolved.border_color, Some(tokens.border));
            assert_eq!(resolved.border_width, Some(1.0));

            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("trigger focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} trigger {state} focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
                assert!(
                    meets_wcag(ring, tokens.surface, WcagLevel::UiComponent),
                    "{theme} trigger {state} focus ring vs surface ({:.2}:1)",
                    contrast_ratio(ring, tokens.surface)
                );
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} trigger {state} focus ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
            }
        }

        let disabled = style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(disabled.focus_ring_width, Some(0.0));
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.date_picker.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6
        text_color = "#fafafa"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom = date_picker_trigger_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom.radius, Some(6.0));
}

#[test]
fn date_picker_mounts_closed_disabled_open_flips_clamps_and_passes_wai_aria() {
    let tokens = GeistTokens::default();
    let ids = sample_calendar_ids();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 900.0,
        height: 640.0,
    };
    let trig_w =
        measure_date_picker_trigger_width("Pick a date", &tokens, &mut engine, 1.0).max(180.0);
    let anchor = Rect {
        x: 40.0,
        y: 80.0,
        width: trig_w,
        height: f64::from(tokens.ctrl_height),
    };

    let initial = CalendarDate::new(2026, 11, 25);
    let mut picker = DatePicker::new(ID_TRIGGER, ID_POPUP, initial)
        .with_today(initial)
        .with_min_date(CalendarDate::new(2026, 11, 5))
        .with_max_date(CalendarDate::new(2026, 12, 20))
        .with_month_nav_ids(ids.prev_id, ids.next_id)
        .with_inner_ids(
            [ids.panel_id, ids.heading_id, ids.grid_id]
                .into_iter()
                .chain(ids.weekday_ids),
        );

    let mount_and_audit =
        |picker: &DatePicker, anchor_rect: Rect, vp: Size, focused: Option<NodeId>| {
            let prev = Button::new(ids.prev_id).with_disabled(!picker.calendar().can_prev_month());
            let next = Button::new(ids.next_id).with_disabled(!picker.calendar().can_next_month());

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
                    .semantics(SemanticsNode::new(ID_LABEL, Role::Label, "Release date")),
                Rect {
                    x: anchor_rect.x,
                    y: anchor_rect.y - 24.0,
                    width: anchor_rect.width,
                    height: f64::from(tokens.line_height),
                },
            );
            tree.add_overlay(
                date_picker_trigger_part_labelled(
                    picker,
                    "Release date",
                    Some(ID_LABEL),
                    "Pick a date",
                    tokens.control_layout(anchor_rect.width as f32),
                    &tokens,
                )
                .z_index(1),
                anchor_rect,
            );
            // Background page chrome at z_index(10) overlapping the popup region to verify z-order >= 26.
            tree.add_overlay(
                PartSpec::new(ID_BG_OVERLAY)
                    .z_index(10)
                    .interactive(true)
                    .semantics(SemanticsNode::new(
                        ID_BG_OVERLAY,
                        Role::Region,
                        "Page content",
                    )),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: vp.width,
                    height: vp.height,
                },
            );
            let popup_rect = mount_date_picker_popup(
                &mut tree,
                picker,
                ids,
                &prev,
                &next,
                anchor_rect,
                vp,
                &tokens,
            );
            tree.compute_layout(vp);
            let semantics = tree.semantics_tree();
            let violations = audit_semantics_tree(&semantics);
            assert!(violations.is_empty(), "ARIA violations: {violations:?}");
            (tree, semantics, popup_rect)
        };

    // 1. Closed state.
    let (mut closed_tree, closed_sem, closed_popup) =
        mount_and_audit(&picker, anchor, viewport, None);
    assert!(closed_popup.is_none());
    let closed_trig = closed_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(closed_trig.role, Role::ComboBox);
    assert_eq!(closed_trig.labelled_by, [ID_LABEL]);
    assert_eq!(closed_trig.expanded, Some(false));
    assert!(!closed_trig.disabled);
    assert!(closed_trig.controls.is_empty());
    assert_eq!(closed_trig.value_text.as_deref(), Some("2026-11-25"));
    assert!(closed_sem.find(ID_POPUP).is_none());
    assert_eq!(
        closed_tree.cursor_for(Some(ID_TRIGGER)),
        CursorIcon::Pointer
    );

    let mut closed_scene = Scene::new();
    closed_tree.paint(&mut PaintCx::new(viewport, &mut closed_scene), None);
    assert_eq!(
        closed_scene
            .commands()
            .iter()
            .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
            .count(),
        2,
        "closed trigger draws calendar icon + chevron"
    );
    assert!(closed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "2026-11-25")
    }));

    // Empty selection renders muted placeholder cleanly.
    let mut empty_picker = DatePicker::new(ID_TRIGGER, ID_POPUP, initial);
    empty_picker.calendar_mut().clear_selection();
    let (mut empty_tree, empty_sem, _) = mount_and_audit(&empty_picker, anchor, viewport, None);
    assert_eq!(empty_sem.find(ID_TRIGGER).unwrap().value_text, None);
    let mut empty_scene = Scene::new();
    empty_tree.paint(&mut PaintCx::new(viewport, &mut empty_scene), None);
    assert!(empty_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "Pick a date" && style.rgb == GeistTokens::rgb(tokens.fg_muted))
    }));

    // 2. Disabled state.
    let disabled_picker = DatePicker::new(ID_TRIGGER, ID_POPUP, initial).with_disabled(true);
    let (dis_tree, dis_sem, _) = mount_and_audit(&disabled_picker, anchor, viewport, None);
    assert!(dis_sem.find(ID_TRIGGER).unwrap().disabled);
    assert_eq!(
        dis_tree.cursor_for(Some(ID_TRIGGER)),
        CursorIcon::NotAllowed
    );

    // 3. Open state: Role::Dialog (modal=false), polite live heading, Role::Grid, ColumnHeaders & GridCells.
    picker.open_popup();
    let (mut open_tree, open_sem, popup_rect) = mount_and_audit(
        &picker,
        anchor,
        viewport,
        Some(picker.calendar().focus_stop()),
    );
    let popup_rect = popup_rect.expect("open popup rect");
    assert_eq!(popup_rect.x, anchor.x);
    assert!(popup_rect.y > anchor.y + anchor.height);

    let open_trig = open_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(open_trig.expanded, Some(true));
    assert_eq!(open_trig.controls, [ID_POPUP]);

    let dialog = open_sem.find(ID_POPUP).unwrap();
    assert_eq!(dialog.role, Role::Dialog);
    assert!(!dialog.modal);
    assert_eq!(dialog.labelled_by, [ids.heading_id]);
    assert_eq!(dialog.children, [ids.panel_id]);

    let heading = open_sem.find(ids.heading_id).unwrap();
    assert_eq!(heading.role, Role::Heading);
    assert_eq!(heading.live, LiveRegion::Polite);
    assert!(heading.live_atomic);
    assert_eq!(heading.label, "November 2026");

    let grid = open_sem.find(ids.grid_id).unwrap();
    assert_eq!(grid.role, Role::Grid);
    assert_eq!(grid.labelled_by, [ids.heading_id]);
    for (col, &weekday_id) in ids.weekday_ids.iter().enumerate() {
        let wd = open_sem.find(weekday_id).unwrap();
        assert_eq!(wd.role, Role::ColumnHeader);
        assert_eq!(wd.label, CalendarDate::weekday_name(col as u8));
    }
    let nov25_sem = open_sem.find(picker.calendar().day_id(initial)).unwrap();
    assert_eq!(nov25_sem.role, Role::GridCell);
    assert_eq!(nov25_sem.selected, Some(true));
    assert!(!nov25_sem.disabled);
    assert!(
        open_sem
            .find(picker.calendar().day_id(CalendarDate::new(2026, 11, 2)))
            .unwrap()
            .disabled
    );

    // Hit-test verifies z-order >= 26 beats background overlay z_index(10).
    let center = |r: Rect| Point {
        x: r.x + r.width * 0.5,
        y: r.y + r.height * 0.5,
    };
    assert_eq!(
        open_tree.hit_test(center(nov25_sem.bounds)),
        Some(picker.calendar().day_id(initial))
    );
    assert_eq!(open_tree.hit_test(center(heading.bounds)), Some(ID_POPUP));
    assert_eq!(
        open_tree.hit_test(center(open_sem.find(ids.next_id).unwrap().bounds)),
        Some(ids.next_id)
    );

    let mut open_scene = Scene::new();
    open_tree.paint(&mut PaintCx::new(viewport, &mut open_scene), None);
    assert_eq!(
        open_scene
            .commands()
            .iter()
            .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
            .count(),
        4,
        "trigger (calendar + chevron) + calendar (prev + next)"
    );

    // 4. Auto-flip above & viewport clamp near bottom-right edge.
    let edge_anchor = Rect {
        x: viewport.width - 140.0,
        y: viewport.height - 60.0,
        width: 120.0,
        height: f64::from(tokens.ctrl_height),
    };
    let (_, edge_sem, edge_rect) = mount_and_audit(
        &picker,
        edge_anchor,
        viewport,
        Some(picker.calendar().focus_stop()),
    );
    let edge_rect = edge_rect.unwrap();
    let cal_sz = calendar_size(&tokens);
    assert_eq!(edge_rect.width, cal_sz.width);
    assert_eq!(edge_rect.height, cal_sz.height);
    assert!(edge_rect.y + edge_rect.height < edge_anchor.y);
    assert!(edge_rect.x + edge_rect.width <= viewport.width - 12.0);
    assert!(edge_rect.x >= 12.0);
    assert!(edge_rect.y >= 12.0);
    assert_eq!(edge_sem.find(ID_POPUP).unwrap().bounds, edge_rect);

    // 5. Backwards-compatible date_picker_trigger_part passes ARIA audit.
    let mut compat_tree = UnstyledTree::default();
    compat_tree.begin_frame(Default::default(), None);
    compat_tree.add_overlay(
        date_picker_trigger_part(
            &DatePicker::new(ID_TRIGGER, ID_POPUP, initial),
            ID_TRIGGER,
            "Pick a date",
            tokens.control_layout(trig_w as f32),
            &tokens,
        ),
        anchor,
    );
    compat_tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&compat_tree.semantics_tree()).is_empty());
}

#[test]
fn date_picker_trigger_text_fits_without_clipping_across_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let viewport = Size {
        width: 480.0,
        height: 240.0,
    };

    for (label, picker) in [
        (
            "2026-12-30",
            DatePicker::new(ID_TRIGGER, ID_POPUP, CalendarDate::new(2026, 12, 30)),
        ),
        ("Pick a date", {
            let mut p = DatePicker::new(ID_TRIGGER, ID_POPUP, CalendarDate::new(2026, 12, 30));
            p.calendar_mut().clear_selection();
            p
        }),
    ] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let width =
                measure_date_picker_trigger_width("Pick a date", &tokens, &mut engine, scale);
            for x in [16.0, 16.25, 16.5, 16.75] {
                let mut tree = UnstyledTree::default();
                tree.begin_frame(Default::default(), None);
                tree.add_overlay(
                    date_picker_trigger_part_labelled(
                        &picker,
                        "Release date",
                        None,
                        "Pick a date",
                        tokens.control_layout(width as f32),
                        &tokens,
                    ),
                    Rect {
                        x,
                        y: 20.0,
                        width,
                        height: f64::from(tokens.ctrl_height),
                    },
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
                    .unwrap_or_else(|| panic!("missing trigger text `{label}`"));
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
