use uicraft::prelude::*;
use uicraft_components::{
    toast::{
        mount_toast_stack, toast_action_button_style, toast_dismiss_button_style, toast_panel_style,
    },
    tokens::GeistTokens,
};

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn toast_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_override() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel = toast_panel_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel.background else {
            panic!("{theme} toast panel must have a solid background");
        };
        assert_eq!(panel.border_color, Some(tokens.border_strong));
        assert_eq!(panel.border_width, Some(1.0));

        let title_fg = color_from_rgb(panel.text_color.expect("toast title text color"));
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
        assert!(
            meets_wcag(tokens.primary_bg, panel_bg, WcagLevel::UiComponent),
            "{theme} info/success tone accent vs panel bg ({:.2}:1)",
            contrast_ratio(tokens.primary_bg, panel_bg)
        );
        assert!(
            meets_wcag(tokens.danger, panel_bg, WcagLevel::UiComponent),
            "{theme} error tone accent vs panel bg ({:.2}:1)",
            contrast_ratio(tokens.danger, panel_bg)
        );

        let action_style = toast_action_button_style(&tokens);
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
            let resolved = action_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} action {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("action text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} action {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(bg, panel_bg, WcagLevel::UiComponent),
                "{theme} action {state} fill vs panel ({:.2}:1)",
                contrast_ratio(bg, panel_bg)
            );
            let border = resolved.border_color.expect("action border color");
            assert!(
                meets_wcag(border, panel_bg, WcagLevel::UiComponent),
                "{theme} action {state} border vs panel ({:.2}:1)",
                contrast_ratio(border, panel_bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("action focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} action focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} action focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let dismiss_style = toast_dismiss_button_style(&tokens);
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
            let resolved = dismiss_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} dismiss {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("dismiss icon color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} dismiss {state} icon vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert_eq!(resolved.border_color, Some(tokens.border));
            assert_eq!(resolved.border_width, Some(1.0));
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("dismiss focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} dismiss focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} dismiss focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let disabled_action = action_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(disabled_action.focus_ring_width, Some(0.0));
        let disabled_dismiss = dismiss_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(disabled_dismiss.focus_ring_width, Some(0.0));
    }

    // Theme override `[parts.toast]` is respected cleanly.
    let overridden = StyleSheet::from_toml(
        r##"
        [parts.toast.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        text_color = "#fafafa"
        font_size = 13
        "##,
    )
    .unwrap();
    let overridden_tokens = GeistTokens::from_sheet(&overridden);
    let resolved = toast_panel_style(&overridden_tokens).resolve(&PartState::new());
    assert_eq!(
        resolved.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(resolved.text_color, Some((0xfa, 0xfa, 0xfa)));
    assert_eq!(resolved.font_size, Some(13.0));
}

#[test]
fn mount_toast_stack_audits_clean_stacks_bottom_right_and_never_clips_text() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };

    let build_tree = |queue: &ToastQueue, vp: Size, focused: Option<NodeId>| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), focused);
        mount_toast_stack(&mut tree, queue, vp, &tokens);
        tree.compute_layout(vp);
        let sem = tree.semantics_tree();
        let violations = audit_semantics_tree(&sem);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, sem)
    };

    // 1. Empty queue mounts cleanly with 0 violations.
    let mut queue = ToastQueue::new(3);
    let (empty_tree, empty_sem) = build_tree(&queue, viewport, None);
    assert_eq!(empty_sem.nodes.len(), 1);
    assert_eq!(empty_tree.hit_test(Point { x: 800.0, y: 600.0 }), None);

    // 2. Polite Info toast with action + dismiss, and assertive Error toast with dismiss.
    let info_id = NodeId(10);
    let info_action = NodeId(11);
    let info_dismiss = NodeId(12);
    queue.push_item(
        ToastItem::new(info_id, TimerId(1), "Changes saved", 5000)
            .with_description("Workspace settings synced across your devices.")
            .with_tone(ToastTone::Success)
            .with_action(info_action, "Undo")
            .with_dismiss(info_dismiss),
        Timestamp(0),
    );
    let err_id = NodeId(20);
    let err_dismiss = NodeId(21);
    queue.push_item(
        ToastItem::new(err_id, TimerId(2), "Sync failed", 6000)
            .with_description("Unable to reach server. Retrying shortly.")
            .with_tone(ToastTone::Error)
            .with_dismiss(err_dismiss),
        Timestamp(10),
    );

    let (mut tree, sem) = build_tree(&queue, viewport, Some(info_action));

    let info_sem = sem.find(info_id).unwrap();
    assert_eq!(info_sem.role, Role::Status);
    assert_eq!(info_sem.live, LiveRegion::Polite);
    assert!(info_sem.live_atomic);
    assert_eq!(info_sem.children, [info_action, info_dismiss]);

    let act_sem = sem.find(info_action).unwrap();
    assert_eq!(act_sem.role, Role::Button);
    assert_eq!(act_sem.label, "Undo");
    let dis_sem = sem.find(info_dismiss).unwrap();
    assert_eq!(dis_sem.role, Role::Button);
    assert_eq!(dis_sem.label, "Dismiss notification");

    let err_sem = sem.find(err_id).unwrap();
    assert_eq!(err_sem.role, Role::Alert);
    assert_eq!(err_sem.live, LiveRegion::Assertive);
    assert!(err_sem.live_atomic);
    assert_eq!(err_sem.children, [err_dismiss]);

    // Bottom-right stacking: info is at bottom, error stacked above it, both clamped inside viewport.
    assert!(info_sem.bounds.x + info_sem.bounds.width <= viewport.width - 16.0 + 0.01);
    assert!(info_sem.bounds.y + info_sem.bounds.height <= viewport.height - 16.0 + 0.01);
    assert!(err_sem.bounds.y + err_sem.bounds.height < info_sem.bounds.y);
    assert_eq!(err_sem.bounds.x, info_sem.bounds.x);
    assert_eq!(err_sem.bounds.width, info_sem.bounds.width);

    // Hit testing and cursors.
    let center = |r: Rect| Point {
        x: r.x + r.width * 0.5,
        y: r.y + r.height * 0.5,
    };
    assert_eq!(
        tree.hit_test(Point {
            x: info_sem.bounds.x + 24.0,
            y: info_sem.bounds.y + 18.0
        }),
        Some(info_id)
    );
    assert_eq!(tree.hit_test(center(act_sem.bounds)), Some(info_action));
    assert_eq!(tree.hit_test(center(dis_sem.bounds)), Some(info_dismiss));
    assert_eq!(
        tree.hit_test(center(sem.find(err_dismiss).unwrap().bounds)),
        Some(err_dismiss)
    );
    assert_eq!(tree.cursor_for(Some(info_id)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(info_action)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(info_dismiss)), CursorIcon::Pointer);

    // Paint checks: tone accent bars, vector X stroke paths, focus ring on focused action, title/desc text.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *color == tokens.primary_bg && rect.width == 3.0)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *color == tokens.danger && rect.width == 3.0)
    }));
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| { matches!(cmd, DrawCmd::StrokePath { .. }) })
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, rect, .. }
            if *width == 2.0 && *color == tokens.ring && rect.width > act_sem.bounds.width)
    }));
    assert!(scene.commands().iter().any(
        |cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "Changes saved")
    ));
    assert!(scene.commands().iter().any(
        |cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "Sync failed")
    ));

    // PRESSED state syncs for action/dismiss buttons.
    queue.handle_event_at(
        &InputEvent::PointerDown {
            position: center(act_sem.bounds),
            button: PointerButton::Primary,
            target: Some(info_action),
        },
        Timestamp(50),
    );
    assert!(queue.is_button_pressed(info_action));
    let (mut pressed_tree, pressed_sem) = build_tree(&queue, viewport, Some(info_action));
    let mut pressed_scene = Scene::new();
    pressed_tree.paint(&mut PaintCx::new(viewport, &mut pressed_scene), None);
    let pressed_act_rect = pressed_sem.find(info_action).unwrap().bounds;
    assert!(pressed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == pressed_act_rect && *color != tokens.primary_bg)
    }));
    queue.handle_event_at(&InputEvent::WindowFocused(false), Timestamp(60));

    // 3. Narrow & standard viewports across fractional scales never clip title or description text.
    let mut engine = TextEngine::new();
    for vp in [
        viewport,
        Size {
            width: 280.0,
            height: 360.0,
        },
    ] {
        let (mut vp_tree, vp_sem) = build_tree(&queue, vp, None);
        let mut vp_scene = Scene::new();
        vp_tree.paint(&mut PaintCx::new(vp, &mut vp_scene), None);

        for id in [info_id, err_id] {
            let bounds = vp_sem.find(id).unwrap().bounds;
            assert!(bounds.x >= 0.0);
            assert!(bounds.x + bounds.width <= vp.width);
            assert!(bounds.y >= 0.0);
            assert!(bounds.y + bounds.height <= vp.height);
        }

        let draw_texts: Vec<_> = vp_scene
            .commands()
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCmd::DrawText {
                    rect, text, style, ..
                } if matches!(
                    text.as_ref(),
                    "Changes saved"
                        | "Workspace settings synced across your devices."
                        | "Sync failed"
                        | "Unable to reach server. Retrying shortly."
                ) =>
                {
                    Some((*rect, text.to_string(), *style))
                }
                _ => None,
            })
            .collect();
        assert_eq!(draw_texts.len(), 4);

        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (rect, text, style) in &draw_texts {
                let measured = engine.measure_text(text, *style, Some(rect.width as f32), scale);
                assert!(
                    f64::from(measured.height) <= rect.height + 0.5,
                    "vp={vp:?} scale={scale} text={text:?}: measured {} > rect.height {}",
                    measured.height,
                    rect.height
                );
            }
        }
    }
}
