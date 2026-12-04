//! Kiểm thử tích hợp 5 primitives mới của Mục C (`Field`, `SegmentedControl`, `Avatar`, `Separator`, `Timeline`)
//! đảm bảo 100% Auto-Semantics với 0 vi phạm WAI-ARIA 1.2 (`audit_semantics_tree()`).

use uicraft_behaviors::{
    Effect, InputEvent, InvalidState, Key, LiveRegion, Modifiers, NodeId, Orientation,
    PlatformProfile, Point, PointerButton, Rect, Role, SemanticAction, SemanticsNode,
    SemanticsTree, audit_semantics_tree,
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
fn field_keeps_control_state_and_only_references_mounted_messages() {
    let [group, label, control, helper, error, original_hint] = [
        NodeId(10),
        NodeId(11),
        NodeId(12),
        NodeId(13),
        NodeId(14),
        NodeId(15),
    ];
    let mut field = Field::new(group, label, control, "Email")
        .with_description(helper, "Enter a work email")
        .with_error_slot(error);
    field.set_error(Some("Enter a valid email"));
    field.mark_submitted();
    let child = SemanticsNode::new(control, Role::TextInput, "")
        .with_disabled(true)
        .with_required(true)
        .with_read_only(true)
        .with_described_by([original_hint]);
    let decorated = field.decorate_control_with_messages(child.clone(), [error, error]);
    assert!(decorated.disabled && decorated.required && decorated.read_only);
    assert_eq!(decorated.invalid, Some(InvalidState::True));
    assert_eq!(decorated.described_by, [original_hint, error]);
    assert_eq!(decorated.error_message, Some(error));
    let error_node = field.error_semantics(Rect::default()).unwrap();
    assert_eq!(error_node.live, LiveRegion::Assertive);
    assert!(error_node.live_atomic);

    let mut tree = SemanticsTree::new(group);
    tree.push(SemanticsNode::new(group, Role::Group, "").with_children([
        label,
        control,
        original_hint,
        error,
    ]));
    tree.push(field.label_semantics(Rect::default()));
    tree.push(SemanticsNode::new(
        original_hint,
        Role::Label,
        "Work contact",
    ));
    tree.push(error_node);
    tree.push(decorated);
    assert!(audit_semantics_tree(&tree).is_empty());

    field.set_error(None::<String>);
    let corrected = field.decorate_control_with_messages(child, [helper, error]);
    assert_eq!(corrected.invalid, None);
    assert_eq!(corrected.described_by, [original_hint, helper]);
    assert_eq!(corrected.error_message, None);
    assert!(field.error_semantics(Rect::default()).is_none());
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
    assert_eq!(seg.focused(), None);
    let key = |key| InputEvent::KeyDown {
        key,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    assert!(seg.handle_event(&key(Key::ArrowRight)).is_empty());
    seg.handle_event(&key(Key::Tab));
    assert_eq!(seg.focused(), Some(NodeId(21)));

    // ArrowRight skips disabled NodeId(22) -> selects NodeId(23) ("dark")
    let eff = seg.handle_event(&key(Key::ArrowRight));
    assert!(eff.contains(&Effect::SetFocus(NodeId(23))));
    assert_eq!(seg.selected_value(), Some("dark"));

    let down = InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(24)),
    };
    let up = |id| InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(id),
    };
    seg.handle_event(&down);
    assert_eq!(seg.selected_value(), Some("dark"));
    assert!(seg.is_pressed(NodeId(24)));
    seg.handle_event(&up(NodeId(21)));
    assert_eq!(seg.selected_value(), Some("dark"));
    seg.handle_event(&down);
    seg.handle_event(&up(NodeId(24)));
    assert_eq!(seg.selected_value(), Some("system"));

    seg.handle_event(&InputEvent::SemanticAction {
        target: NodeId(21),
        action: SemanticAction::Focus,
    });
    assert_eq!(seg.focused(), Some(NodeId(21)));
    assert_eq!(seg.selected_value(), Some("system"));
    seg.handle_event(&key(Key::Space));
    assert_eq!(seg.selected_value(), Some("system"));
    seg.handle_event(&InputEvent::KeyUp { key: Key::Space });
    assert_eq!(seg.selected_value(), Some("light"));
    seg.handle_event(&key(Key::End));
    assert_eq!(seg.selected_value(), Some("system"));
    seg.handle_event(&key(Key::Home));
    assert_eq!(seg.selected_value(), Some("light"));
    seg.set_focused(Some(NodeId(23)));
    seg.handle_event(&key(Key::Enter));
    assert_eq!(seg.selected_value(), Some("dark"));

    let mut tree = SemanticsTree::new(NodeId(0));
    tree.focused = seg.focused();
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Settings").with_children([NodeId(20)]));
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

    let pointer = |target, down| {
        if down {
            InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(target),
            }
        } else {
            InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(target),
            }
        }
    };
    let activates = |event| {
        matches!(
            event,
            Effect::Activated(NodeId(41) | NodeId(42) | NodeId(43))
        )
    };
    assert!(
        !timeline
            .handle_event(&pointer(NodeId(41), true))
            .into_iter()
            .any(activates)
    );
    assert!(
        !timeline
            .handle_event(&pointer(NodeId(42), false))
            .into_iter()
            .any(activates)
    );
    timeline.handle_event(&pointer(NodeId(41), true));
    assert!(
        timeline
            .handle_event(&pointer(NodeId(41), false))
            .contains(&Effect::Activated(NodeId(41)))
    );
    let focus = timeline.handle_event(&InputEvent::SemanticAction {
        target: NodeId(43),
        action: SemanticAction::Focus,
    });
    assert!(!focus.into_iter().any(activates));
    assert_eq!(timeline.focused(), Some(NodeId(43)));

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
    let list = tree.find(NodeId(40)).unwrap();
    assert_eq!(list.role, Role::List);
    assert_eq!(list.children, [NodeId(41), NodeId(42), NodeId(43)]);
    let build = tree.find(NodeId(41)).unwrap();
    assert_eq!(build.role, Role::ListItem);
    assert_eq!(build.label, "Build workspace, Completed, 19:00");
    assert_eq!(build.pos_in_set, Some(1));
    assert_eq!(build.set_size, Some(3));
    assert!(audit_semantics_tree(&tree).is_empty());
}
