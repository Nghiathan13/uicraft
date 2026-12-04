use uicraft::prelude::*;
use uicraft_components::{
    password_input::{
        handle_password_input, password_input_part, password_input_style,
        password_reveal_button_part, password_reveal_button_style,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_password_input_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let input_style = password_input_style(&tokens);
        let resting = input_style.resolve(&PartState::new());
        let Some(Background::Solid(bg)) = resting.background else {
            panic!("{theme} password_input resting must have a solid background");
        };
        let (r, g, b) = resting.text_color.expect("password_input text color");
        let fg = Color::from_rgb8(r, g, b);
        assert!(
            meets_wcag(fg, bg, WcagLevel::AaNormal),
            "{theme} password_input text contrast ({:.2}:1)",
            contrast_ratio(fg, bg)
        );
        assert!(
            meets_wcag(tokens.fg, bg, WcagLevel::AaNormal),
            "{theme} password_input fg contrast ({:.2}:1)",
            contrast_ratio(tokens.fg, bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, bg, WcagLevel::AaNormal),
            "{theme} password_input placeholder contrast ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, bg)
        );
        assert!(
            meets_wcag(tokens.fg, bg, WcagLevel::UiComponent),
            "{theme} password_input caret contrast ({:.2}:1)",
            contrast_ratio(tokens.fg, bg)
        );

        let input_focused =
            input_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(input_focused.focus_ring_width, Some(2.0));
        let input_ring = input_focused
            .focus_ring_color
            .expect("password_input focus ring");
        assert!(
            meets_wcag(input_ring, bg, WcagLevel::UiComponent),
            "{theme} password_input focus ring vs bg ({:.2}:1)",
            contrast_ratio(input_ring, bg)
        );
        assert!(
            meets_wcag(input_ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} password_input focus ring vs canvas ({:.2}:1)",
            contrast_ratio(input_ring, tokens.canvas)
        );

        let invalid =
            input_style.resolve(&PartState::new().with_flag(PartStateFlags::INVALID, true));
        let invalid_border = invalid.border_color.expect("password_input invalid border");
        assert_eq!(invalid_border, tokens.danger);
        assert!(
            meets_wcag(invalid_border, bg, WcagLevel::UiComponent),
            "{theme} password_input invalid border vs bg ({:.2}:1)",
            contrast_ratio(invalid_border, bg)
        );
        assert!(
            meets_wcag(invalid_border, tokens.canvas, WcagLevel::UiComponent),
            "{theme} password_input invalid border vs canvas ({:.2}:1)",
            contrast_ratio(invalid_border, tokens.canvas)
        );

        // Reveal toggle button icon and focus ring contrast across states.
        let btn_style = password_reveal_button_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
        ] {
            let resolved = btn_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(btn_bg)) = resolved.background else {
                panic!("{theme} reveal button {state} must have a solid background");
            };
            assert!(
                meets_wcag(tokens.fg, btn_bg, WcagLevel::UiComponent),
                "{theme} reveal button {state} icon contrast ({:.2}:1)",
                contrast_ratio(tokens.fg, btn_bg)
            );
            assert!(
                meets_wcag(tokens.fg, btn_bg, WcagLevel::AaNormal),
                "{theme} reveal button {state} fg vs bg contrast ({:.2}:1)",
                contrast_ratio(tokens.fg, btn_bg)
            );
        }

        let btn_focused =
            btn_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(btn_focused.focus_ring_width, Some(2.0));
        let btn_ring = btn_focused
            .focus_ring_color
            .expect("reveal button focus ring");
        assert!(
            meets_wcag(btn_ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} reveal button focus ring vs canvas ({:.2}:1)",
            contrast_ratio(btn_ring, tokens.canvas)
        );

        let input_disabled =
            input_style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            input_disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(input_disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            input_disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );

        let btn_disabled =
            btn_style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            btn_disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(btn_disabled.border_color, Some(tokens.border_disabled));
    }
}

#[test]
fn password_input_publishes_wai_aria_states_secret_guardrail_and_cursors() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 420.0,
        height: 360.0,
    };

    let mut enabled =
        PasswordInput::new(NodeId(1), NodeId(2), PlatformProfile::WindowsLinux).with_initial("pw");
    enabled.set_input_focused(true);

    let mut invalid_revealed =
        PasswordInput::new(NodeId(3), NodeId(4), PlatformProfile::WindowsLinux).with_initial("bad");
    invalid_revealed.set_revealed(true);

    let readonly = PasswordInput::new(NodeId(5), NodeId(6), PlatformProfile::WindowsLinux)
        .with_initial("ro_token")
        .with_readonly(true);

    let disabled = PasswordInput::new(NodeId(7), NodeId(8), PlatformProfile::WindowsLinux)
        .with_initial("locked")
        .with_disabled(true);

    let input_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(240.0),
            height: taffy::Dimension::length(tokens.ctrl_height),
        },
        ..Default::default()
    };
    let btn_layout = tokens.icon_control_layout();

    let mut tree = UnstyledTree::default();
    tree.begin_frame(taffy::Style::default(), Some(enabled.input_id()));

    let rows = [
        (&enabled, "Password", "Enter password", false, 16.0),
        (&invalid_revealed, "API Secret", "", true, 64.0),
        (&readonly, "Recovery Key", "Empty", false, 112.0),
        (&disabled, "Locked Token", "Locked", false, 160.0),
    ];

    for (pw, label, placeholder, is_invalid, y) in rows {
        let input_rect = Rect {
            x: 16.0,
            y,
            width: 240.0,
            height: f64::from(tokens.ctrl_height),
        };
        let reveal_rect = Rect {
            x: 264.0,
            y,
            width: f64::from(tokens.ctrl_height),
            height: f64::from(tokens.ctrl_height),
        };
        tree.add_overlay(
            password_input_part(
                pw,
                label,
                placeholder,
                is_invalid,
                input_layout.clone(),
                &tokens,
            ),
            input_rect,
        );
        tree.add_overlay(
            password_reveal_button_part(pw, btn_layout.clone(), &tokens),
            reveal_rect,
        );
    }
    tree.compute_layout(viewport);

    // Cursors for all variants.
    assert_eq!(tree.cursor_for(Some(NodeId(1))), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(NodeId(2))), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(NodeId(3))), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(NodeId(4))), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(NodeId(5))), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(NodeId(6))), CursorIcon::Pointer);
    assert_eq!(tree.cursor_for(Some(NodeId(7))), CursorIcon::NotAllowed);
    assert_eq!(tree.cursor_for(Some(NodeId(8))), CursorIcon::NotAllowed);

    assert_eq!(tree.hit_test(Point { x: 24.0, y: 176.0 }), Some(NodeId(7)));
    assert_eq!(tree.hit_test(Point { x: 280.0, y: 176.0 }), Some(NodeId(8)));

    // Semantics validation.
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());

    let n_enabled = semantics.find(NodeId(1)).unwrap();
    assert_eq!(n_enabled.role, Role::PasswordInput);
    assert_eq!(n_enabled.label, "Password");
    assert_eq!(n_enabled.placeholder.as_deref(), Some("Enter password"));
    assert_eq!(n_enabled.text_value.as_deref(), Some("pw"));
    assert!(n_enabled.agent.secret);
    assert!(!n_enabled.disabled);
    assert!(!n_enabled.read_only);

    let btn_masked = semantics.find(NodeId(2)).unwrap();
    assert_eq!(btn_masked.role, Role::Button);
    assert_eq!(btn_masked.label, "Show password");
    assert_eq!(btn_masked.controls, vec![NodeId(1)]);
    assert_eq!(btn_masked.pressed, None);
    assert!(!btn_masked.disabled);

    // Even when visually revealed, agent.secret stays true!
    let n_revealed = semantics.find(NodeId(3)).unwrap();
    assert_eq!(n_revealed.role, Role::PasswordInput);
    assert!(n_revealed.agent.secret);
    assert_eq!(n_revealed.invalid, Some(InvalidState::True));
    assert_eq!(n_revealed.placeholder, None);

    let btn_revealed = semantics.find(NodeId(4)).unwrap();
    assert_eq!(btn_revealed.role, Role::Button);
    assert_eq!(btn_revealed.label, "Hide password");
    assert_eq!(btn_revealed.controls, vec![NodeId(3)]);
    assert_eq!(btn_revealed.pressed, None);

    let n_ro = semantics.find(NodeId(5)).unwrap();
    assert!(n_ro.read_only);
    assert!(!n_ro.disabled);
    assert!(n_ro.agent.secret);

    let n_dis = semantics.find(NodeId(7)).unwrap();
    assert!(n_dis.disabled);
    assert!(n_dis.agent.secret);
    let btn_dis = semantics.find(NodeId(8)).unwrap();
    assert!(btn_dis.disabled);

    // Agent snapshot never leaks secrets even when visually revealed.
    let snap = snapshot_tree(&semantics);
    for c in snap.components.iter().filter(|c| c.role == "password") {
        assert_eq!(c.value.as_deref(), Some("[redacted]"));
    }

    // Paint checks: focus ring, danger border, vector SVG eye/eye-off icons, disabled styling.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(NodeId(7)));
    let svg_count = scene
        .commands()
        .iter()
        .filter(|cmd| matches!(cmd, DrawCmd::DrawSvg { rect, .. } if rect.width == 16.0 && rect.height == 16.0))
        .count();
    assert_eq!(
        svg_count, 4,
        "all 4 reveal buttons should draw 16x16 SVG icons"
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == tokens.ring)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == tokens.danger)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.surface_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawSvg { color, .. } if *color == tokens.fg_disabled)
    }));
}

#[test]
fn handle_password_input_selects_and_paints_caret_for_masked_and_unicode_plaintext() {
    let tokens = GeistTokens::from_sheet(
        &StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap(),
    );
    let viewport = Size {
        width: 360.0,
        height: 120.0,
    };
    let input_rect = Rect {
        x: 20.0,
        y: 24.0,
        width: 240.0,
        height: f64::from(tokens.ctrl_height),
    };
    let reveal_rect = Rect {
        x: 268.0,
        y: 24.0,
        width: f64::from(tokens.ctrl_height),
        height: f64::from(tokens.ctrl_height),
    };
    let input_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(input_rect.width as f32),
            height: taffy::Dimension::length(input_rect.height as f32),
        },
        ..Default::default()
    };
    let btn_layout = tokens.icon_control_layout();

    let secret = "mật khẩu🔑";
    let mut pw = PasswordInput::new(NodeId(50), NodeId(51), PlatformProfile::WindowsLinux)
        .with_initial(secret);
    let mut engine = TextEngine::new();
    let mut tree = UnstyledTree::default();

    let rebuild = |tree: &mut UnstyledTree, pw: &PasswordInput, engine: &mut TextEngine| {
        let focused = if pw.is_input_focused() {
            Some(pw.input_id())
        } else if pw.is_reveal_focused() {
            Some(pw.reveal_btn_id())
        } else {
            None
        };
        tree.begin_frame(taffy::Style::default(), focused);
        tree.add_overlay(
            password_input_part(
                pw,
                "Password",
                "Enter password",
                false,
                input_layout.clone(),
                &tokens,
            ),
            input_rect,
        );
        tree.add_overlay(
            password_reveal_button_part(pw, btn_layout.clone(), &tokens),
            reveal_rect,
        );
        tree.compute_layout(viewport);
        tree.prepare_text_parts(engine, 1.0);
    };

    rebuild(&mut tree, &pw, &mut engine);

    // 1. Pointer drag across masked bullets ("•••••••••") selects entire multibyte Unicode secret!
    let start = Point {
        x: input_rect.x + f64::from(tokens.pad_x),
        y: input_rect.y + input_rect.height * 0.5,
    };
    let end = Point {
        x: input_rect.x + input_rect.width - f64::from(tokens.pad_x),
        y: input_rect.y + input_rect.height * 0.5,
    };
    let down = handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerDown {
            position: start,
            target: Some(NodeId(50)),
            button: PointerButton::Primary,
        },
        Timestamp(10),
    );
    assert!(down.contains(&Effect::CapturePointer(NodeId(50))));
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerMoved {
            position: end,
            target: Some(NodeId(50)),
        },
        Timestamp(15),
    );
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerUp {
            position: end,
            target: Some(NodeId(50)),
            button: PointerButton::Primary,
        },
        Timestamp(20),
    );
    assert_eq!(pw.selected_text(), secret);
    assert_eq!(pw.display_selection_range(), Some((0, "•••••••••".len())));

    rebuild(&mut tree, &pw, &mut engine);
    assert!(tree.text_ime_rect(pw.input_id()).is_some());
    let selection_color = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let mut masked_scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut masked_scene), None);
    let masked_icon_hash = masked_scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            DrawCmd::DrawSvg { icon, .. } => Some(icon.content_hash()),
            _ => None,
        })
        .expect("masked reveal SVG icon");
    assert!(masked_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == selection_color)
    }));
    assert!(masked_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.fg)
    }));
    assert!(masked_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == "•••••••••")
    }));

    // 2. Click reveal button -> shows Unicode plaintext while keeping selection & secret semantics.
    let btn_pt = Point {
        x: reveal_rect.x + reveal_rect.width * 0.5,
        y: reveal_rect.y + reveal_rect.height * 0.5,
    };
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerDown {
            position: btn_pt,
            target: Some(NodeId(51)),
            button: PointerButton::Primary,
        },
        Timestamp(30),
    );
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerUp {
            position: btn_pt,
            target: Some(NodeId(51)),
            button: PointerButton::Primary,
        },
        Timestamp(40),
    );
    assert!(pw.is_revealed());
    assert_eq!(pw.display_selection_range(), Some((0, secret.len())));

    // Re-focus input and re-drag on revealed Unicode text.
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerDown {
            position: start,
            target: Some(NodeId(50)),
            button: PointerButton::Primary,
        },
        Timestamp(50),
    );
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerMoved {
            position: end,
            target: Some(NodeId(50)),
        },
        Timestamp(55),
    );
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::PointerUp {
            position: end,
            target: Some(NodeId(50)),
            button: PointerButton::Primary,
        },
        Timestamp(60),
    );
    assert_eq!(pw.selected_text(), secret);

    rebuild(&mut tree, &pw, &mut engine);
    let mut revealed_scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut revealed_scene), None);
    let revealed_icon_hash = revealed_scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            DrawCmd::DrawSvg { icon, .. } => Some(icon.content_hash()),
            _ => None,
        })
        .expect("revealed hide-password SVG icon");
    assert_ne!(
        masked_icon_hash, revealed_icon_hash,
        "eye and eye-off SVG icons must differ visually"
    );
    assert!(
        revealed_scene.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::DrawText { text, .. } if text.as_ref() == secret)
        })
    );

    // 3. Clearing text paints placeholder.
    handle_password_input(
        &mut pw,
        &tree,
        &InputEvent::KeyDown {
            key: Key::Backspace,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(70),
    );
    assert_eq!(pw.value(), "");
    rebuild(&mut tree, &pw, &mut engine);
    let mut empty_scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut empty_scene), None);
    assert!(empty_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, .. }
            if text.as_ref() == "Enter password"
                && rect.x >= input_rect.x + f64::from(tokens.pad_x))
    }));
}
