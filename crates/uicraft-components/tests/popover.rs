use uicraft::prelude::*;
use uicraft_components::{
    popover::{
        mount_popover, popover_primary_action_style, popover_surface_style, popover_trigger_part,
    },
    tokens::{GeistTokens, ThemeRole},
};

const ID_TRIGGER: NodeId = NodeId(10);
const ID_CONTENT: NodeId = NodeId(11);
const ID_TITLE: NodeId = NodeId(12);
const ID_DESCRIPTION: NodeId = NodeId(13);
const ID_ACTION: NodeId = NodeId(14);
const ID_CLOSE: NodeId = NodeId(15);

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn popover_styles_meet_wcag_aa_contrast_across_all_themes() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel = popover_surface_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel.background else {
            panic!("{theme} popover panel must have a solid background");
        };
        let panel_border = panel.border_color.expect("popover panel border color");
        assert!(
            contrast_ratio(panel_border, panel_bg) > 1.0,
            "{theme} popover panel border should contrast with panel bg"
        );
        let title_fg = color_from_rgb(panel.text_color.expect("popover title text color"));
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

        let control_style = tokens.role_style(ThemeRole::Control);
        let control_resting = control_style.resolve(&PartState::new());
        let Some(Background::Solid(control_resting_bg)) = control_resting.background else {
            panic!("{theme} control button must have a solid background");
        };
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = control_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} control {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("control text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} control {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("control focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} control focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} control focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        let primary_style = popover_primary_action_style(&tokens);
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
                meets_wcag(bg, control_resting_bg, WcagLevel::UiComponent),
                "{theme} primary {state} fill vs close ({:.2}:1)",
                contrast_ratio(bg, control_resting_bg)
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
fn popover_mounts_non_modal_wai_aria_flips_clamps_and_fits_fractional_scales() {
    let tokens = GeistTokens::default();
    let trigger_label = "Notification settings";
    let title = "Notification settings";
    let description = "Pause or resume workspace alerts without leaving this view.";

    let mut popover = Popover::new(ID_TRIGGER, ID_CONTENT, [ID_ACTION, ID_CLOSE]);
    let mut action = Button::new(ID_ACTION);
    let close = Button::new(ID_CLOSE);

    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };
    let anchor = Rect {
        x: 120.0,
        y: 120.0,
        width: 168.0,
        height: f64::from(tokens.ctrl_height),
    };

    let mount_scene = |popover: &Popover,
                       action: &Button,
                       close: &Button,
                       anc: Rect,
                       vp: Size,
                       focused: Option<NodeId>| {
        let mut tree = UnstyledTree::default();
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.begin_frame(Default::default(), focused);
        tree.add_overlay(
            popover_trigger_part(
                popover,
                trigger_label,
                tokens.control_layout(anc.width as f32),
                &tokens,
            )
            .z_index(1),
            anc,
        );
        mount_popover(
            &mut tree,
            popover,
            ID_TITLE,
            ID_DESCRIPTION,
            action,
            close,
            title,
            description,
            "Pause alerts",
            "Done",
            anc,
            320.0,
            vp,
            &tokens,
        );
        tree.compute_layout(vp);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics)
    };

    // 1. Closed state: trigger has expanded=false, no controls, and no dialog mounted.
    let (closed_tree, closed_sem) = mount_scene(&popover, &action, &close, anchor, viewport, None);
    let closed_trig = closed_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(closed_trig.role, Role::Button);
    assert_eq!(closed_trig.label, trigger_label);
    assert_eq!(closed_trig.expanded, Some(false));
    assert!(closed_trig.controls.is_empty());
    assert!(!closed_trig.disabled);
    assert!(closed_tree.bounds_of(ID_CONTENT).is_none());
    assert!(closed_sem.find(ID_CONTENT).is_none());

    // Disabled trigger reports NotAllowed cursor & disabled semantics.
    let disabled_pop =
        Popover::new(ID_TRIGGER, ID_CONTENT, [ID_ACTION, ID_CLOSE]).with_disabled(true);
    let (dis_tree, dis_sem) = mount_scene(&disabled_pop, &action, &close, anchor, viewport, None);
    assert_eq!(
        dis_tree.cursor_for(Some(ID_TRIGGER)),
        CursorIcon::NotAllowed
    );
    assert!(dis_sem.find(ID_TRIGGER).unwrap().disabled);

    // 2. Open state: trigger links to non-modal Dialog, anchored below trigger.
    popover.open();
    action.set_focused(true);
    let (mut tree, semantics) =
        mount_scene(&popover, &action, &close, anchor, viewport, Some(ID_ACTION));
    let open_trig = semantics.find(ID_TRIGGER).unwrap();
    assert_eq!(open_trig.expanded, Some(true));
    assert_eq!(open_trig.controls, [ID_CONTENT]);

    let dialog = semantics.find(ID_CONTENT).unwrap();
    assert_eq!(dialog.role, Role::Dialog);
    assert!(!dialog.modal);
    assert_eq!(dialog.labelled_by, [ID_TITLE]);
    assert_eq!(dialog.described_by, [ID_DESCRIPTION]);
    assert_eq!(
        dialog.children,
        [ID_TITLE, ID_DESCRIPTION, ID_ACTION, ID_CLOSE]
    );
    assert_eq!(dialog.bounds.x, anchor.x);
    assert!(dialog.bounds.y > anchor.y + anchor.height);

    let title_node = semantics.find(ID_TITLE).unwrap();
    assert_eq!(title_node.role, Role::Heading);
    assert_eq!(title_node.level, Some(2));
    assert_eq!(title_node.label, title);

    let desc_node = semantics.find(ID_DESCRIPTION).unwrap();
    assert_eq!(desc_node.role, Role::Label);
    assert_eq!(desc_node.label, description);

    let action_node = semantics.find(ID_ACTION).unwrap();
    assert_eq!(action_node.role, Role::Button);
    assert_eq!(action_node.label, "Pause alerts");
    assert_eq!(action_node.bounds.height, f64::from(tokens.ctrl_height));

    let close_node = semantics.find(ID_CLOSE).unwrap();
    assert_eq!(close_node.role, Role::Button);
    assert_eq!(close_node.label, "Done");
    assert_eq!(close_node.bounds.height, f64::from(tokens.ctrl_height));
    assert!(action_node.bounds.x + action_node.bounds.width < close_node.bounds.x);

    // Cursors & hit testing (no blocking backdrop outside!).
    assert_eq!(tree.cursor_for(Some(ID_TRIGGER)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ID_CONTENT)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(ID_ACTION)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ID_CLOSE)), CursorIcon::Pointer);
    let center = |r: Rect| Point {
        x: r.x + r.width * 0.5,
        y: r.y + r.height * 0.5,
    };
    assert_eq!(tree.hit_test(Point { x: 4.0, y: 4.0 }), None);
    assert_eq!(tree.hit_test(center(anchor)), Some(ID_TRIGGER));
    assert_eq!(tree.hit_test(center(title_node.bounds)), Some(ID_CONTENT));
    assert_eq!(tree.hit_test(center(action_node.bounds)), Some(ID_ACTION));
    assert_eq!(tree.hit_test(center(close_node.bounds)), Some(ID_CLOSE));

    // Paint check: focus ring on action, primary action fill, title & description text.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, rect, color, .. }
            if *width == 2.0 && *color == tokens.ring && rect.width > action_node.bounds.width)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == action_node.bounds && *color == tokens.primary_bg)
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

    // PartStateFlags::PRESSED syncs from action button press state.
    action.handle_event(&InputEvent::PointerDown {
        position: center(action_node.bounds),
        button: PointerButton::Primary,
        target: Some(ID_ACTION),
    });
    assert!(action.is_pressed());
    let (mut pressed_tree, pressed_sem) =
        mount_scene(&popover, &action, &close, anchor, viewport, Some(ID_ACTION));
    let mut pressed_scene = Scene::new();
    pressed_tree.paint(&mut PaintCx::new(viewport, &mut pressed_scene), None);
    assert!(pressed_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == pressed_sem.find(ID_ACTION).unwrap().bounds && *color != tokens.primary_bg)
    }));
    action.handle_event(&InputEvent::WindowFocused(false));

    // 3. Auto-flip above when anchor is near bottom edge & viewport clamp near right edge.
    let edge_anchor = Rect {
        x: viewport.width - 140.0,
        y: viewport.height - 60.0,
        width: 120.0,
        height: f64::from(tokens.ctrl_height),
    };
    let (_, edge_sem) = mount_scene(
        &popover,
        &action,
        &close,
        edge_anchor,
        viewport,
        Some(ID_ACTION),
    );
    let flipped = edge_sem.find(ID_CONTENT).unwrap().bounds;
    assert!(flipped.y + flipped.height < edge_anchor.y);
    assert!(flipped.x + flipped.width <= viewport.width - 12.0);
    assert!(flipped.x >= 12.0);
    assert!(flipped.y >= 12.0);

    // 4. Narrow viewport & fractional DPI scales never clip description text.
    let mut engine = TextEngine::new();
    for vp in [
        viewport,
        Size {
            width: 280.0,
            height: 320.0,
        },
    ] {
        let narrow_anchor = Rect {
            x: 16.0,
            y: 16.0,
            width: 168.0,
            height: f64::from(tokens.ctrl_height),
        };
        let (narrow_tree, narrow_sem) = mount_scene(
            &popover,
            &action,
            &close,
            narrow_anchor,
            vp,
            Some(ID_ACTION),
        );
        let panel_bounds = narrow_tree.bounds_of(ID_CONTENT).unwrap();
        let desc_bounds = narrow_sem.find(ID_DESCRIPTION).unwrap().bounds;
        assert!(panel_bounds.x >= 0.0);
        assert!(panel_bounds.x + panel_bounds.width <= vp.width);
        assert!(panel_bounds.y >= 0.0);
        assert!(panel_bounds.y + panel_bounds.height <= vp.height);
        assert!(desc_bounds.y + desc_bounds.height < narrow_sem.find(ID_ACTION).unwrap().bounds.y);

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
