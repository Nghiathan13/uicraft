use uicraft::prelude::*;
use uicraft_components::{switch::switch_part, tokens::GeistTokens};

#[test]
fn disabled_switch_exposes_binary_state_without_interactive_visuals() {
    let id = NodeId(1);
    let tokens = GeistTokens::default();
    let switch = Switch::new(id, true).with_disabled(true);
    let mut tree = UnstyledTree::default();
    let bounds = Rect {
        width: 180.0,
        height: 32.0,
        ..Rect::default()
    };
    tree.add_overlay(
        switch_part(
            &switch,
            "Notifications",
            tokens.control_layout(180.0),
            &tokens,
        ),
        bounds,
    );
    let viewport = Size {
        width: 200.0,
        height: 100.0,
    };
    tree.compute_layout(viewport);
    assert_eq!(tree.cursor_for(Some(id)), CursorIcon::NotAllowed);
    let semantics = tree.semantics_tree();
    let node = semantics.find(id).unwrap();
    assert_eq!(node.role, Role::Switch);
    assert_eq!(node.label, "Notifications");
    assert_eq!(node.checked, Some(CheckedState::Checked));
    assert!(node.disabled);
    assert!(audit_semantics_tree(&semantics).is_empty());

    let mut scene = Scene::new();
    tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(id));
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *rect == bounds && *color == tokens.surface_disabled)
    }));
}
