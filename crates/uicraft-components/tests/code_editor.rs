use std::cell::RefCell;
use std::rc::Rc;

use uicraft::prelude::*;
use uicraft_components::{
    code_editor::{
        code_editor_part, code_editor_style, code_editor_viewport, geist_syntax_rgb,
        paint_geist_code_editor_scaled,
    },
    tokens::GeistTokens,
};

#[test]
fn code_editor_syntax_line_numbers_and_focus_ring_meet_wcag_contrast_across_all_themes() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];
    let all_kinds = [
        SyntaxTokenKind::Plain,
        SyntaxTokenKind::Keyword,
        SyntaxTokenKind::TypeName,
        SyntaxTokenKind::Function,
        SyntaxTokenKind::StringLit,
        SyntaxTokenKind::NumberLit,
        SyntaxTokenKind::Comment,
        SyntaxTokenKind::Operator,
        SyntaxTokenKind::Macro,
        SyntaxTokenKind::Attribute,
    ];

    for (theme, tokens) in themes {
        let surface = code_editor_style(&tokens).resolve(&PartState::new());
        let editor_bg = match surface.background {
            Some(Background::Solid(color)) => color,
            _ => tokens.surface,
        };

        for kind in all_kinds {
            let (r, g, b) = geist_syntax_rgb(kind, &tokens);
            let fg = Color::from_rgb8(r, g, b);
            assert!(
                meets_wcag(fg, editor_bg, WcagLevel::AaNormal),
                "{theme} {kind:?} contrast ({:.2}:1) must meet WCAG AA normal",
                contrast_ratio(fg, editor_bg)
            );
        }

        assert!(
            meets_wcag(
                tokens.fg_muted,
                tokens.surface_elevated,
                WcagLevel::AaNormal
            ),
            "{theme} line number fg_muted on surface_elevated contrast"
        );

        let focused = code_editor_style(&tokens)
            .resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let ring = focused.focus_ring_color.expect("focus ring color");
        assert!(
            meets_wcag(ring, tokens.surface, WcagLevel::UiComponent),
            "{theme} focus ring contrast"
        );
    }
}

#[test]
fn code_editor_part_and_painter_mount_valid_wai_aria_and_stay_within_frame() {
    let light = GeistTokens::from_sheet(
        &StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap(),
    );
    let dark = GeistTokens::from_sheet(
        &StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap(),
    );

    let frame = Rect {
        x: 16.0,
        y: 20.0,
        width: 480.0,
        height: 240.0,
    };
    let sample =
        "#[derive(Debug)]\npub fn answer() -> usize {\n    println!(\"hi\"); // 42\n    42\n}";
    let mut engine = TextEngine::new();

    for (name, tokens, expected_active_bg) in [
        ("light", &light, Color::from_rgba8(0, 0, 0, 12)),
        ("dark", &dark, Color::from_rgba8(255, 255, 255, 14)),
    ] {
        let viewport = code_editor_viewport(frame, tokens);
        assert!(viewport.x > frame.x);
        assert!(viewport.y > frame.y);
        assert!(viewport.x + viewport.width < frame.x + frame.width);
        assert!(viewport.y + viewport.height < frame.y + frame.height);

        let mut editor = CodeEditor::new(
            NodeId(10),
            sample,
            PlatformProfile::WindowsLinux,
            Size {
                width: viewport.width,
                height: viewport.height,
            },
            20.0,
        );
        editor.set_focused(true);

        let scene = Rc::new(RefCell::new(Scene::new()));
        let full_vp = Size {
            width: 600.0,
            height: 400.0,
        };
        paint_geist_code_editor_scaled(
            &mut PaintCx::new(full_vp, &mut scene.borrow_mut()),
            &mut engine,
            &editor,
            &mut RustSyntaxHighlighter,
            frame,
            editor.line_height(),
            tokens,
            1.25,
        );

        assert!(
            scene.borrow().commands().iter().any(|cmd| matches!(
                cmd,
                DrawCmd::FillRoundedRect { color, .. } if *color == expected_active_bg
            )),
            "{name} theme active_line_bg must be painted"
        );
        assert!(scene.borrow().commands().iter().any(|cmd| matches!(
            cmd,
            DrawCmd::DrawRichText { runs, .. } if runs.iter().any(|r| r.text.as_ref() == "fn")
        )));

        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), Some(editor.id()));
        tree.on_input_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        tree.add_overlay(
            code_editor_part(
                &editor,
                "Source editor",
                Rc::clone(&scene),
                taffy::Style::default(),
                tokens,
            ),
            frame,
        );
        tree.compute_layout(full_vp);

        assert_eq!(tree.cursor_for(Some(editor.id())), CursorIcon::Text);
        assert_eq!(
            tree.hit_test(Point {
                x: frame.x + 20.0,
                y: frame.y + 20.0,
            }),
            Some(editor.id())
        );

        let semantics = tree.semantics_tree();
        let node = semantics.find(editor.id()).unwrap();
        assert_eq!(node.role, Role::MultilineTextInput);
        assert_eq!(node.label, "Source editor");
        assert!(audit_semantics_tree(&semantics).is_empty());

        let mut painted = Scene::new();
        tree.paint(&mut PaintCx::new(full_vp, &mut painted), None);
        assert!(painted.commands().iter().any(|cmd| matches!(
            cmd,
            DrawCmd::StrokeRoundedRect { width, color, .. }
                if *width == 2.0 && *color == tokens.ring
        )));
    }

    // Disabled editor is non-interactive and publishes disabled=true.
    let disabled_editor = CodeEditor::new(
        NodeId(11),
        "let x = 1;",
        PlatformProfile::WindowsLinux,
        Size::default(),
        20.0,
    )
    .with_disabled(true);
    let mut tree = UnstyledTree::default();
    tree.add_overlay(
        code_editor_part(
            &disabled_editor,
            "Disabled editor",
            Rc::new(RefCell::new(Scene::new())),
            taffy::Style::default(),
            &dark,
        ),
        frame,
    );
    tree.compute_layout(Size {
        width: 600.0,
        height: 400.0,
    });
    assert_eq!(
        tree.hit_test(Point {
            x: frame.x + 20.0,
            y: frame.y + 20.0,
        }),
        None
    );
    let semantics = tree.semantics_tree();
    assert!(semantics.find(disabled_editor.id()).unwrap().disabled);
    assert!(audit_semantics_tree(&semantics).is_empty());
}
