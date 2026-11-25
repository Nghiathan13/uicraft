//! Kiểm thử tích hợp 5 primitives mới của Mục C (`Field`, `SegmentedControl`, `Avatar`, `Separator`, `Timeline`)
//! đảm bảo 100% Auto-Semantics với 0 vi phạm WAI-ARIA 1.2 (`audit_semantics_tree()`).

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, Orientation, PlatformProfile, Point, PointerButton,
    Rect, Role, SemanticAction, SemanticsNode, SemanticsTree, audit_semantics_tree,
};
use uicraft_primitives::{
    Avatar, AvatarStatus, Field, SegmentItem, SegmentedControl, Separator, TextInput, Timeline,
    TimelineItem, TimelineStatus,
};

#[test]
fn field_wires_aria_relationships_and_live_error_after_blur() {
    let mut field = Field::new(NodeId(10), NodeId(11), NodeId(12), "Email")
        .with_description(NodeId(13), "We will never share your email.")
        .with_error_slot(NodeId(14))
        .with_required(true);
    let input = TextInput::single_line(NodeId(12), "bad", PlatformProfile::WindowsLinux);

    let _ = field.set_error(Some("Invalid email address"));
    // Hidden until blurred or submitted
    assert!(!field.is_invalid());

    let _ = field.mark_blurred();
    assert!(field.is_invalid());
    assert_eq!(field.visible_error(), Some("Invalid email address"));

    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Form").with_children([NodeId(10)]));
    for n in field.semantics_nodes(
        Rect::default(),
        Rect::default(),
        Some(Rect::default()),
        Some(Rect::default()),
    ) {
        tree.push(n);
    }
    let ctrl = field.decorate_control(input.semantics_node("Email", Rect::default()));
    assert_eq!(ctrl.labelled_by, vec![NodeId(11)]);
    assert_eq!(ctrl.described_by, vec![NodeId(13), NodeId(14)]);
    assert_eq!(ctrl.error_message, Some(NodeId(14)));
    assert!(ctrl.required);
    tree.push(ctrl);

    assert!(audit_semantics_tree(&tree).is_empty());
}

#[test]
fn segmented_control_navigates_skips_disabled_and_passes_aria_audit() {
    let mut seg = SegmentedControl::new(
        NodeId(20),
        [
            SegmentItem::new(NodeId(21), "light", "Light"),
            SegmentItem::new(NodeId(22), "disabled", "Disabled").with_disabled(true),
            SegmentItem::new(NodeId(23), "dark", "Dark"),
            SegmentItem::new(NodeId(24), "system", "System"),
        ],
        Some(NodeId(21)),
    );
    assert_eq!(seg.selected_value(), Some("light"));

    // ArrowRight skips disabled NodeId(22) -> selects NodeId(23) ("dark")
    let eff = seg.handle_event(&InputEvent::KeyDown {
        key: Key::ArrowRight,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    assert!(eff.contains(&Effect::SetFocus(NodeId(23))));
    assert_eq!(seg.selected_value(), Some("dark"));

    // Pointer click selects "system"
    let _ = seg.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(24)),
    });
    assert_eq!(seg.selected_value(), Some("system"));

    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Toolbar").with_children([NodeId(20)]));
    for n in seg.semantics_nodes("Theme", Rect::default(), |_| Rect::default()) {
        tree.push(n);
    }
    assert!(audit_semantics_tree(&tree).is_empty());
}

#[test]
fn avatar_separator_and_timeline_contracts_and_aria_audit() {
    let mut avatar = Avatar::new(NodeId(30), "Thân Minh Nghĩa", Some("https://img/a.png"));
    assert_eq!(avatar.status(), AvatarStatus::Loading);
    assert_eq!(avatar.initials(), "TN");
    let _ = avatar.mark_error();
    assert_eq!(avatar.status(), AvatarStatus::Fallback);
    assert!(!avatar.shows_image());
    let _ = avatar.mark_loaded();
    assert!(avatar.shows_image());

    let deco_sep = Separator::horizontal(NodeId(31)).with_decorative(true);
    assert!(
        deco_sep
            .semantics_node("Divider", Rect::default())
            .is_none()
    );
    let sem_sep = Separator::vertical(NodeId(32));
    assert_eq!(sem_sep.orientation(), Orientation::Vertical);
    let sep_node = sem_sep
        .semantics_node("Section divider", Rect::default())
        .expect("non-decorative separator emits node");

    let mut timeline = Timeline::new(
        NodeId(40),
        [
            TimelineItem::new(NodeId(41), "Build workspace", TimelineStatus::Completed)
                .with_timestamp("19:00"),
            TimelineItem::new(NodeId(42), "Run CI matrix", TimelineStatus::Active),
        ],
    );
    timeline.push(TimelineItem::new(
        NodeId(43),
        "Publish release",
        TimelineStatus::Pending,
    ));

    let eff = timeline.handle_event(&InputEvent::SemanticAction {
        target: NodeId(42),
        action: SemanticAction::Click,
    });
    assert!(eff.contains(&Effect::Activated(NodeId(42))));
    assert_eq!(timeline.focused(), Some(NodeId(42)));

    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(
        SemanticsNode::new(NodeId(0), Role::Window, "Activity").with_children([
            NodeId(30),
            NodeId(32),
            NodeId(40),
        ]),
    );
    tree.push(avatar.semantics_node(Rect::default()));
    tree.push(sep_node);
    for n in timeline.semantics_nodes("Deployment log", Rect::default(), |_| Rect::default()) {
        tree.push(n);
    }
    assert!(audit_semantics_tree(&tree).is_empty());
}
