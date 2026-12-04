use uicraft::prelude::*;
use uicraft_components::{
    button::icon_only_button_part,
    tokens::{GeistTokens, LUCIDE_SUN_SVG},
};

#[test]
fn neutral_states_use_distinct_fills_and_keep_the_base_border() {
    use PartStateFlags as State;
    use uicraft_components::{
        button::button_style,
        calendar::{calendar_nav_button_style, calendar_period_style},
        combobox::combobox_input_style,
        date_picker::date_picker_trigger_style,
        date_range_picker::date_range_trigger_style,
        dropdown::dropdown_trigger_style,
        select::{select_option_style, select_trigger_style},
        switch::switch_style,
    };

    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    for tokens in [
        GeistTokens::from_sheet(&light),
        GeistTokens::from_sheet(&dark),
        GeistTokens::geist_dark(),
    ] {
        let fills = [
            tokens.surface_hover,
            tokens.surface_pressed,
            tokens.surface_active,
        ];
        assert_ne!(fills[0], fills[1]);
        assert_ne!(fills[1], fills[2]);
        assert_ne!(fills[0], fills[2]);
        assert!(!fills.contains(&tokens.border));
        for (name, style, active) in [
            ("button", button_style(&tokens), State::OPEN),
            ("calendar", calendar_nav_button_style(&tokens), State::OPEN),
            (
                "date picker",
                date_picker_trigger_style(&tokens),
                State::OPEN,
            ),
            (
                "date range picker",
                date_range_trigger_style(&tokens),
                State::OPEN,
            ),
            ("dropdown", dropdown_trigger_style(&tokens), State::OPEN),
            ("select", select_trigger_style(&tokens), State::OPEN),
            ("switch", switch_style(&tokens), State::CHECKED),
        ] {
            let base = style.resolve(&PartState::new());
            for (flags, fill) in [
                (State::HOVER, tokens.surface_hover),
                (State::HOVER | State::PRESSED, tokens.surface_pressed),
                (active, tokens.surface_active),
                (active | State::HOVER, tokens.surface_active),
                (
                    active | State::PRESSED | State::FOCUS_VISIBLE,
                    tokens.surface_pressed,
                ),
            ] {
                let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                assert_eq!(
                    resolved.background,
                    Some(Background::Solid(fill)),
                    "{name} {flags:?}"
                );
                assert_eq!(resolved.border_color, base.border_color, "{name} {flags:?}");
                assert_eq!(resolved.border_width, base.border_width, "{name} {flags:?}");
                if flags.contains(State::FOCUS_VISIBLE) {
                    assert_eq!(resolved.focus_ring_width, Some(2.0), "{name}");
                }
            }
        }
        let combobox = combobox_input_style(&tokens);
        let base = combobox.resolve(&PartState::new());
        let open =
            combobox.resolve(&PartState::new().with_flag(State::OPEN | State::FOCUSED, true));
        assert_eq!(
            open.background,
            Some(Background::Solid(tokens.surface_active))
        );
        assert_eq!(open.border_color, base.border_color);
        assert_eq!(open.focus_ring_width, Some(2.0));

        for style in [select_option_style(&tokens), calendar_period_style(&tokens)] {
            let base = style.resolve(&PartState::new());
            for (flags, fill) in [
                (State::SELECTED | State::HOVER, tokens.surface_active),
                (
                    State::SELECTED | State::HOVER | State::PRESSED,
                    tokens.surface_pressed,
                ),
            ] {
                let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                assert_eq!(resolved.background, Some(Background::Solid(fill)));
                assert_eq!(resolved.border_color, base.border_color);
                assert_eq!(resolved.font_bold, base.font_bold);
            }
        }
    }
}

#[test]
fn icon_only_button_has_a_name_without_painting_label_text() {
    let id = NodeId(1);
    let button = Button::new(id);
    let tokens = GeistTokens::default();
    let mut tree = UnstyledTree::default();
    tree.add_overlay(
        icon_only_button_part(
            &button,
            "Switch to light theme",
            LUCIDE_SUN_SVG,
            tokens.icon_control_layout(),
            &tokens,
        ),
        Rect {
            width: 32.0,
            height: 32.0,
            ..Rect::default()
        },
    );
    let viewport = Size {
        width: 100.0,
        height: 100.0,
    };
    tree.compute_layout(viewport);
    let semantics = tree.semantics_tree();
    let node = semantics.find(id).unwrap();
    assert_eq!(node.role, Role::Button);
    assert_eq!(node.label, "Switch to light theme");
    assert!(audit_semantics_tree(&semantics).is_empty());

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(
        scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
    );
    assert!(
        !scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { .. }))
    );
}
