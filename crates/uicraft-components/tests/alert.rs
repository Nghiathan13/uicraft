use uicraft::prelude::*;
use uicraft_components::{
    alert::{AlertPriority, alert_part, alert_part_with_priority},
    tokens::GeistTokens,
};

#[test]
fn alerts_expose_the_correct_announcement_priority_without_a_hit_target() {
    let tokens = GeistTokens::default();
    let [notice, saved, error] = [1, 2, 3].map(NodeId);
    let mut tree = UnstyledTree::default();
    for (index, part) in [
        alert_part_with_priority(
            notice,
            "Settings are local to this device.",
            AlertPriority::Static,
            Default::default(),
            &tokens,
        ),
        alert_part(saved, "Settings saved.", Default::default(), &tokens),
        alert_part_with_priority(
            error,
            "Connection lost. Changes are unsaved.",
            AlertPriority::Assertive,
            Default::default(),
            &tokens,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        tree.add_overlay(
            part,
            Rect {
                x: 0.0,
                y: 32.0 * index as f64,
                width: 280.0,
                height: 32.0,
            },
        );
    }
    tree.compute_layout(Size {
        width: 280.0,
        height: 96.0,
    });
    let semantics = tree.semantics_tree();
    assert!(audit_semantics_tree(&semantics).is_empty());
    for (id, role, live) in [
        (notice, Role::Label, LiveRegion::Off),
        (saved, Role::Status, LiveRegion::Polite),
        (error, Role::Alert, LiveRegion::Assertive),
    ] {
        let node = semantics.find(id).unwrap();
        assert_eq!(node.role, role);
        assert_eq!(node.live, live);
        assert_eq!(node.live_atomic, live != LiveRegion::Off);
        assert!(!node.focusable);
        assert_eq!(
            tree.hit_test(Point {
                x: 2.0,
                y: node.bounds.y + 2.0
            }),
            None
        );
    }
}
