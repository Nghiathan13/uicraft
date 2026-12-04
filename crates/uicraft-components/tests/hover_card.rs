use uicraft::prelude::*;
use uicraft_components::{
    hover_card::{
        hover_card_action_style, hover_card_monogram_colors, hover_card_panel_style,
        hover_card_trigger_part, mount_hover_card,
    },
    tokens::{GeistTokens, ThemeRole},
};

const ID_TRIGGER: NodeId = NodeId(10);
const ID_CARD: NodeId = NodeId(11);
const ID_TITLE: NodeId = NodeId(12);
const ID_DESCRIPTION: NodeId = NodeId(13);
const ID_ACTION: NodeId = NodeId(14);

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn hover_card_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_override() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let panel = hover_card_panel_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(panel_bg)) = panel.background else {
            panic!("{theme} hover card panel must have a solid background");
        };
        assert_eq!(panel.border_color, Some(tokens.border_strong));
        assert_eq!(panel.border_width, Some(1.0));

        let title_fg = color_from_rgb(panel.text_color.expect("hover card title text color"));
        assert!(
            meets_wcag(title_fg, panel_bg, WcagLevel::AaNormal),
            "{theme} title fg vs panel bg ({:.2}:1)",
            contrast_ratio(title_fg, panel_bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, panel_bg, WcagLevel::AaNormal),
            "{theme} description/handle fg_muted vs panel bg ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, panel_bg)
        );

        // Monogram circular badge contrast.
        let (badge_bg, badge_fg, badge_border) = hover_card_monogram_colors(&tokens, panel_bg);
        assert!(
            meets_wcag(badge_fg, badge_bg, WcagLevel::AaNormal),
            "{theme} monogram fg vs badge bg ({:.2}:1)",
            contrast_ratio(badge_fg, badge_bg)
        );
        assert!(
            meets_wcag(badge_border, panel_bg, WcagLevel::UiComponent),
            "{theme} monogram border vs panel bg ({:.2}:1)",
            contrast_ratio(badge_border, panel_bg)
        );

        // Trigger control contrast & focus ring.
        let control_style = tokens.role_style(ThemeRole::Control);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = control_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = resolved.background else {
                panic!("{theme} trigger {state} must have a solid background");
            };
            let fg = color_from_rgb(resolved.text_color.expect("trigger text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} trigger {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("trigger focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert!(
                    meets_wcag(ring, panel_bg, WcagLevel::UiComponent),
                    "{theme} trigger focus ring vs panel ({:.2}:1)",
                    contrast_ratio(ring, panel_bg)
                );
                assert!(
                    meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
                    "{theme} trigger focus ring vs canvas ({:.2}:1)",
                    contrast_ratio(ring, tokens.canvas)
                );
            }
        }

        // Action button ("Follow" / "Following") contrast & focus ring.
        let action_style = hover_card_action_style(&tokens);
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

        let disabled = action_style.resolve(&PartState::new().with_flag(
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

    // Theme override `[parts.hover_card]` overrides the fallback cleanly.
    let overridden_sheet = StyleSheet::from_toml(
        r##"
        [parts.hover_card.base]
        bg = "#111111"
        border_width = 1
        border_color = "#737373"
        text_color = "#fafafa"
        font_size = 15
        "##,
    )
    .unwrap();
    let overridden_tokens = GeistTokens::from_sheet(&overridden_sheet);
    let resolved = hover_card_panel_style(&overridden_tokens).resolve(&PartState::new());
    assert_eq!(
        resolved.background,
        Some(Background::Solid(Color::from_rgb8(0x11, 0x11, 0x11)))
    );
    assert_eq!(resolved.text_color, Some((0xfa, 0xfa, 0xfa)));
    assert_eq!(resolved.font_size, Some(15.0));
}

#[test]
fn hover_card_mounts_non_modal_wai_aria_flips_clamps_and_fits_fractional_scales() {
    let tokens = GeistTokens::default();
    let trigger_label = "@uicraft";
    let monogram = "UC";
    let title = "UICraft";
    let handle = "@uicraft";
    let description = "Headless Rust UI primitives with WAI-ARIA 1.2 semantics and GPU rendering.";

    let mut card = HoverCard::new(ID_TRIGGER, ID_CARD, TimerId(1)).with_delays(250, 150);
    let trigger = Button::new(ID_TRIGGER);
    let mut action = Button::new(ID_ACTION);

    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };
    let anchor = Rect {
        x: 120.0,
        y: 120.0,
        width: 96.0,
        height: f64::from(tokens.ctrl_height),
    };

    let mount_scene = |card: &HoverCard,
                       trigger: &Button,
                       action: &Button,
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
            hover_card_trigger_part(
                card,
                trigger,
                trigger_label,
                tokens.control_layout(anc.width as f32),
                &tokens,
            )
            .z_index(1),
            anc,
        );
        mount_hover_card(
            &mut tree,
            card,
            ID_TITLE,
            ID_DESCRIPTION,
            action,
            monogram,
            title,
            handle,
            description,
            "Follow",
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
    let (closed_tree, closed_sem) = mount_scene(&card, &trigger, &action, anchor, viewport, None);
    let closed_trig = closed_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(closed_trig.role, Role::Button);
    assert_eq!(closed_trig.label, trigger_label);
    assert_eq!(closed_trig.expanded, Some(false));
    assert!(closed_trig.controls.is_empty());
    assert!(!closed_trig.disabled);
    assert!(closed_tree.bounds_of(ID_CARD).is_none());
    assert!(closed_sem.find(ID_CARD).is_none());

    // Disabled trigger reports NotAllowed cursor & disabled semantics.
    let disabled_card = HoverCard::new(ID_TRIGGER, ID_CARD, TimerId(1)).with_disabled(true);
    let (dis_tree, dis_sem) =
        mount_scene(&disabled_card, &trigger, &action, anchor, viewport, None);
    assert_eq!(
        dis_tree.cursor_for(Some(ID_TRIGGER)),
        CursorIcon::NotAllowed
    );
    assert!(dis_sem.find(ID_TRIGGER).unwrap().disabled);

    // 2. Open state: trigger links to non-modal Dialog, anchored below trigger.
    card.set_trigger_focused(true);
    action.set_focused(true);
    let (mut tree, semantics) =
        mount_scene(&card, &trigger, &action, anchor, viewport, Some(ID_ACTION));
    let open_trig = semantics.find(ID_TRIGGER).unwrap();
    assert_eq!(open_trig.expanded, Some(true));
    assert_eq!(open_trig.controls, [ID_CARD]);

    let dialog = semantics.find(ID_CARD).unwrap();
    assert_eq!(dialog.role, Role::Dialog);
    assert!(!dialog.modal);
    assert_eq!(dialog.labelled_by, [ID_TITLE]);
    assert_eq!(dialog.described_by, [ID_DESCRIPTION]);
    assert_eq!(dialog.children, [ID_TITLE, ID_DESCRIPTION, ID_ACTION]);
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
    assert_eq!(action_node.label, "Follow");
    assert_eq!(action_node.bounds.height, f64::from(tokens.ctrl_height));
    assert!(desc_node.bounds.y + desc_node.bounds.height < action_node.bounds.y);

    // Cursors & hit testing (no blocking backdrop outside!).
    assert_eq!(tree.cursor_for(Some(ID_TRIGGER)), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(ID_CARD)), CursorIcon::Default);
    assert_eq!(tree.cursor_for(Some(ID_ACTION)), CursorIcon::Pointer);
    let center = |r: Rect| Point {
        x: r.x + r.width * 0.5,
        y: r.y + r.height * 0.5,
    };
    assert_eq!(tree.hit_test(Point { x: 4.0, y: 4.0 }), None);
    assert_eq!(tree.hit_test(center(anchor)), Some(ID_TRIGGER));
    assert_eq!(tree.hit_test(center(title_node.bounds)), Some(ID_CARD));
    assert_eq!(tree.hit_test(center(desc_node.bounds)), Some(ID_CARD));
    assert_eq!(tree.hit_test(center(action_node.bounds)), Some(ID_ACTION));

    // Paint check: focus ring on action, primary action fill, circular monogram badge, title, handle, description.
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
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, radius, .. }
            if (rect.width - rect.height).abs() < 0.01 && (*radius - rect.width as f32 * 0.5).abs() < 0.1)
    }));
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == monogram))
    );
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == title))
    );
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == handle))
    );
    assert!(
        scene.commands().iter().any(
            |cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == description)
        )
    );

    // PartStateFlags::PRESSED syncs from action button press state.
    action.handle_event(&InputEvent::PointerDown {
        position: center(action_node.bounds),
        button: PointerButton::Primary,
        target: Some(ID_ACTION),
    });
    assert!(action.is_pressed());
    let (mut pressed_tree, pressed_sem) =
        mount_scene(&card, &trigger, &action, anchor, viewport, Some(ID_ACTION));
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
        &card,
        &trigger,
        &action,
        edge_anchor,
        viewport,
        Some(ID_ACTION),
    );
    let flipped = edge_sem.find(ID_CARD).unwrap().bounds;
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
            width: 96.0,
            height: f64::from(tokens.ctrl_height),
        };
        let (narrow_tree, narrow_sem) =
            mount_scene(&card, &trigger, &action, narrow_anchor, vp, Some(ID_ACTION));
        let panel_bounds = narrow_tree.bounds_of(ID_CARD).unwrap();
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

#[test]
fn hover_card_can_scroll_to_description_in_a_short_viewport() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 200.0,
        height: 120.0,
    };
    let anchor = Rect {
        x: 100.0,
        y: 20.0,
        width: 80.0,
        height: 32.0,
    };
    let mut card = HoverCard::new(ID_TRIGGER, ID_CARD, TimerId(1));
    let trigger = Button::new(ID_TRIGGER);
    let action = Button::new(ID_ACTION);
    let description = "Headless Rust UI primitives with WAI-ARIA 1.2 semantics and GPU rendering.";
    card.set_trigger_focused(true);

    let mount = |card: &mut HoverCard| {
        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            hover_card_trigger_part(
                card,
                &trigger,
                "@uicraft",
                tokens.control_layout(anchor.width as f32),
                &tokens,
            ),
            anchor,
        );
        let heights = mount_hover_card(
            &mut tree,
            card,
            ID_TITLE,
            ID_DESCRIPTION,
            &action,
            "UC",
            "UICraft",
            "@uicraft",
            description,
            "Follow",
            anchor,
            320.0,
            viewport,
            &tokens,
        );
        card.set_content_heights(heights.viewport, heights.content);
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        assert!(audit_semantics_tree(&semantics).is_empty());
        (tree, heights)
    };

    let (tree, heights) = mount(&mut card);
    assert!(heights.viewport >= f64::from(tokens.line_height));
    assert!(heights.content > heights.viewport);
    let panel = tree.bounds_of(ID_CARD).unwrap();
    let action_bounds = tree.bounds_of(ID_ACTION).unwrap();
    assert!(panel.y + panel.height <= viewport.height);
    assert_eq!(action_bounds.height, f64::from(tokens.ctrl_height));

    card.handle_event(
        &InputEvent::PointerWheel {
            delta_x: 0.0,
            delta_y: -16.0,
            target: Some(ID_CARD),
        },
        Timestamp(0),
        anchor,
        Some(panel),
    );
    assert_eq!(card.content_scroll_offset(), 16.0);
    card.handle_event(
        &InputEvent::KeyDown {
            key: Key::End,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        Timestamp(1),
        anchor,
        Some(panel),
    );
    assert_eq!(
        card.content_scroll_offset(),
        heights.content - heights.viewport
    );

    let (mut tree, _) = mount(&mut card);
    let desc = tree.bounds_of(ID_DESCRIPTION).unwrap();
    assert!(desc.height >= f64::from(tokens.line_height));
    assert!(desc.y + desc.height <= action_bounds.y);
    assert_eq!(tree.bounds_of(ID_ACTION), Some(action_bounds));
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == description)
    }));
}
