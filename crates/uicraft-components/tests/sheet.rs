use uicraft::behaviors::FocusItem;
use uicraft::prelude::*;
use uicraft_components::{
    sheet::{mount_sheet_overlay, sheet_panel_style, sheet_primary_action_style, sheet_rect},
    tokens::{GeistTokens, ThemeRole},
};

const ID_BACKDROP: NodeId = NodeId(10);
const ID_SHEET: NodeId = NodeId(11);
const ID_TITLE: NodeId = NodeId(12);
const ID_DESCRIPTION: NodeId = NodeId(13);
const ID_CLOSE: NodeId = NodeId(14);
const ID_SAVE: NodeId = NodeId(15);

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn sheet_styles_meet_wcag_aa_contrast_across_all_themes() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel = sheet_panel_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel.background else {
            panic!("{theme} sheet panel must have a solid background");
        };
        let panel_border = panel.border_color.expect("sheet panel border color");
        assert!(
            contrast_ratio(panel_border, panel_bg) > 1.0,
            "{theme} sheet panel border should contrast with panel bg"
        );
        let title_fg = color_from_rgb(panel.text_color.expect("sheet title text color"));
        assert!(
            meets_wcag(title_fg, panel_bg, WcagLevel::AaNormal),
            "{theme} title fg vs panel bg ({:.2}:1)",
            contrast_ratio(title_fg, panel_bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, panel_bg, WcagLevel::AaNormal),
            "{theme} description fg_muted vs panel bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, panel_bg)
        );

        let close_style = tokens.role_style(ThemeRole::Control);
        let close_resting = close_style.resolve(&PartState::new());
        let Some(Background::Solid(close_resting_bg)) = close_resting.background else {
            panic!("{theme} close button must have a solid background");
        };
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = close_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} close {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("close text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} close {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("close focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} close focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} close focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let primary_style = sheet_primary_action_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
            (
                "hover+focus-visible",
                PartStateFlags::HOVER | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = primary_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} primary action {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("primary action text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} primary {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(bg, panel_bg, WcagLevel::UiComponent),
                "{theme} primary {state} fill vs panel ({:.2}:1)",
                contrast_ratio(bg, panel_bg)
            );
            assert!(
                meets_wcag(bg, close_resting_bg, WcagLevel::UiComponent),
                "{theme} primary {state} fill vs close ({:.2}:1)",
                contrast_ratio(bg, close_resting_bg)
            );
            let border = resolved.border_color.expect("primary border color");
            assert!(
                meets_wcag(border, panel_bg, WcagLevel::UiComponent),
                "{theme} primary {state} border vs panel ({:.2}:1)",
                contrast_ratio(border, panel_bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("primary focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} primary focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} primary focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let disabled = primary_style.resolve(&PartState::new().with_flag(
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
}

#[test]
fn sheet_rect_computes_four_edge_geometry_for_progress_and_swipe() {
    let viewport = Size {
        width: 1000.0,
        height: 700.0,
    };
    let thickness = 360.0;

    for (side, expected_closed, expected_open) in [
        (
            SheetSide::Right,
            Rect {
                x: 1000.0,
                y: 0.0,
                width: 360.0,
                height: 700.0,
            },
            Rect {
                x: 640.0,
                y: 0.0,
                width: 360.0,
                height: 700.0,
            },
        ),
        (
            SheetSide::Left,
            Rect {
                x: -360.0,
                y: 0.0,
                width: 360.0,
                height: 700.0,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 360.0,
                height: 700.0,
            },
        ),
        (
            SheetSide::Bottom,
            Rect {
                x: 0.0,
                y: 700.0,
                width: 1000.0,
                height: 360.0,
            },
            Rect {
                x: 0.0,
                y: 340.0,
                width: 1000.0,
                height: 360.0,
            },
        ),
        (
            SheetSide::Top,
            Rect {
                x: 0.0,
                y: -360.0,
                width: 1000.0,
                height: 360.0,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1000.0,
                height: 360.0,
            },
        ),
    ] {
        let mut sheet = Sheet::new(
            ID_SHEET,
            side,
            [FocusItem::enabled(ID_CLOSE), FocusItem::enabled(ID_SAVE)],
        )
        .with_reduced_motion(true);
        assert_eq!(sheet_rect(&sheet, viewport, thickness), expected_closed);

        sheet.open(Some(NodeId(1)), Timestamp(0));
        assert_eq!(sheet_rect(&sheet, viewport, thickness), expected_open);

        // Mid-animation at ~0.5 progress sits halfway between closed and open.
        let mut animated = Sheet::new(
            ID_SHEET,
            side,
            [FocusItem::enabled(ID_CLOSE), FocusItem::enabled(ID_SAVE)],
        );
        animated.open(Some(NodeId(1)), Timestamp(0));
        animated.tick(Timestamp(60));
        let p = animated.slide_progress() as f64;
        assert!(p > 0.0 && p < 1.0, "{side:?} mid progress={p}");
        let mid_rect = sheet_rect(&animated, viewport, thickness);
        let expected_offset = (1.0 - p) * thickness;
        match side {
            SheetSide::Right => {
                assert!((mid_rect.x - (viewport.width - thickness + expected_offset)).abs() < 1e-6)
            }
            SheetSide::Left => assert!((mid_rect.x + expected_offset).abs() < 1e-6),
            SheetSide::Bottom => {
                assert!((mid_rect.y - (viewport.height - thickness + expected_offset)).abs() < 1e-6)
            }
            SheetSide::Top => assert!((mid_rect.y + expected_offset).abs() < 1e-6),
        }

        // Swipe offset translates open panel toward its dismissing edge.
        let start = Point {
            x: expected_open.x + expected_open.width * 0.5,
            y: expected_open.y + expected_open.height * 0.5,
        };
        let swiped = match side {
            SheetSide::Right => Point {
                x: start.x + 48.0,
                ..start
            },
            SheetSide::Left => Point {
                x: start.x - 48.0,
                ..start
            },
            SheetSide::Bottom => Point {
                y: start.y + 48.0,
                ..start
            },
            SheetSide::Top => Point {
                y: start.y - 48.0,
                ..start
            },
        };
        sheet.handle_event(
            &InputEvent::PointerDown {
                position: start,
                button: PointerButton::Primary,
                target: Some(ID_SHEET),
            },
            Timestamp(10),
            expected_open,
        );
        sheet.handle_event(
            &InputEvent::PointerMoved {
                position: swiped,
                target: Some(ID_SHEET),
            },
            Timestamp(20),
            expected_open,
        );
        let swiped_rect = sheet_rect(&sheet, viewport, thickness);
        match side {
            SheetSide::Right => assert_eq!(swiped_rect.x, expected_open.x + 48.0),
            SheetSide::Left => assert_eq!(swiped_rect.x, expected_open.x - 48.0),
            SheetSide::Bottom => assert_eq!(swiped_rect.y, expected_open.y + 48.0),
            SheetSide::Top => assert_eq!(swiped_rect.y, expected_open.y - 48.0),
        }
    }
}

#[test]
fn sheet_mounts_valid_wai_aria_pressed_states_cursors_and_closing_visual_only() {
    let tokens = GeistTokens::default();
    let title = "Workspace settings";
    let description =
        "Review workspace preferences and save or dismiss without leaving the current view.";

    let mut sheet = Sheet::new(
        ID_SHEET,
        SheetSide::Right,
        [FocusItem::enabled(ID_CLOSE), FocusItem::enabled(ID_SAVE)],
    )
    .with_backdrop(ID_BACKDROP)
    .with_close_button(ID_CLOSE);

    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };

    // Closed & settled mounts nothing.
    let mut closed_tree = UnstyledTree::default();
    closed_tree.begin_frame(Default::default(), None);
    mount_sheet_overlay(
        &mut closed_tree,
        &sheet,
        ID_TITLE,
        ID_DESCRIPTION,
        ID_CLOSE,
        ID_SAVE,
        title,
        description,
        "Close",
        "Save changes",
        viewport,
        360.0,
        &tokens,
    );
    assert!(closed_tree.bounds_of(ID_BACKDROP).is_none());
    assert!(closed_tree.bounds_of(ID_SHEET).is_none());

    // Open and settle via ticks.
    sheet.open(Some(NodeId(1)), Timestamp(0));
    for step in 1..=60 {
        sheet.tick(Timestamp(step * 16));
    }
    assert!(sheet.is_settled());
    assert_eq!(sheet.slide_progress(), 1.0);

    let mount_sheet = |sheet: &Sheet, vp: Size| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), sheet.focused());
        mount_sheet_overlay(
            &mut tree,
            sheet,
            ID_TITLE,
            ID_DESCRIPTION,
            ID_CLOSE,
            ID_SAVE,
            title,
            description,
            "Close",
            "Save changes",
            vp,
            360.0,
            &tokens,
        );
        tree.compute_layout(vp);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics)
    };

    let (mut tree, semantics) = mount_sheet(&sheet, viewport);
    let modal = semantics.find(ID_SHEET).unwrap();
    assert_eq!(modal.role, Role::Dialog);
    assert!(modal.modal);
    assert_eq!(modal.labelled_by, [ID_TITLE]);
    assert_eq!(modal.described_by, [ID_DESCRIPTION]);
    assert_eq!(
        modal.children,
        [ID_TITLE, ID_DESCRIPTION, ID_CLOSE, ID_SAVE]
    );

    let title_node = semantics.find(ID_TITLE).unwrap();
    assert_eq!(title_node.role, Role::Heading);
    assert_eq!(title_node.level, Some(2));
    assert_eq!(title_node.label, title);

    let desc_node = semantics.find(ID_DESCRIPTION).unwrap();
    assert_eq!(desc_node.role, Role::Label);
    assert_eq!(desc_node.label, description);

    let close_node = semantics.find(ID_CLOSE).unwrap();
    assert_eq!(close_node.role, Role::Button);
    assert_eq!(close_node.label, "Close");
    assert_eq!(close_node.bounds.height, f64::from(tokens.ctrl_height));

    let save_node = semantics.find(ID_SAVE).unwrap();
    assert_eq!(save_node.role, Role::Button);
    assert_eq!(save_node.label, "Save changes");
    assert_eq!(save_node.bounds.height, f64::from(tokens.ctrl_height));
    assert!(close_node.bounds.x + close_node.bounds.width < save_node.bounds.x);

    // Cursors & hit testing
    assert_eq!(tree.cursor_for(Some(ID_BACKDROP)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(ID_SHEET)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(ID_CLOSE)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ID_SAVE)), CursorIcon::Pointer);
    let center = |r: Rect| Point {
        x: r.x + r.width * 0.5,
        y: r.y + r.height * 0.5,
    };
    assert_eq!(tree.hit_test(Point { x: 4.0, y: 4.0 }), Some(ID_BACKDROP));
    assert_eq!(tree.hit_test(center(title_node.bounds)), Some(ID_SHEET));
    assert_eq!(tree.hit_test(center(close_node.bounds)), Some(ID_CLOSE));
    assert_eq!(tree.hit_test(center(save_node.bounds)), Some(ID_SAVE));

    // Paint check: focus ring on Close, primary Save button, title & description text.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, rect, color, .. }
            if *width == 2.0 && *color == tokens.ring && rect.width > close_node.bounds.width)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == save_node.bounds && *color == tokens.primary_bg)
    }));
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| { matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == title) })
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == description)
    }));

    // PartStateFlags::PRESSED syncs from sheet.is_pressed(...)
    sheet.handle_event(
        &InputEvent::PointerDown {
            position: center(save_node.bounds),
            button: PointerButton::Primary,
            target: Some(ID_SAVE),
        },
        Timestamp(1000),
        modal.bounds,
    );
    assert!(sheet.is_pressed(ID_SAVE));
    let (mut pressed_tree, pressed_sem) = mount_sheet(&sheet, viewport);
    let mut pressed_scene = Scene::new();
    pressed_tree.paint(&mut PaintCx::new(viewport, &mut pressed_scene), None);
    assert!(pressed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == pressed_sem.find(ID_SAVE).unwrap().bounds && *color != tokens.primary_bg)
    }));

    // Narrow viewport & fractional DPI scales never clip description or button labels.
    let mut engine = TextEngine::new();
    for vp in [
        viewport,
        Size {
            width: 300.0,
            height: 320.0,
        },
    ] {
        let (narrow_tree, narrow_sem) = mount_sheet(&sheet, vp);
        let panel_bounds = narrow_tree.bounds_of(ID_SHEET).unwrap();
        let desc_bounds = narrow_sem.find(ID_DESCRIPTION).unwrap().bounds;
        assert!(panel_bounds.x >= 0.0);
        assert!(panel_bounds.x + panel_bounds.width <= vp.width);
        assert!(panel_bounds.y >= 0.0);
        assert!(panel_bounds.y + panel_bounds.height <= vp.height);
        assert!(desc_bounds.y + desc_bounds.height < narrow_sem.find(ID_CLOSE).unwrap().bounds.y);

        let desc_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
            .line_height(tokens.line_height / tokens.font_size.max(1.0));
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let measured = engine.measure_text(
                description,
                desc_style,
                Some(desc_bounds.width as f32),
                scale,
            );
            assert!(
                f64::from(measured.height) <= desc_bounds.height + 0.5,
                "vp={vp:?} scale={scale}: measured {} > desc_bounds.height {}",
                measured.height,
                desc_bounds.height
            );
        }
    }

    // Closing spring animation mounts visual panel without modal semantics or hit interception.
    sheet.close(Timestamp(1100));
    assert!(!sheet.is_open());
    sheet.tick(Timestamp(1116));
    assert!(sheet.is_visible());
    assert!(sheet.slide_progress() < 1.0 && sheet.slide_progress() > 0.0);

    let (closing_tree, closing_sem) = mount_sheet(&sheet, viewport);
    assert!(closing_tree.bounds_of(ID_SHEET).is_some());
    assert!(closing_tree.bounds_of(ID_BACKDROP).is_some());
    assert!(closing_sem.find(ID_SHEET).is_none());
    assert!(closing_sem.find(ID_TITLE).is_none());
    assert!(closing_sem.find(ID_CLOSE).is_none());
    assert!(closing_sem.find(ID_SAVE).is_none());
    assert_eq!(closing_tree.hit_test(Point { x: 4.0, y: 4.0 }), None);
    assert_eq!(
        closing_tree.hit_test(center(closing_tree.bounds_of(ID_SAVE).unwrap())),
        None
    );
}
