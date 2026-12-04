use uicraft::prelude::*;
use uicraft_components::{
    button::button_part,
    tokens::GeistTokens,
    tooltip::{
        measure_tooltip_size, measure_tooltip_size_for_viewport, mount_tooltip, tooltip_style,
    },
};

const ID_TRIGGER: NodeId = NodeId(10);
const ID_TOOLTIP: NodeId = NodeId(11);

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn tooltip_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_override() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let style = tooltip_style(&tokens);
        let resolved = style.resolve(&PartState::new());
        let Some(Background::Solid(bg)) = resolved.background else {
            panic!("{theme} tooltip must have a solid background");
        };
        let fg = color_from_rgb(resolved.text_color.expect("tooltip text color"));
        assert!(
            meets_wcag(fg, bg, WcagLevel::AaNormal),
            "{theme} tooltip text vs surface ({:.2}:1)",
            contrast_ratio(fg, bg)
        );
        assert_eq!(resolved.border_color, Some(tokens.border_strong));
        assert_eq!(resolved.border_width, Some(1.0));
    }

    // Theme override `[parts.tooltip]` overrides the fallback cleanly.
    let overridden_sheet = StyleSheet::from_toml(
        r##"
        [parts.tooltip.base]
        bg = "#111111"
        border_width = 1
        border_color = "#737373"
        text_color = "#fafafa"
        font_size = 13
        "##,
    )
    .unwrap();
    let overridden_tokens = GeistTokens::from_sheet(&overridden_sheet);
    let resolved = tooltip_style(&overridden_tokens).resolve(&PartState::new());
    assert_eq!(
        resolved.background,
        Some(Background::Solid(Color::from_rgb8(0x11, 0x11, 0x11)))
    );
    assert_eq!(resolved.text_color, Some((0xfa, 0xfa, 0xfa)));
    assert_eq!(resolved.font_size, Some(13.0));
}

#[test]
fn tooltip_auto_flips_clamps_mounts_hoverable_and_audits_clean_open_and_closed() {
    let tokens = GeistTokens::default();
    let trigger_label = "Bold";
    let tip_text = "Toggle bold (Ctrl+B)";
    let mut engine = TextEngine::new();
    let tip_size = measure_tooltip_size(tip_text, &tokens, &mut engine, 1.0);

    let button = Button::new(ID_TRIGGER);
    let mut tooltip = Tooltip::new(ID_TRIGGER, ID_TOOLTIP, TimerId(1), 300, 120);

    let viewport = Size {
        width: 900.0,
        height: 600.0,
    };
    let anchor = Rect {
        x: 200.0,
        y: 180.0,
        width: 72.0,
        height: f64::from(tokens.ctrl_height),
    };

    let mount_scene = |tooltip: &Tooltip, anc: Rect, vp: Size, tip_sz: Size| {
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), None);
        let trig_part = button_part(
            &button,
            trigger_label,
            tokens.control_layout(anc.width as f32),
            &tokens,
        )
        .z_index(1)
        .semantics(tooltip.attach_described_by(button.semantics_node(trigger_label, anc)));
        tree.add_overlay(trig_part, anc);
        mount_tooltip(
            &mut tree, tooltip, ID_TOOLTIP, tip_text, anc, tip_sz, vp, &tokens,
        );
        tree.compute_layout(vp);
        let semantics = tree.semantics_tree();
        let violations = audit_semantics_tree(&semantics);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        (tree, semantics)
    };

    // 1. Closed state: no Tooltip node mounted, trigger has empty described_by.
    let (closed_tree, closed_sem) = mount_scene(&tooltip, anchor, viewport, tip_size);
    let closed_trig = closed_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(closed_trig.role, Role::Button);
    assert!(closed_trig.described_by.is_empty());
    assert!(closed_tree.bounds_of(ID_TOOLTIP).is_none());
    assert!(closed_sem.find(ID_TOOLTIP).is_none());

    // 2. Open state: preferred PopupSide::Top mounts Role::Tooltip above trigger & wires described_by.
    tooltip.set_trigger_focused(true, Timestamp(0), None);
    let (mut open_tree, open_sem) = mount_scene(&tooltip, anchor, viewport, tip_size);
    let open_trig = open_sem.find(ID_TRIGGER).unwrap();
    assert_eq!(open_trig.described_by, [ID_TOOLTIP]);

    let tip_node = open_sem.find(ID_TOOLTIP).unwrap();
    assert_eq!(tip_node.role, Role::Tooltip);
    assert_eq!(tip_node.label, tip_text);
    assert_eq!(tip_node.bounds.width, tip_size.width);
    assert_eq!(tip_node.bounds.height, tip_size.height);
    assert!(tip_node.bounds.y + tip_node.bounds.height < anchor.y);

    // Interactive hover target + Default cursor (WCAG 1.4.13 Hoverable) without taking focus.
    let tip_center = Point {
        x: tip_node.bounds.x + tip_node.bounds.width * 0.5,
        y: tip_node.bounds.y + tip_node.bounds.height * 0.5,
    };
    assert_eq!(open_tree.hit_test(tip_center), Some(ID_TOOLTIP));
    assert_eq!(open_tree.cursor_for(Some(ID_TOOLTIP)), CursorIcon::Default);

    // Paint check: solid background, 1px border, text drawn inside tooltip bounds.
    let mut scene = Scene::new();
    open_tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == tip_node.bounds && *color == tokens.surface_elevated)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { rect, width, .. }
            if *rect == tip_node.bounds && *width == 1.0)
    }));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { rect, text, .. }
            if rect.x == tip_node.bounds.x + f64::from(tokens.pad_x)
                && rect.width == tip_node.bounds.width - 2.0 * f64::from(tokens.pad_x)
                && text.as_ref() == tip_text)
    }));

    // 3. Auto-flip to Bottom when anchor is near top edge, and clamp horizontally near right edge.
    let top_edge_anchor = Rect {
        x: viewport.width - 40.0,
        y: 8.0,
        width: 32.0,
        height: f64::from(tokens.ctrl_height),
    };
    let pos = tooltip.compute_popup_rect(top_edge_anchor, tip_size, viewport);
    assert_eq!(pos.side, PopupSide::Bottom);
    assert!(pos.rect.y > top_edge_anchor.y + top_edge_anchor.height);
    assert!(pos.rect.x >= 12.0);
    assert!(pos.rect.x + pos.rect.width <= viewport.width - 12.0);
}

#[test]
fn tooltip_wraps_to_available_window_width_without_losing_text() {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 96.0,
        height: 180.0,
    };
    let anchor = Rect {
        x: 20.0,
        y: 70.0,
        width: 32.0,
        height: 32.0,
    };
    let text = "Toggle bold (Ctrl+B)";
    let mut tooltip = Tooltip::new(ID_TRIGGER, ID_TOOLTIP, TimerId(1), 300, 120);
    tooltip.set_trigger_focused(true, Timestamp(0), None);
    let mut engine = TextEngine::new();
    for scale in [1.0, 1.25, 2.0] {
        let size = measure_tooltip_size_for_viewport(
            &tooltip,
            text,
            &tokens,
            &mut engine,
            scale,
            viewport,
        );
        assert_eq!(size.width, 72.0);
        assert!(size.height > measure_tooltip_size(text, &tokens, &mut engine, scale).height);
        let mut tree = UnstyledTree::default();
        tree.add_overlay(
            PartSpec::new(ID_TRIGGER).semantics(tooltip.attach_described_by(SemanticsNode::new(
                ID_TRIGGER,
                Role::Button,
                "Bold",
            ))),
            anchor,
        );
        mount_tooltip(
            &mut tree, &tooltip, ID_TOOLTIP, text, anchor, size, viewport, &tokens,
        );
        tree.compute_layout(viewport);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
        let body = tree.bounds_of(ID_TOOLTIP).unwrap();
        assert!(body.x >= 12.0 && body.x + body.width <= viewport.width - 12.0);
        assert!(body.y >= 12.0 && body.y + body.height <= viewport.height - 12.0);
        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        let (rect, style, align) = scene
            .commands()
            .iter()
            .find_map(|command| match command {
                DrawCmd::DrawText {
                    rect,
                    text: label,
                    style,
                    align,
                } if label.as_ref() == text => Some((*rect, *style, *align)),
                _ => None,
            })
            .unwrap();
        let lines = engine.line_metrics(rect, text, style, align, scale);
        assert!(lines.len() > 1);
        let last = lines.last().unwrap();
        assert_eq!(last.byte_range.end, text.len());
        assert!(f64::from(last.top + last.height) <= rect.height + 1.0 / f64::from(scale));
    }
}

#[test]
fn measure_tooltip_size_never_clips_across_fractional_scales() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let resolved = tooltip_style(&tokens).resolve(&PartState::new());
    let text_style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..TextStyle::default()
    };
    let align = resolved.text_align.unwrap_or(TextAlign::Center);

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let short = measure_tooltip_size("Save", &tokens, &mut engine, scale);
        let long_text = "Toggle bold formatting (Ctrl+B)";
        let long = measure_tooltip_size(long_text, &tokens, &mut engine, scale);
        assert!(long.width > short.width);

        for (label, size) in [("Save", short), (long_text, long)] {
            let measured = engine.measure_text_aligned(label, text_style, align, None, scale);
            assert!(
                size.width >= f64::from(measured.width) + 2.0 * f64::from(tokens.pad_x) - 0.01,
                "scale={scale} label={label}: width {} < measured {} + pad",
                size.width,
                measured.width
            );
            assert!(
                size.height >= f64::from(measured.height) + f64::from(tokens.pad_y) - 0.01,
                "scale={scale} label={label}: height {} < measured {} + pad",
                size.height,
                measured.height
            );
        }
    }
}
