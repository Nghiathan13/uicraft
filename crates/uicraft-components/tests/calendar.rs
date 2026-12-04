use uicraft::prelude::*;
use uicraft_components::{
    calendar::{
        CalendarIds, calendar_day_part, calendar_day_style, calendar_nav_button_style,
        calendar_panel_style, calendar_range_middle_style, calendar_size, mount_calendar,
    },
    tokens::GeistTokens,
};

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_ids() -> CalendarIds {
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

#[test]
fn calendar_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        // 1. Panel surface border >= 3.0:1, heading & weekday headers >= 4.5:1
        let panel = calendar_panel_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel.background else {
            panic!("{theme} calendar panel must have a solid background");
        };
        assert_eq!(panel.border_color, Some(tokens.border));
        assert_eq!(panel.border_width, Some(1.0));
        assert!(
            meets_wcag(tokens.fg, panel_bg, WcagLevel::AaNormal),
            "{theme} heading vs panel_bg ({:.2}:1)",
            contrast_ratio(tokens.fg, panel_bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, panel_bg, WcagLevel::AaNormal),
            "{theme} weekday header vs panel_bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, panel_bg)
        );

        // 2. Nav buttons across resting, hover, pressed, focus-visible, disabled
        let nav_style = calendar_nav_button_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = nav_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} nav {state} must have solid bg");
            };
            let fg = color_from_rgb(resolved.text_color.expect("nav chevron color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} nav {state} chevron vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert_eq!(resolved.border_color, Some(tokens.border));
            assert_eq!(resolved.border_width, Some(1.0));
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("nav focus ring");
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} nav ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} nav ring vs panel_bg ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
            }
        }
        let nav_disabled = nav_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            nav_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(nav_disabled.focus_ring_width, Some(0.0));

        // 3. Day cells across resting, hover, pressed, selected, selected+hover, focus-visible
        let day_style = calendar_day_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("selected", PartStateFlags::SELECTED),
            (
                "selected+hover",
                PartStateFlags::SELECTED | PartStateFlags::HOVER,
            ),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
            (
                "selected+focus-visible",
                PartStateFlags::SELECTED | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = day_style.resolve(&PartState::new().with_flag(flags, true));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => panel_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("day numeral color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} day {state} numeral vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::SELECTED) {
                assert_eq!(resolved.font_bold, Some(true));
                assert!(
                    meets_wcag(bg, panel_bg, WcagLevel::UiComponent),
                    "{theme} selected day fill vs panel ({:.2}:1)",
                    contrast_ratio(bg, panel_bg)
                );
            }
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("day focus ring");
                let ring_bg = if resolved.focus_ring_offset.unwrap_or(0.0) > 0.0 {
                    panel_bg
                } else {
                    bg
                };
                assert!(
                    meets_wcag(ring, ring_bg, WcagLevel::UiComponent),
                    "{theme} day {state} focus ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, ring_bg)
                );
            }
        }
        let day_disabled = day_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            day_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(day_disabled.focus_ring_width, Some(0.0));

        // 4. Range-middle days
        let mid_style = calendar_range_middle_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = mid_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} range_middle {state} must have solid bg");
            };
            let fg = color_from_rgb(resolved.text_color.expect("range_middle fg"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} range_middle {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("range_middle focus ring");
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} range_middle focus ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
            }
        }
    }

    // Theme override check
    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.calendar.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6

        [parts.calendar_day.base]
        bg = "#00000000"
        text_color = "#fafafa"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_panel = calendar_panel_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_panel.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom_panel.radius, Some(6.0));
}

#[test]
fn calendar_mounts_single_and_range_modes_with_wai_aria_vectors_and_stable_six_week_height() {
    let tokens = GeistTokens::default();
    let ids = sample_ids();
    let viewport = Size {
        width: 480.0,
        height: 480.0,
    };

    // Stable 6-week size across 4-row (Feb 2026), 5-row (Feb 2024 leap), and 6-row (Aug 2026) months
    let expected_size = calendar_size(&tokens);
    let mut prev_rect = None;
    for (year, month, day) in [(2026, 2, 1), (2024, 2, 29), (2026, 8, 15)] {
        let cal = Calendar::new(
            CalendarDate::new(year, month, day),
            CalendarSelectionMode::Single,
        );
        let prev = Button::new(ids.prev_id);
        let next = Button::new(ids.next_id);
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), None);
        let rect = mount_calendar(
            &mut tree,
            &cal,
            ids,
            &prev,
            &next,
            Point { x: 20.0, y: 20.0 },
            &tokens,
        );
        assert_eq!(rect.width, expected_size.width);
        assert_eq!(rect.height, expected_size.height);
        if let Some(prev_r) = prev_rect {
            assert_eq!(rect, prev_r);
        }
        prev_rect = Some(rect);
    }

    // Full WAI-ARIA audit for Single and Range modes with min/max & today indicator
    for (mode, expected_multi) in [
        (CalendarSelectionMode::Single, false),
        (CalendarSelectionMode::Range, true),
    ] {
        let mut cal = Calendar::new(CalendarDate::new(2026, 11, 25), mode)
            .with_min_date(CalendarDate::new(2026, 11, 5))
            .with_max_date(CalendarDate::new(2026, 12, 20))
            .with_today(CalendarDate::new(2026, 11, 25));
        if mode == CalendarSelectionMode::Range {
            cal.clear_selection();
            for day in [20, 25] {
                cal.handle_event(&InputEvent::SemanticAction {
                    target: cal.day_id(CalendarDate::new(2026, 11, day)),
                    action: SemanticAction::Click,
                });
            }
        }
        cal.set_grid_focused(true);

        let prev = Button::new(ids.prev_id).with_disabled(!cal.can_prev_month());
        let next = Button::new(ids.next_id).with_disabled(!cal.can_next_month());

        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), Some(cal.focus_stop()));
        mount_calendar(
            &mut tree,
            &cal,
            ids,
            &prev,
            &next,
            Point { x: 16.0, y: 16.0 },
            &tokens,
        );
        tree.compute_layout(viewport);

        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");

        let heading = semantics.find(ids.heading_id).unwrap();
        assert_eq!(heading.role, Role::Heading);
        assert_eq!(heading.level, Some(2));
        assert_eq!(heading.live, LiveRegion::Polite);
        assert!(heading.live_atomic);
        assert_eq!(heading.label, "November 2026");

        let prev_sem = semantics.find(ids.prev_id).unwrap();
        assert_eq!(prev_sem.role, Role::Button);
        assert_eq!(prev_sem.label, "Previous month");
        assert!(prev_sem.disabled);
        assert_eq!(tree.cursor_for(Some(ids.prev_id)), CursorIcon::NotAllowed);

        let next_sem = semantics.find(ids.next_id).unwrap();
        assert_eq!(next_sem.role, Role::Button);
        assert_eq!(next_sem.label, "Next month");
        assert!(!next_sem.disabled);
        assert_eq!(tree.cursor_for(Some(ids.next_id)), CursorIcon::Pointer);

        let grid = semantics.find(ids.grid_id).unwrap();
        assert_eq!(grid.role, Role::Grid);
        assert_eq!(grid.labelled_by, [ids.heading_id]);
        assert_eq!(grid.multiselectable, expected_multi);
        assert_eq!(grid.children.len(), 1 + cal.week_count());
        let heading_row = semantics.find(grid.children[0]).unwrap();
        assert_eq!(heading_row.role, Role::GridRow);
        assert_eq!(heading_row.children, ids.weekday_ids);

        for (col, wd_id) in ids.weekday_ids.iter().enumerate() {
            let wd = semantics.find(*wd_id).unwrap();
            assert_eq!(wd.role, Role::ColumnHeader);
            assert_eq!(wd.label, CalendarDate::weekday_name(col as u8));
        }

        let disabled_cell = cal.day_id(CalendarDate::new(2026, 11, 2));
        assert!(semantics.find(disabled_cell).unwrap().disabled);
        assert_eq!(tree.cursor_for(Some(disabled_cell)), CursorIcon::NotAllowed);

        let selected_cell = cal.day_id(CalendarDate::new(2026, 11, 25));
        let selected_sem = semantics.find(selected_cell).unwrap();
        assert_eq!(selected_sem.role, Role::GridCell);
        assert_eq!(selected_sem.label, "Wednesday, November 25, 2026");
        assert_eq!(selected_sem.selected, Some(true));
        assert!(selected_sem.current_date);
        assert_eq!(selected_sem.column_index, Some(4));
        assert!(!selected_sem.disabled);
        assert_eq!(tree.cursor_for(Some(selected_cell)), CursorIcon::Pointer);

        if mode == CalendarSelectionMode::Range {
            let mid = cal.day_id(CalendarDate::new(2026, 11, 22));
            assert_eq!(semantics.find(mid).unwrap().selected, Some(true));
        }

        // Paint & verify SVG chevrons, today dot, range-middle fill, and zero raw "<" / ">" text
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        assert_eq!(
            scene
                .commands()
                .iter()
                .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
                .count(),
            2,
            "prev and next buttons must draw vector chevrons"
        );
        assert!(
            !scene.commands().iter().any(|cmd| {
                matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "<" || text.as_ref() == ">")
            }),
            "must never draw raw ASCII < or >"
        );
        assert!(scene.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
                if (rect.width - 3.5).abs() < 0.01 && *color == tokens.primary_fg)
        }));
    }

    // Calendar day parts can also be mounted by a caller using the calendar's row semantics.
    let cal = Calendar::new(
        CalendarDate::new(2026, 1, 15),
        CalendarSelectionMode::Single,
    );
    let mut direct_tree = UnstyledTree::default();
    direct_tree.begin_frame(Default::default(), None);
    direct_tree.add_overlay(
        PartSpec::new(ids.grid_id).semantics(cal.grid_semantics(
            ids.grid_id,
            cal.month_year_label(),
            None,
            Rect::default(),
        )),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 248.0,
            height: 212.0,
        },
    );
    let cells = cal.month_cells();
    for week in cells.chunk_by(|a, b| a.1 == b.1) {
        let row = week[0].1;
        let bounds = Rect {
            x: 0.0,
            y: row as f64 * 36.0,
            width: 248.0,
            height: 32.0,
        };
        let row = cal.week_semantics(row, week.iter().map(|&(date, _, _)| date), bounds);
        let row_id = row.id;
        direct_tree.add_overlay_child(ids.grid_id, PartSpec::new(row_id).semantics(row), bounds);
        for &(date, _, col) in week {
            direct_tree.add_overlay_child(
                row_id,
                calendar_day_part(&cal, date, &tokens),
                Rect {
                    x: col as f64 * 36.0,
                    width: 32.0,
                    ..bounds
                },
            );
        }
    }
    direct_tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&direct_tree.semantics_tree()).is_empty());
}

#[test]
fn two_calendars_in_one_tree_keep_separate_days_and_week_rows() {
    let today = CalendarDate::new(2026, 11, 25);
    let mut left = Calendar::new(today, CalendarSelectionMode::Single).with_today(today);
    let mut right = Calendar::new(today, CalendarSelectionMode::Single);
    let left_ids = sample_ids();
    let offset = |id: NodeId| NodeId(id.0 + 100);
    let right_ids = CalendarIds {
        panel_id: offset(left_ids.panel_id),
        heading_id: offset(left_ids.heading_id),
        prev_id: offset(left_ids.prev_id),
        next_id: offset(left_ids.next_id),
        grid_id: offset(left_ids.grid_id),
        weekday_ids: left_ids.weekday_ids.map(offset),
    };
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 640.0,
        height: 350.0,
    };
    let mut tree = UnstyledTree::default();
    for (calendar, ids, x) in [(&left, left_ids, 0.0), (&right, right_ids, 320.0)] {
        mount_calendar(
            &mut tree,
            calendar,
            ids,
            &Button::new(ids.prev_id),
            &Button::new(ids.next_id),
            Point { x, y: 0.0 },
            &tokens,
        );
    }
    tree.compute_layout(viewport);
    let semantics = tree.semantics_tree();
    let violations = audit_semantics_tree(&semantics);
    assert!(violations.is_empty(), "{violations:?}");
    let a = left.day_id(today);
    let b = right.day_id(today);
    assert_ne!(a, b);
    let left_day = semantics.find(a).unwrap();
    let right_day = semantics.find(b).unwrap();
    assert_eq!(right_day.bounds.x - left_day.bounds.x, 320.0);
    assert!(left_day.current_date);
    assert!(!right_day.current_date);
    assert_ne!(left.row_id(1), right.row_id(1));

    let next = today.add_days(1);
    let event = InputEvent::SemanticAction {
        target: left.day_id(next),
        action: SemanticAction::Click,
    };
    assert!(right.handle_event(&event).is_empty());
    left.handle_event(&event);
    assert_eq!(left.selected_range(), Some((next, next)));
    assert_eq!(right.selected_range(), Some((today, today)));
}

#[test]
fn calendar_localizes_weekdays_and_announces_an_unavailable_date() {
    let date = CalendarDate::new(2026, 11, 2);
    let mut calendar = Calendar::new(date, CalendarSelectionMode::Single)
        .with_locale(CalendarLocale::VI_VN)
        .with_unavailable_dates([date]);
    calendar.set_grid_focused(true);
    calendar.handle_event(&InputEvent::KeyDown {
        key: Key::Enter,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let ids = sample_ids();
    let viewport = Size {
        width: 420.0,
        height: 420.0,
    };
    let mut tree = UnstyledTree::default();
    tree.begin_frame(Default::default(), Some(calendar.focus_stop()));
    mount_calendar(
        &mut tree,
        &calendar,
        ids,
        &Button::new(ids.prev_id),
        &Button::new(ids.next_id),
        Point::default(),
        &GeistTokens::default(),
    );
    tree.compute_layout(viewport);
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    assert_eq!(semantics.find(ids.weekday_ids[0]).unwrap().label, "Thứ Hai");
    let day = semantics.find(calendar.day_id(date)).unwrap();
    assert_eq!(day.column_index, Some(1));
    assert!(day.disabled && day.focusable_when_disabled);
    assert_eq!(day.description.as_deref(), Some("Không khả dụng"));
    let grid = semantics.find(ids.grid_id).unwrap();
    assert_eq!(grid.error_message, Some(calendar.help_id()));
    let alert = semantics.find(calendar.help_id()).unwrap();
    assert_eq!(alert.label, "Ngày 2/11/2026 không khả dụng.");
    assert_eq!(alert.live, LiveRegion::Polite);
}

#[test]
fn calendar_text_fits_without_clipping_across_fractional_scales() {
    let tokens = GeistTokens::default();
    let ids = sample_ids();
    let mut engine = TextEngine::new();
    let cal = Calendar::new(
        CalendarDate::new(2026, 9, 28),
        CalendarSelectionMode::Single,
    );
    let prev = Button::new(ids.prev_id);
    let next = Button::new(ids.next_id);
    let viewport = Size {
        width: 480.0,
        height: 480.0,
    };

    for scale in [1.0, 1.25, 1.5, 2.0] {
        for x in [16.0, 16.25, 16.5, 16.75] {
            let mut tree = UnstyledTree::default();
            tree.begin_frame(Default::default(), None);
            mount_calendar(
                &mut tree,
                &cal,
                ids,
                &prev,
                &next,
                Point { x, y: 16.0 },
                &tokens,
            );
            tree.compute_layout(viewport);

            let mut scene = Scene::new();
            tree.paint(&mut PaintCx::new(viewport, &mut scene), None);

            for expected in ["September 2026", "Su", "We", "1", "28", "30"] {
                let (rect, text, style, align) = scene
                    .commands()
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } if text.as_ref() == expected => {
                            Some((*rect, text.as_ref(), *style, *align))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing text `{expected}`"));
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
