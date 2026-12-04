//! An ordered list of events with optional, host-routed milestone actions.
//!
//! Spec: Vercel UI SDK `Timeline`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior, Rect,
    Role, RovingFocus, RovingFocusOptions, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineStatus {
    Completed,
    Active,
    Pending,
    Error,
}

impl TimelineStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Completed => "Completed",
            Self::Active => "In progress",
            Self::Pending => "Pending",
            Self::Error => "Failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineItem {
    pub id: NodeId,
    pub title: String,
    pub timestamp: Option<String>,
    pub status: TimelineStatus,
}

impl TimelineItem {
    pub fn new(id: NodeId, title: impl Into<String>, status: TimelineStatus) -> Self {
        Self {
            id,
            title: title.into(),
            timestamp: None,
            status,
        }
    }

    pub fn with_timestamp(mut self, ts: impl Into<String>) -> Self {
        self.timestamp = Some(ts.into());
        self
    }

    /// A single, independently presented event. A Timeline promotes it to a list item.
    pub fn semantics_node(&self, bounds: Rect) -> SemanticsNode {
        let status = self.status.label();
        let text = match &self.timestamp {
            Some(timestamp) => format!("{}, {status}, {timestamp}", self.title),
            None => format!("{}, {status}", self.title),
        };
        SemanticsNode::new(self.id, Role::Label, text).with_bounds(bounds)
    }
}

pub struct Timeline {
    root_id: NodeId,
    items: Vec<TimelineItem>,
    roving: RovingFocus,
    press: PressBehavior,
}

impl Timeline {
    pub fn new(root_id: NodeId, items: impl IntoIterator<Item = TimelineItem>) -> Self {
        let items: Vec<TimelineItem> = items.into_iter().collect();
        let focus_items = items.iter().map(|it| FocusItem::enabled(it.id)).collect();
        let roving = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation: Orientation::Vertical,
                loop_navigation: false,
            },
        );
        Self {
            root_id,
            items,
            roving,
            press: PressBehavior::new(),
        }
    }

    pub fn root_id(&self) -> NodeId {
        self.root_id
    }

    pub fn items(&self) -> &[TimelineItem] {
        &self.items
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.roving.focused()
    }

    pub fn push(&mut self, item: TimelineItem) {
        let prev = self.roving.focused();
        self.items.push(item);
        let focus_items = self
            .items
            .iter()
            .map(|it| FocusItem::enabled(it.id))
            .collect();
        self.roving = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation: Orientation::Vertical,
                loop_navigation: false,
            },
        );
        let _ = self.roving.set_focused(prev);
    }

    /// Route events here when the host supplies an action for milestones.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(id),
                ..
            } if self.items.iter().any(|item| item.id == *id) => {
                let mut eff = self.roving.set_focused(Some(*id));
                self.press
                    .pointer_down_into(PointerButton::Primary, Some(*id), &mut eff);
                eff
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                ..
            } => self.press.pointer_down(PointerButton::Primary, None),
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
                ..
            } => {
                if modifiers.alt || modifiers.ctrl || modifiers.meta || modifiers.shift {
                    return Vec::new();
                }
                if matches!(key, Key::Enter | Key::Space) {
                    if *repeat {
                        return Vec::new();
                    }
                    return self
                        .roving
                        .focused()
                        .map(|id| vec![Effect::Activated(id)])
                        .unwrap_or_default();
                }
                self.roving.handle_key_down(key)
            }
            InputEvent::SemanticAction {
                target,
                action: action @ (SemanticAction::Focus | SemanticAction::Click),
            } if self.items.iter().any(|it| it.id == *target) => {
                let mut eff = self.press.cancel();
                eff.extend(self.roving.set_focused(Some(*target)));
                if matches!(action, SemanticAction::Click) {
                    eff.push(Effect::Activated(*target));
                }
                eff
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        root_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let total = self.items.len();
        let mut out = Vec::with_capacity(total + 1);
        out.push(
            SemanticsNode::new(self.root_id, Role::List, label)
                .with_bounds(root_bounds)
                .with_children(self.items.iter().map(|it| it.id)),
        );
        for (idx, item) in self.items.iter().enumerate() {
            out.push(
                SemanticsNode {
                    role: Role::ListItem,
                    ..item.semantics_node(item_bounds(item.id))
                }
                .with_pos_in_set(idx + 1)
                .with_set_size(total),
            );
        }
        out
    }
}
