//! Primitive `Timeline` (Danh sách sự kiện / bước triển khai theo trục thời gian — chuẩn UI SDK):
//! - Hỗ trợ trạng thái từng mốc (`Completed`, `Active`, `Pending`, `Error`), điều hướng bàn phím
//!   tùy chọn bằng `RovingFocus` (`Vertical`), và Auto-Semantics WAI-ARIA 1.2.
//!
//! Spec: Vercel UI SDK `Timeline`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, Rect, Role,
    RovingFocus, RovingFocusOptions, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineStatus {
    Completed,
    Active,
    Pending,
    Error,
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
}

pub struct Timeline {
    root_id: NodeId,
    items: Vec<TimelineItem>,
    roving: RovingFocus,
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

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(id),
                ..
            } if self.items.iter().any(|it| it.id == *id) => {
                let mut eff = self.roving.set_focused(Some(*id));
                eff.push(Effect::Activated(*id));
                eff
            }
            InputEvent::KeyDown { key, .. } => {
                if matches!(key, Key::Enter | Key::Space) {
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
                action: SemanticAction::Focus | SemanticAction::Click,
            } if self.items.iter().any(|it| it.id == *target) => {
                let mut eff = self.roving.set_focused(Some(*target));
                eff.push(Effect::Activated(*target));
                eff
            }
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
            SemanticsNode::new(self.root_id, Role::Region, label)
                .with_bounds(root_bounds)
                .with_children(self.items.iter().map(|it| it.id)),
        );
        for (idx, item) in self.items.iter().enumerate() {
            let status_tag = match item.status {
                TimelineStatus::Completed => "completed",
                TimelineStatus::Active => "active",
                TimelineStatus::Pending => "pending",
                TimelineStatus::Error => "error",
            };
            let text = match &item.timestamp {
                Some(ts) => format!("{} ({status_tag}, {ts})", item.title),
                None => format!("{} ({status_tag})", item.title),
            };
            out.push(
                SemanticsNode::new(item.id, Role::Label, text)
                    .with_bounds(item_bounds(item.id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(total),
            );
        }
        out
    }
}
