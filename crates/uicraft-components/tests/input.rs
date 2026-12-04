use uicraft::prelude::*;
use uicraft_components::{
    input::{input_part, input_style},
    tokens::GeistTokens,
};

#[test]
fn geist_inputs_keep_the_border_neutral_when_the_focus_ring_is_visible() {
    for source in [
        include_str!("../themes/geist_dark.toml"),
        include_str!("../themes/geist_light.toml"),
    ] {
        let tokens = GeistTokens::from_sheet(&StyleSheet::from_toml(source).unwrap());
        let style = input_style(&tokens);
        for flags in [PartStateFlags::FOCUSED, PartStateFlags::FOCUS_VISIBLE] {
            let focused = PartState::new().with_flag(flags, true);
            let outline = style.resolve(&focused);
            assert_eq!(outline.border_color, Some(tokens.border));
            assert_eq!(outline.focus_ring_color, Some(tokens.ring));
            assert_eq!(outline.focus_ring_width, Some(2.0));

            let hovered = style.resolve(&focused.with_flag(PartStateFlags::HOVER, true));
            assert_eq!(hovered.border_color, Some(tokens.border));
            let invalid = style.resolve(&focused.with_flag(PartStateFlags::INVALID, true));
            assert_eq!(invalid.border_color, Some(tokens.danger));
        }
    }
}

#[test]
fn input_publishes_placeholder_and_validation_status_independently_of_its_name() {
    let id = NodeId(1);
    let input = TextInput::single_line(id, "", PlatformProfile::WindowsLinux);
    let tokens = GeistTokens::default();
    let mut tree = UnstyledTree::default();
    tree.add_overlay(
        input_part(
            &input,
            "Project name",
            "Enter a project name",
            true,
            taffy::Style::default(),
            &tokens,
        ),
        Rect {
            width: 200.0,
            height: 32.0,
            ..Rect::default()
        },
    );
    tree.compute_layout(Size {
        width: 250.0,
        height: 100.0,
    });

    let semantics = tree.semantics_tree();
    let node = semantics.find(id).unwrap();
    assert_eq!(node.role, Role::TextInput);
    assert_eq!(node.label, "Project name");
    assert_eq!(node.placeholder.as_deref(), Some("Enter a project name"));
    assert_eq!(node.text_value.as_deref(), Some(""));
    assert_eq!(node.invalid, Some(InvalidState::True));
    assert!(audit_semantics_tree(&semantics).is_empty());
}

#[test]
fn input_recipe_flags_invalid_when_length_validation_fails() {
    let tokens = GeistTokens::geist_dark();
    let layout = taffy::Style::default();
    let mut input =
        TextInput::single_line(NodeId(91), "", PlatformProfile::WindowsLinux).with_max_length(2);
    input.set_focused(true);
    input.handle_event(&InputEvent::ImeCommit("abcdef".into()), Timestamp(1));
    assert_eq!(input.text(), "ab");

    let part = input_part(&input, "Name", "", false, layout.clone(), &tokens);
    assert_eq!(part.semantics.as_ref().unwrap().invalid, None);

    input.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(91),
            action: SemanticAction::SetText("abcdef".into()),
        },
        Timestamp(2),
    );
    input.handle_event(
        &InputEvent::KeyDown {
            key: Key::Backspace,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        Timestamp(3),
    );
    assert_eq!(input.validation_state(), ValidationState::TooLong);
    // Lỗi chỉ được công bố sau `validate()` (xem test required bên dưới).
    input.validate();

    let part = input_part(&input, "Name", "", false, layout, &tokens);
    assert_eq!(
        part.semantics.as_ref().unwrap().invalid,
        Some(InvalidState::True)
    );
    assert!(part.state.flags.contains(PartStateFlags::INVALID));
}

#[test]
fn input_recipe_only_publishes_required_error_after_validate() {
    let tokens = GeistTokens::geist_dark();
    let layout = taffy::Style::default();
    let mut input =
        TextInput::single_line(NodeId(93), "", PlatformProfile::WindowsLinux).with_required(true);

    let part = input_part(&input, "Name", "", false, layout.clone(), &tokens);
    assert!(part.semantics.as_ref().unwrap().required);
    assert_eq!(part.semantics.as_ref().unwrap().invalid, None);

    input.validate();
    let part = input_part(&input, "Name", "", false, layout, &tokens);
    assert_eq!(
        part.semantics.as_ref().unwrap().invalid,
        Some(InvalidState::True)
    );
    assert!(part.state.flags.contains(PartStateFlags::INVALID));
}
