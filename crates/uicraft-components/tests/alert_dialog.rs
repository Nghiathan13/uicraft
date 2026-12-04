use uicraft::prelude::*;
use uicraft_components::{
    alert_dialog::{alert_dialog_confirm_style, alert_dialog_panel_style, mount_alert_dialog},
    tokens::{GeistTokens, ThemeRole},
};

const ID_BACKDROP: NodeId = NodeId(10);
const ID_DIALOG: NodeId = NodeId(11);
const ID_TITLE: NodeId = NodeId(12);
const ID_DESCRIPTION: NodeId = NodeId(13);
const ID_CANCEL: NodeId = NodeId(14);
const ID_CONFIRM: NodeId = NodeId(15);

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn alert_dialog_styles_meet_wcag_aa_contrast_across_all_themes() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel = alert_dialog_panel_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel.background else {
            panic!("{theme} alert_dialog panel must have a solid background");
        };
        let title_fg = color_from_rgb(panel.text_color.expect("alert_dialog title text color"));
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

        let cancel_style = tokens.role_style(ThemeRole::Control);
        let cancel_resting = cancel_style.resolve(&PartState::new());
        let Some(Background::Solid(cancel_resting_bg)) = cancel_resting.background else {
            panic!("{theme} cancel button must have a solid background");
        };
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = cancel_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} cancel {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("cancel text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} cancel {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("cancel focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} cancel focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} cancel focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let confirm_style = alert_dialog_confirm_style(&tokens);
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
            let resolved = confirm_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} confirm {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("confirm text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} confirm {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(bg, panel_bg, WcagLevel::UiComponent),
                "{theme} confirm {state} fill vs panel ({:.2}:1)",
                contrast_ratio(bg, panel_bg)
            );
            assert!(
                meets_wcag(bg, cancel_resting_bg, WcagLevel::UiComponent),
                "{theme} confirm {state} fill vs cancel ({:.2}:1)",
                contrast_ratio(bg, cancel_resting_bg)
            );
            let border = resolved.border_color.expect("confirm border color");
            assert!(
                meets_wcag(border, panel_bg, WcagLevel::UiComponent),
                "{theme} confirm {state} border vs panel ({:.2}:1)",
                contrast_ratio(border, panel_bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("confirm focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} confirm focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} confirm focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let disabled = confirm_style.resolve(&PartState::new().with_flag(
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
fn alert_dialog_mounts_valid_wai_aria_pressed_states_cursors_and_wrapped_layout() {
    let tokens = GeistTokens::default();
    let title = "Delete project?";
    let description =
        "This permanently removes the project and its build history. This action cannot be undone.";

    let mut dialog = AlertDialog::new(ID_DIALOG, ID_CANCEL, ID_CONFIRM);

    // Closed state mounts nothing.
    let mut closed_tree = UnstyledTree::default();
    closed_tree.begin_frame(Default::default(), None);
    mount_alert_dialog(
        &mut closed_tree,
        &dialog,
        ID_BACKDROP,
        ID_TITLE,
        ID_DESCRIPTION,
        title,
        description,
        "Cancel",
        "Delete",
        Size {
            width: 960.0,
            height: 640.0,
        },
        &tokens,
    );
    assert!(closed_tree.bounds_of(ID_BACKDROP).is_none());
    assert!(closed_tree.bounds_of(ID_DIALOG).is_none());

    // Open state mounts full WAI-ARIA AlertDialog tree and passes semantics audit with 0 violations.
    dialog.open(Some(NodeId(1)));
    let mount_open = |dialog: &AlertDialog, viewport: Size| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), dialog.focused());
        mount_alert_dialog(
            &mut tree,
            dialog,
            ID_BACKDROP,
            ID_TITLE,
            ID_DESCRIPTION,
            title,
            description,
            "Cancel",
            "Delete",
            viewport,
            &tokens,
        );
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics)
    };

    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };
    let (mut tree, semantics) = mount_open(&dialog, viewport);
    let modal = semantics.find(ID_DIALOG).unwrap();
    assert_eq!(modal.role, Role::AlertDialog);
    assert!(modal.modal);
    assert_eq!(modal.labelled_by, [ID_TITLE]);
    assert_eq!(modal.described_by, [ID_DESCRIPTION]);
    assert_eq!(
        modal.children,
        [ID_TITLE, ID_DESCRIPTION, ID_CANCEL, ID_CONFIRM]
    );

    let title_node = semantics.find(ID_TITLE).unwrap();
    assert_eq!(title_node.role, Role::Heading);
    assert_eq!(title_node.level, Some(2));
    assert_eq!(title_node.label, title);

    let desc_node = semantics.find(ID_DESCRIPTION).unwrap();
    assert_eq!(desc_node.role, Role::Label);
    assert_eq!(desc_node.label, description);

    let cancel_node = semantics.find(ID_CANCEL).unwrap();
    assert_eq!(cancel_node.role, Role::Button);
    assert_eq!(cancel_node.label, "Cancel");
    assert_eq!(cancel_node.bounds.height, f64::from(tokens.ctrl_height));

    let confirm_node = semantics.find(ID_CONFIRM).unwrap();
    assert_eq!(confirm_node.role, Role::Button);
    assert_eq!(confirm_node.label, "Delete");
    assert_eq!(confirm_node.bounds.height, f64::from(tokens.ctrl_height));
    assert!(cancel_node.bounds.x + cancel_node.bounds.width < confirm_node.bounds.x);

    // Cursors & hit testing
    assert_eq!(tree.cursor_for(Some(ID_BACKDROP)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(ID_DIALOG)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(ID_CANCEL)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ID_CONFIRM)), CursorIcon::Pointer);
    let center = |r: Rect| Point {
        x: r.x + r.width * 0.5,
        y: r.y + r.height * 0.5,
    };
    assert_eq!(tree.hit_test(Point { x: 4.0, y: 4.0 }), Some(ID_BACKDROP));
    assert_eq!(tree.hit_test(center(title_node.bounds)), Some(ID_DIALOG));
    assert_eq!(tree.hit_test(center(cancel_node.bounds)), Some(ID_CANCEL));
    assert_eq!(tree.hit_test(center(confirm_node.bounds)), Some(ID_CONFIRM));

    // Paint check: focus ring on Cancel, danger Confirm button, title & description text.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, rect, color, .. }
            if *width == 2.0 && *color == tokens.ring && rect.width > cancel_node.bounds.width)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == confirm_node.bounds && *color == tokens.danger)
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

    // PartStateFlags::PRESSED syncs from dialog.is_pressed(...)
    dialog.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(ID_CONFIRM),
    });
    assert!(dialog.is_pressed(ID_CONFIRM));
    let (mut pressed_tree, pressed_sem) = mount_open(&dialog, viewport);
    let mut pressed_scene = Scene::new();
    pressed_tree.paint(&mut PaintCx::new(viewport, &mut pressed_scene), None);
    assert!(pressed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == pressed_sem.find(ID_CONFIRM).unwrap().bounds && *color != tokens.danger)
    }));

    // Narrow viewport & fractional DPI scales never clip description lines.
    let mut engine = TextEngine::new();
    for vp in [
        viewport,
        Size {
            width: 280.0,
            height: 320.0,
        },
    ] {
        let (narrow_tree, narrow_sem) = mount_open(&dialog, vp);
        let panel_bounds = narrow_tree.bounds_of(ID_DIALOG).unwrap();
        let desc_bounds = narrow_sem.find(ID_DESCRIPTION).unwrap().bounds;
        assert!(panel_bounds.x >= 0.0);
        assert!(panel_bounds.x + panel_bounds.width <= vp.width);
        assert!(panel_bounds.y >= 0.0);
        assert!(panel_bounds.y + panel_bounds.height <= vp.height);
        assert!(desc_bounds.y + desc_bounds.height < narrow_sem.find(ID_CANCEL).unwrap().bounds.y);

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
}
