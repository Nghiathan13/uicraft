use uicraft::prelude::*;
use uicraft_components::{
    textarea::{
        RESIZE_HANDLE_HIT, RESIZE_MIN_WIDTH, ResizeHandles, ResizeRoute, anchored_origin, grip_hit,
        resize_bounds, resize_corner_part, resize_cursor, resize_cursor_for, resize_grip_part,
        resize_handle_part, resize_route, resize_width_bounds, textarea_part, textarea_style,
    },
    tokens::GeistTokens,
};

#[test]
fn geist_textarea_meets_wcag_contrast_across_all_themes_and_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = textarea_style(&tokens);
        let resting = style.resolve(&PartState::new());
        let Some(Background::Solid(bg)) = resting.background else {
            panic!("{theme} textarea resting must have a solid background");
        };
        let (r, g, b) = resting.text_color.expect("textarea text color");
        let fg = Color::from_rgb8(r, g, b);
        assert!(
            meets_wcag(fg, bg, WcagLevel::AaNormal),
            "{theme} textarea text contrast ({:.2}:1)",
            contrast_ratio(fg, bg)
        );
        assert!(
            meets_wcag(tokens.fg, bg, WcagLevel::AaNormal),
            "{theme} textarea fg contrast ({:.2}:1)",
            contrast_ratio(tokens.fg, bg)
        );
        assert!(
            meets_wcag(tokens.fg_muted, bg, WcagLevel::AaNormal),
            "{theme} textarea placeholder contrast ({:.2}:1)",
            contrast_ratio(tokens.fg_muted, bg)
        );
        assert!(
            meets_wcag(tokens.fg, bg, WcagLevel::UiComponent),
            "{theme} textarea caret contrast ({:.2}:1)",
            contrast_ratio(tokens.fg, bg)
        );

        let focused =
            style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        assert_eq!(focused.focus_ring_width, Some(2.0));
        let ring = focused.focus_ring_color.expect("textarea focus ring");
        assert!(
            meets_wcag(ring, bg, WcagLevel::UiComponent),
            "{theme} textarea focus ring vs input bg ({:.2}:1)",
            contrast_ratio(ring, bg)
        );
        assert!(
            meets_wcag(ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} textarea focus ring vs canvas ({:.2}:1)",
            contrast_ratio(ring, tokens.canvas)
        );

        let invalid = style.resolve(&PartState::new().with_flag(PartStateFlags::INVALID, true));
        let invalid_border = invalid.border_color.expect("textarea invalid border");
        assert_eq!(invalid_border, tokens.danger);
        assert!(
            meets_wcag(invalid_border, bg, WcagLevel::UiComponent),
            "{theme} textarea invalid border vs input bg ({:.2}:1)",
            contrast_ratio(invalid_border, bg)
        );
        assert!(
            meets_wcag(invalid_border, tokens.canvas, WcagLevel::UiComponent),
            "{theme} textarea invalid border vs canvas ({:.2}:1)",
            contrast_ratio(invalid_border, tokens.canvas)
        );

        let disabled = style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            disabled.background,
            Some(Background::Solid(tokens.surface_disabled))
        );
        assert_eq!(disabled.border_color, Some(tokens.border_disabled));
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
    }
}

#[test]
fn textarea_publishes_wai_aria_states_and_cursors_for_all_variants() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 400.0,
        height: 400.0,
    };

    let mut enabled = TextArea::multiline(NodeId(1), "", PlatformProfile::WindowsLinux);
    enabled.set_focused(true);
    let invalid = TextArea::multiline(NodeId(2), "bad\ninput", PlatformProfile::WindowsLinux);
    let readonly = TextArea::multiline(NodeId(3), "Fixed\nnote", PlatformProfile::WindowsLinux)
        .with_readonly(true);
    let disabled =
        TextArea::multiline(NodeId(4), "Locked", PlatformProfile::WindowsLinux).with_disabled(true);

    let mut tree = UnstyledTree::default();
    tree.begin_frame(taffy::Style::default(), Some(enabled.id()));
    let rects = [
        Rect {
            x: 16.0,
            y: 16.0,
            width: 280.0,
            height: 80.0,
        },
        Rect {
            x: 16.0,
            y: 112.0,
            width: 280.0,
            height: 80.0,
        },
        Rect {
            x: 16.0,
            y: 208.0,
            width: 280.0,
            height: 80.0,
        },
        Rect {
            x: 16.0,
            y: 304.0,
            width: 280.0,
            height: 80.0,
        },
    ];
    let layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(280.0),
            height: taffy::Dimension::length(80.0),
        },
        ..Default::default()
    };

    tree.add_overlay(
        textarea_part(
            &enabled,
            "Release notes",
            "Write release notes...",
            false,
            layout.clone(),
            &tokens,
        ),
        rects[0],
    );
    tree.add_overlay(
        textarea_part(
            &invalid,
            String::from("Error details"),
            "",
            true,
            layout.clone(),
            &tokens,
        ),
        rects[1],
    );
    tree.add_overlay(
        textarea_part(
            &readonly,
            "Audit log",
            "No logs",
            false,
            layout.clone(),
            &tokens,
        ),
        rects[2],
    );
    tree.add_overlay(
        textarea_part(
            &disabled,
            "Archived summary",
            "No summary",
            false,
            layout,
            &tokens,
        ),
        rects[3],
    );
    tree.compute_layout(viewport);

    // Cursors and hit-testing.
    assert_eq!(tree.cursor_for(Some(enabled.id())), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(invalid.id())), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(readonly.id())), CursorIcon::Text);
    assert_eq!(tree.cursor_for(Some(disabled.id())), CursorIcon::NotAllowed);
    assert_eq!(
        tree.hit_test(Point {
            x: rects[3].x + 12.0,
            y: rects[3].y + 12.0
        }),
        Some(disabled.id())
    );

    // Semantics validation.
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());

    let n_enabled = semantics.find(enabled.id()).unwrap();
    assert_eq!(n_enabled.role, Role::MultilineTextInput);
    assert_eq!(n_enabled.label, "Release notes");
    assert_eq!(n_enabled.text_value.as_deref(), Some(""));
    assert_eq!(
        n_enabled.placeholder.as_deref(),
        Some("Write release notes...")
    );
    assert_eq!(n_enabled.invalid, None);
    assert!(!n_enabled.disabled);
    assert!(!n_enabled.read_only);

    let n_invalid = semantics.find(invalid.id()).unwrap();
    assert_eq!(n_invalid.role, Role::MultilineTextInput);
    assert_eq!(n_invalid.label, "Error details");
    assert_eq!(n_invalid.text_value.as_deref(), Some("bad\ninput"));
    assert_eq!(n_invalid.placeholder, None);
    assert_eq!(n_invalid.invalid, Some(InvalidState::True));

    let n_readonly = semantics.find(readonly.id()).unwrap();
    assert_eq!(n_readonly.role, Role::MultilineTextInput);
    assert!(n_readonly.read_only);
    assert!(!n_readonly.disabled);

    let n_disabled = semantics.find(disabled.id()).unwrap();
    assert_eq!(n_disabled.role, Role::MultilineTextInput);
    assert!(n_disabled.disabled);

    // Paint check: focus ring on enabled, danger border on invalid, disabled surface/border on disabled.
    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(disabled.id()));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == tokens.ring)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, color, .. }
            if *rect == rects[1] && *color == tokens.danger)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == rects[3] && *color == tokens.surface_disabled)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, color, .. }
            if *rect == rects[3] && *color == tokens.border_disabled)
    }));
}

#[test]
fn textarea_paints_multiline_selection_caret_and_placeholder_within_padded_bounds() {
    let tokens = GeistTokens::from_sheet(
        &StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap(),
    );
    let viewport = Size {
        width: 360.0,
        height: 160.0,
    };
    let bounds = Rect {
        x: 20.0,
        y: 20.0,
        width: 300.0,
        height: 96.0,
    };
    let layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(bounds.width as f32),
            height: taffy::Dimension::length(bounds.height as f32),
        },
        ..Default::default()
    };
    let id = NodeId(50);
    let mut area =
        TextArea::multiline(id, "First line\nSecond line", PlatformProfile::WindowsLinux);
    let mut engine = TextEngine::new();
    let mut tree = UnstyledTree::default();

    let rebuild = |tree: &mut UnstyledTree, area: &TextArea, engine: &mut TextEngine| {
        tree.begin_frame(
            taffy::Style::default(),
            area.is_focused().then_some(area.id()),
        );
        tree.add_overlay(
            textarea_part(
                area,
                "Notes",
                "Write release notes...",
                false,
                layout.clone(),
                &tokens,
            ),
            bounds,
        );
        tree.compute_layout(viewport);
        tree.prepare_text_parts(engine, 1.0);
    };

    rebuild(&mut tree, &area, &mut engine);

    // Drag from line 1 into line 2 via handle_text_input.
    let line1 = Point {
        x: bounds.x + f64::from(tokens.pad_x) + 1.0,
        y: bounds.y + f64::from(tokens.pad_y) + 4.0,
    };
    let line2 = Point {
        x: bounds.x + bounds.width - f64::from(tokens.pad_x) - 4.0,
        y: bounds.y + f64::from(tokens.pad_y) + f64::from(tokens.line_height) + 4.0,
    };
    let down = handle_text_input(
        &mut area,
        &tree,
        &InputEvent::PointerDown {
            position: line1,
            target: Some(id),
            button: PointerButton::Primary,
        },
        Timestamp(10),
    );
    assert!(down.contains(&Effect::CapturePointer(id)));
    handle_text_input(
        &mut area,
        &tree,
        &InputEvent::PointerMoved {
            position: line2,
            target: Some(id),
        },
        Timestamp(15),
    );
    handle_text_input(
        &mut area,
        &tree,
        &InputEvent::PointerUp {
            position: line2,
            target: Some(id),
            button: PointerButton::Primary,
        },
        Timestamp(20),
    );
    assert_eq!(area.selected_text(), "First line\nSecond line");

    rebuild(&mut tree, &area, &mut engine);
    let ime_rect = tree.text_ime_rect(area.id()).expect("ime caret rect");
    assert!(ime_rect.x >= bounds.x + f64::from(tokens.pad_x));
    assert!(ime_rect.y > bounds.y + f64::from(tokens.pad_y));

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    let selection_color = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let selection_rects: Vec<_> = scene
        .commands()
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::FillRoundedRect { rect, color, .. } if *color == selection_color => {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        selection_rects.len(),
        2,
        "multiline selection across 2 lines should emit 2 selection highlight rects"
    );
    assert!(
        selection_rects[1].y > selection_rects[0].y,
        "second line selection rect must sit below first line"
    );
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { color, .. } if *color == tokens.fg)
    }));

    // Clearing text paints placeholder.
    handle_text_input(
        &mut area,
        &tree,
        &InputEvent::KeyDown {
            key: Key::Backspace,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(30),
    );
    assert_eq!(area.text(), "");
    rebuild(&mut tree, &area, &mut engine);
    let mut empty_scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut empty_scene), None);
    assert!(empty_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, .. }
            if text.as_ref() == "Write release notes..."
                && rect.x >= bounds.x + f64::from(tokens.pad_x)
                && rect.y >= bounds.y + f64::from(tokens.pad_y))
    }));
}

#[test]
fn textarea_recipe_flags_invalid_when_length_validation_fails() {
    let tokens = GeistTokens::geist_dark();
    let layout = taffy::Style::default();
    let mut area =
        TextArea::multiline(NodeId(90), "", PlatformProfile::WindowsLinux).with_max_length(2);
    area.set_focused(true);
    area.handle_event(&InputEvent::ImeCommit("abcdef".into()), Timestamp(1));
    assert_eq!(
        area.text(),
        "ab",
        "maxlength phải chặn ngay trong primitive"
    );

    let part = textarea_part(&area, "Notes", "", false, layout.clone(), &tokens);
    assert_eq!(part.semantics.as_ref().unwrap().invalid, None);
    assert!(!part.state.flags.contains(PartStateFlags::INVALID));

    // Nội dung do app đặt vượt giới hạn, sau đó người dùng sửa -> TooLong -> invalid.
    area.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(90),
            action: SemanticAction::SetText("abcdef".into()),
        },
        Timestamp(2),
    );
    area.handle_event(
        &InputEvent::KeyDown {
            key: Key::Backspace,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        Timestamp(3),
    );
    assert_eq!(area.validation_state(), ValidationState::TooLong);
    // Lỗi chỉ được công bố sau `validate()` (xem test required bên dưới).
    area.validate();

    let part = textarea_part(&area, "Notes", "", false, layout, &tokens);
    assert_eq!(
        part.semantics.as_ref().unwrap().invalid,
        Some(InvalidState::True)
    );
    assert!(part.state.flags.contains(PartStateFlags::INVALID));
}

#[test]
fn textarea_recipe_only_publishes_required_error_after_validate() {
    let tokens = GeistTokens::geist_dark();
    let layout = taffy::Style::default();
    let mut area =
        TextArea::multiline(NodeId(92), "", PlatformProfile::WindowsLinux).with_required(true);

    let part = textarea_part(&area, "Notes", "", false, layout.clone(), &tokens);
    assert!(part.semantics.as_ref().unwrap().required);
    assert_eq!(part.semantics.as_ref().unwrap().invalid, None);
    assert!(!part.state.flags.contains(PartStateFlags::INVALID));

    area.validate();
    let part = textarea_part(&area, "Notes", "", false, layout, &tokens);
    assert_eq!(
        part.semantics.as_ref().unwrap().invalid,
        Some(InvalidState::True)
    );
    assert!(part.state.flags.contains(PartStateFlags::INVALID));
}

#[test]
fn textarea_recipe_applies_auto_size_min_and_max_height() {
    let tokens = GeistTokens::geist_dark();
    let area = TextArea::multiline(NodeId(94), "", PlatformProfile::WindowsLinux)
        .with_auto_size(AutoSize::new(2).with_max_lines(10));
    let part = textarea_part(&area, "Notes", "", false, taffy::Style::default(), &tokens);
    let line = f64::from(tokens.line_height);
    let pad = f64::from(tokens.pad_y) * 2.0;
    assert_eq!(
        part.layout.min_size.height,
        taffy::LengthPercentageAuto::length((2.0 * line + pad) as f32)
    );
    assert_eq!(
        part.layout.max_size.height,
        taffy::LengthPercentageAuto::length((10.0 * line + pad) as f32)
    );

    // Không có policy -> chiều cao do caller quyết định, không kẹp.
    let plain = TextArea::multiline(NodeId(95), "", PlatformProfile::WindowsLinux);
    let part = textarea_part(&plain, "Notes", "", false, taffy::Style::default(), &tokens);
    assert_eq!(
        part.layout.min_size.height,
        taffy::LengthPercentageAuto::auto()
    );
}

#[test]
fn resize_handle_meets_target_size_and_exposes_splitter_semantics() {
    let tokens = GeistTokens::geist_dark();
    let policy = AutoSize::new(2).with_max_lines(10);
    let (min_h, max_h) = resize_bounds(&tokens, policy);
    let line = f64::from(tokens.line_height);
    let pad = f64::from(tokens.pad_y) * 2.0;
    assert_eq!(min_h, 2.0 * line + pad);
    assert_eq!(max_h, 10.0 * line + pad);

    let mut handle = Resizable::new(NodeId(96), Orientation::Vertical, min_h, max_h, min_h, 16.0)
        .with_collapsible(false);

    // Kéo vượt biên luôn bị kẹp (drag 1:1 + clamp nằm trong Resizable).
    handle.set_size(min_h - 40.0);
    assert_eq!(handle.primary_size(), min_h);
    handle.set_size(max_h + 40.0);
    assert_eq!(handle.primary_size(), max_h);

    let part = resize_handle_part(&handle, &tokens);
    assert!(part.interactive);
    assert_eq!(part.cursor, Some(CursorIcon::NsResize));

    let node = part.semantics.unwrap();
    assert_eq!(node.role, Role::Splitter);
    // Handle kéo lên/xuống -> separator nằm ngang.
    assert_eq!(node.orientation, Some(Orientation::Horizontal));
    let range = node.range.expect("Resizable phải có aria-valuenow/min/max");
    assert_eq!(range.min, min_h);
    assert_eq!(range.max, max_h);
    assert_eq!(node.value, Some(max_h));
}

#[test]
fn width_handle_and_corner_use_the_right_cursors_and_silent_semantics() {
    let tokens = GeistTokens::geist_dark();
    let (min_w, max_w) = resize_width_bounds(640.0);
    assert_eq!(min_w, RESIZE_MIN_WIDTH);
    assert!(max_w >= min_w);

    let width = Resizable::new(
        NodeId(97),
        Orientation::Horizontal,
        min_w,
        max_w,
        320.0,
        16.0,
    )
    .with_collapsible(false);
    let part = resize_handle_part(&width, &tokens);
    assert_eq!(part.cursor, Some(CursorIcon::EwResize));
    let node = part.semantics.unwrap();
    assert_eq!(node.role, Role::Splitter);
    // Kéo trái/phải -> separator dọc.
    assert_eq!(node.orientation, Some(Orientation::Vertical));

    // Góc kéo 2 trục chỉ là vùng kéo, không semantics: ARIA vẫn là 2 Separator 1 trục.
    let corner = resize_corner_part(NodeId(98), &tokens);
    assert_eq!(corner.cursor, Some(CursorIcon::NwseResize));
    assert!(corner.interactive);
    assert!(corner.semantics.is_none());
}

#[test]
fn demo_anchor_keeps_the_right_edge_and_top_fixed_so_resize_tracks_the_cursor() {
    let area = Rect {
        x: 100.0,
        y: 50.0,
        width: 800.0,
        height: 600.0,
    };
    let margin = 16.0;
    // Góc trên-trái cố định: cùng một origin cho mọi kích thước khung, nên mép dưới/phải
    // chạy đúng 1:1 với con trỏ (không bị bù một nửa như khi căn giữa).
    let (x0, top0) = anchored_origin(area, margin);
    assert_eq!(x0, area.x + margin);
    assert_eq!(top0, area.y + margin);
    assert_eq!(anchored_origin(area, margin), (x0, top0));
}

#[test]
fn grip_accepts_one_or_two_resizables_with_the_right_cursor() {
    let tokens = GeistTokens::geist_dark();
    let height = Resizable::new(NodeId(99), Orientation::Vertical, 100.0, 300.0, 200.0, 16.0)
        .with_collapsible(false);
    let width = Resizable::new(
        NodeId(100),
        Orientation::Horizontal,
        160.0,
        640.0,
        320.0,
        16.0,
    )
    .with_collapsible(false);

    // Chỉ chiều cao: 1D Splitter chuẩn, cursor `ns-resize`.
    let only = resize_grip_part(NodeId(101), ResizeHandles::height_only(&height), &tokens);
    assert!(only.interactive);
    assert_eq!(only.cursor, Some(CursorIcon::NsResize));
    let node = only.semantics.unwrap();
    assert_eq!(
        node.id,
        NodeId(101),
        "grip dùng id của chính nó, không phải id handle"
    );
    assert_eq!(node.role, Role::Splitter);
    assert_eq!(node.value_text.as_deref(), Some("200 px"));

    // Cả 2 trục: cursor `nwse-resize` (đúng cursor gripper của textarea), valuetext 2 chiều.
    let both = resize_grip_part(NodeId(101), ResizeHandles::both(&height, &width), &tokens);
    assert_eq!(both.cursor, Some(CursorIcon::NwseResize));
    let node = both.semantics.unwrap();
    assert_eq!(node.id, NodeId(101));
    assert_eq!(node.role, Role::Splitter);
    assert_eq!(node.value_text.as_deref(), Some("320 × 200 px"));
}

#[test]
fn resize_route_never_steals_events_from_the_textarea() {
    use ResizeRoute::*;

    // PointerDown trên textarea -> pass-through, để gõ/chọn text bình thường.
    assert_eq!(resize_route(false, false, true, true, false), PassThrough);
    // PointerDown trên grip -> do grip xử lý.
    assert_eq!(resize_route(true, false, false, true, false), Pointer);
    // Đang kéo: pointer event vẫn thuộc grip dù con trỏ đã rời khỏi grip.
    assert_eq!(resize_route(false, true, false, true, false), Pointer);
    // Phím chỉ thuộc grip khi **grip** đang focus (không phải textarea).
    assert_eq!(resize_route(false, false, true, false, true), Keys);
    assert_eq!(resize_route(false, false, false, false, true), PassThrough);
    // Event khác (timer, text changed, ...) không bị nuốt.
    assert_eq!(resize_route(false, false, true, false, false), PassThrough);

    // Cursor phải giữ đúng trong lúc kéo.
    assert_eq!(resize_cursor(true), CursorIcon::NwseResize);
    assert_eq!(resize_cursor(false), CursorIcon::NsResize);
}

#[test]
fn grip_hit_region_is_exactly_the_corner_button() {
    let tokens = GeistTokens::geist_dark();
    let viewport = Size {
        width: 640.0,
        height: 480.0,
    };
    let box_rect = Rect {
        x: 40.0,
        y: 30.0,
        width: 320.0,
        height: 120.0,
    };
    let area = TextArea::multiline(NodeId(2), "hello", PlatformProfile::WindowsLinux);
    let height = Resizable::new(NodeId(3), Orientation::Vertical, 48.0, 240.0, 120.0, 16.0)
        .with_collapsible(false);
    let width = Resizable::new(
        NodeId(4),
        Orientation::Horizontal,
        160.0,
        640.0,
        320.0,
        16.0,
    )
    .with_collapsible(false);
    let grip_id = NodeId(5);
    let grip = Rect {
        x: box_rect.x + box_rect.width - RESIZE_HANDLE_HIT,
        y: box_rect.y + box_rect.height - RESIZE_HANDLE_HIT,
        width: RESIZE_HANDLE_HIT,
        height: RESIZE_HANDLE_HIT,
    };

    let mut tree = UnstyledTree::new(NodeId(1), "Textarea resize");
    tree.begin_frame(taffy::Style::default(), None);
    tree.add_overlay(
        textarea_part(
            &area,
            "Notes",
            "",
            false,
            taffy::Style {
                size: taffy::Size {
                    width: taffy::Dimension::length(320.0),
                    height: taffy::Dimension::length(120.0),
                },
                ..Default::default()
            },
            &tokens,
        ),
        box_rect,
    );
    tree.add_overlay(
        resize_grip_part(grip_id, ResizeHandles::both(&height, &width), &tokens),
        grip,
    );
    tree.compute_layout(viewport);

    // Trong grip -> grip.
    assert_eq!(
        tree.hit_test(Point {
            x: grip.x + 12.0,
            y: grip.y + 12.0
        }),
        Some(grip_id)
    );
    // Ngay trên grip -> textarea (vùng grip không được phình lên cả khung).
    assert_eq!(
        tree.hit_test(Point {
            x: grip.x + 12.0,
            y: grip.y - 2.0
        }),
        Some(NodeId(2))
    );
    // Bên trái grip -> textarea.
    assert_eq!(
        tree.hit_test(Point {
            x: grip.x - 2.0,
            y: grip.y + 12.0
        }),
        Some(NodeId(2))
    );

    // 8 hướng ngoài vùng (mỗi hướng 1px): KHÔNG được trả về grip.
    for point in [
        Point {
            x: grip.x + 12.0,
            y: grip.y - 1.0,
        }, // N
        Point {
            x: grip.x + 25.0,
            y: grip.y - 1.0,
        }, // NE
        Point {
            x: grip.x + 25.0,
            y: grip.y + 12.0,
        }, // E
        Point {
            x: grip.x + 25.0,
            y: grip.y + 25.0,
        }, // SE
        Point {
            x: grip.x + 12.0,
            y: grip.y + 25.0,
        }, // S
        Point {
            x: grip.x - 1.0,
            y: grip.y + 25.0,
        }, // SW
        Point {
            x: grip.x - 1.0,
            y: grip.y + 12.0,
        }, // W
        Point {
            x: grip.x - 1.0,
            y: grip.y - 1.0,
        }, // NW
    ] {
        assert_ne!(
            tree.hit_test(point),
            Some(grip_id),
            "ngoài vùng 1px mà vẫn trúng grip: {point:?}"
        );
    }
}

#[test]
fn grip_hit_and_cursor_follow_the_real_rect_only() {
    let grip = Rect {
        x: 300.0,
        y: 196.0,
        width: 24.0,
        height: 24.0,
    };
    assert!(grip_hit(Some(grip), Point { x: 312.0, y: 208.0 }));
    // Ngoài rect 1px theo từng cạnh -> không phải grip (không resize được).
    assert!(!grip_hit(Some(grip), Point { x: 299.0, y: 208.0 }));
    assert!(!grip_hit(Some(grip), Point { x: 312.0, y: 195.0 }));
    assert!(!grip_hit(Some(grip), Point { x: 325.0, y: 208.0 }));
    assert!(!grip_hit(None, Point { x: 312.0, y: 208.0 }));

    // Hover đúng grip -> cursor resize; ngoài grip -> None (part dưới trả `Text`).
    assert_eq!(
        resize_cursor_for(Some(grip), Point { x: 312.0, y: 208.0 }, false, true),
        Some(CursorIcon::NwseResize)
    );
    assert_eq!(
        resize_cursor_for(Some(grip), Point { x: 100.0, y: 100.0 }, false, true),
        None
    );
    // Đang kéo: giữ cursor resize kể cả khi con trỏ đã rời grip.
    assert_eq!(
        resize_cursor_for(Some(grip), Point { x: 100.0, y: 100.0 }, true, false),
        Some(CursorIcon::NsResize)
    );
}

#[test]
fn grip_hit_rejects_all_eight_directions_outside_the_rect() {
    let grip = Rect {
        x: 300.0,
        y: 196.0,
        width: 24.0,
        height: 24.0,
    };
    // Trong vùng: 4 góc + tâm.
    for point in [
        Point { x: 300.0, y: 196.0 },
        Point { x: 323.0, y: 196.0 },
        Point { x: 300.0, y: 219.0 },
        Point { x: 323.0, y: 219.0 },
        Point { x: 312.0, y: 208.0 },
    ] {
        assert!(
            grip_hit(Some(grip), point),
            "phải hit trong rect: {point:?}"
        );
    }
    // Ngoài vùng: 8 hướng, mỗi hướng 1px ra ngoài.
    for point in [
        Point { x: 312.0, y: 195.0 }, // N
        Point { x: 325.0, y: 195.0 }, // NE
        Point { x: 325.0, y: 208.0 }, // E
        Point { x: 325.0, y: 220.0 }, // SE
        Point { x: 312.0, y: 220.0 }, // S
        Point { x: 299.0, y: 220.0 }, // SW
        Point { x: 299.0, y: 208.0 }, // W
        Point { x: 299.0, y: 195.0 }, // NW
    ] {
        assert!(
            !grip_hit(Some(grip), point),
            "không được hit ngoài rect: {point:?}"
        );
    }
}

#[test]
fn grip_style_reacts_to_hover_pressed_and_focus_tokens() {
    let tokens = GeistTokens::geist_dark();
    let height = Resizable::new(NodeId(99), Orientation::Vertical, 100.0, 300.0, 200.0, 16.0)
        .with_collapsible(false);
    let part = resize_grip_part(NodeId(101), ResizeHandles::height_only(&height), &tokens);

    let style = match &part.renderer {
        PartRenderer::Styled(style) | PartRenderer::StyledWithCustom(style, _) => style.clone(),
        _ => panic!("grip phải có Style để resolve token state"),
    };
    let base = style.resolve(&PartState::new());
    let hover = style.resolve(&PartState::new().with_flag(PartStateFlags::HOVER, true));
    let pressed = style.resolve(&PartState::new().with_flag(PartStateFlags::PRESSED, true));
    let focus = style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));

    // Nền (vùng chạm = vùng nhìn thấy) đổi theo state.
    assert_ne!(hover.background, base.background, "hover phải đổi nền grip");
    assert_eq!(
        pressed.background,
        Some(Background::Solid(tokens.accent)),
        "đang kéo phải là màu accent"
    );
    assert_ne!(
        hover.text_color, base.text_color,
        "glyph phải đổi màu khi hover"
    );
    assert_ne!(
        pressed.text_color, hover.text_color,
        "glyph lúc kéo phải khác hover"
    );
    assert!(
        focus.focus_ring_width.unwrap_or(0.0) > 0.0,
        "focus phải có focus ring"
    );
}

#[test]
fn grip_sets_pressed_state_while_dragging() {
    let tokens = GeistTokens::geist_dark();
    let mut height = Resizable::new(NodeId(99), Orientation::Vertical, 100.0, 300.0, 200.0, 16.0)
        .with_collapsible(false);
    let part = resize_grip_part(NodeId(101), ResizeHandles::height_only(&height), &tokens);
    assert!(
        !part.state.flags.contains(PartStateFlags::PRESSED),
        "chưa kéo thì không được PRESSED"
    );

    // PointerDown phải nhắm đúng id handle, sau đó move để bắt đầu drag.
    height.handle_event(&InputEvent::PointerDown {
        position: Point { x: 10.0, y: 10.0 },
        button: PointerButton::Primary,
        target: Some(NodeId(99)),
    });
    height.handle_event(&InputEvent::PointerMoved {
        position: Point { x: 10.0, y: 25.0 },
        target: Some(NodeId(99)),
    });
    assert!(height.is_dragging(), "phải đang kéo sau khi move");
    let part = resize_grip_part(NodeId(101), ResizeHandles::height_only(&height), &tokens);
    assert!(
        part.state.flags.contains(PartStateFlags::PRESSED),
        "đang kéo phải set PRESSED để ra màu accent"
    );

    height.handle_event(&InputEvent::PointerUp {
        position: Point { x: 10.0, y: 25.0 },
        button: PointerButton::Primary,
        target: Some(NodeId(99)),
    });
    let part = resize_grip_part(NodeId(101), ResizeHandles::height_only(&height), &tokens);
    assert!(
        !part.state.flags.contains(PartStateFlags::PRESSED),
        "thả ra phải bỏ PRESSED"
    );
}

#[test]
fn counter_text_is_right_aligned_inside_its_rect() {
    let tokens = GeistTokens::geist_dark();
    let mut area =
        TextArea::multiline(NodeId(120), "", PlatformProfile::WindowsLinux).with_max_length(80);
    area.set_focused(true);
    let typed: String = "x".repeat(62);
    area.handle_event(&InputEvent::ImeCommit(typed), Timestamp(1));
    assert_eq!(area.length(), 62);

    let rect = Rect {
        x: 100.0,
        y: 200.0,
        width: 120.0,
        height: 16.0,
    };
    let mut tree = UnstyledTree::new(NodeId(1), "counter");
    tree.begin_frame(taffy::Style::default(), None);
    tree.add_overlay(
        uicraft_components::validation::counter_part(
            &area,
            NodeId(121),
            &tokens,
            taffy::Style::default(),
        )
        .expect("có maxlength nên phải có counter"),
        rect,
    );
    tree.compute_layout(Size {
        width: 640.0,
        height: 480.0,
    });
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 640.0,
            height: 480.0,
        },
        &mut scene,
    );
    tree.paint(&mut cx, None);

    let (text, align, text_rect) = scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            DrawCmd::DrawText {
                text, align, rect, ..
            } if text.contains('/') => Some((text.clone(), *align, *rect)),
            _ => None,
        })
        .expect("phải có DrawText cho counter");
    assert_eq!(text, "62/80");
    assert_eq!(
        align,
        TextAlign::Right,
        "counter phải căn phải, nếu không sẽ lệch vào trong"
    );
    assert!((text_rect.x + text_rect.width - (rect.x + rect.width)).abs() < 0.5);
}
