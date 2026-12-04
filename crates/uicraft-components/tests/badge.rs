use uicraft::prelude::*;
use uicraft_components::{
    badge::{badge_part, badge_size},
    tokens::GeistTokens,
};

#[test]
fn badge_pill_fits_its_text_and_meets_normal_text_contrast_in_both_themes() {
    let id = NodeId(1);
    let label = "Release candidate";
    let mut engine = TextEngine::new();
    for theme in [
        include_str!("../themes/geist_light.toml"),
        include_str!("../themes/geist_dark.toml"),
    ] {
        let sheet = StyleSheet::from_toml(theme).unwrap();
        let tokens = GeistTokens::from_sheet(&sheet);
        let short = badge_size("Beta", &tokens, &mut engine, 1.25);
        let long = badge_size(label, &tokens, &mut engine, 1.25);
        assert!(long.width > short.width);
        assert_eq!(short.height, 24.0);
        assert_eq!(long.height, short.height);

        let bounds = Rect {
            width: long.width,
            height: long.height,
            ..Rect::default()
        };
        let viewport = Size {
            width: bounds.width,
            height: bounds.height,
        };
        let mut tree = UnstyledTree::default();
        tree.add_overlay(badge_part(id, label, Default::default(), &tokens), bounds);
        tree.compute_layout(viewport);
        assert_eq!(tree.hit_test(Point { x: 8.0, y: 8.0 }), None);

        let semantics = tree.semantics_tree();
        let node = semantics.find(id).unwrap();
        assert_eq!(node.role, Role::Label);
        assert_eq!(node.label, label);
        assert_eq!(node.live, LiveRegion::Off);
        assert_eq!(semantics.focused, None);
        assert!(audit_semantics_tree(&semantics).is_empty());

        let mut scene = Scene::new();
        tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
        let background = scene.commands().iter().find_map(|cmd| match cmd {
            DrawCmd::FillRoundedRect { rect, color, .. } if *rect == bounds => Some(*color),
            _ => None,
        });
        let text = scene.commands().iter().find_map(|cmd| match cmd {
            DrawCmd::DrawText {
                rect,
                style,
                text,
                align,
            } if *rect == bounds && text.as_ref() == label => Some((*style, *align)),
            _ => None,
        });
        let (style, align) = text.unwrap();
        let (r, g, b) = style.rgb;
        assert!(contrast_ratio(Color::from_rgb8(r, g, b), background.unwrap()) >= 4.5);
        let measured = engine.measure_text_aligned(label, style, align, None, 1.25);
        assert!(bounds.width >= f64::from(measured.width + 2.0 * tokens.pad_x));
    }
}
