//! Primitive `Stepper` (Quy trình nhiều bước chuẩn Reka UI / Ark UI):
//! - Hỗ trợ 4 trạng thái mỗi bước (`Upcoming`, `Active`, `Completed`, `Error`).
//! - Chế độ `linear = true` (bắt buộc hoàn thành lần lượt, không cho nhảy cóc) hoặc `linear = false` (tự do).
//! - Điều hướng bàn phím đầy đủ bằng `RovingFocus` (`ArrowLeft`/`ArrowRight`/`ArrowUp`/`ArrowDown`/`Home`/`End`).
//!
//! Spec: Reka UI / Ark UI `Stepper`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, Rect, Role,
    RovingFocus, RovingFocusOptions, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Upcoming,
    Active,
    Completed,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepItem {
    pub id: NodeId,
    pub title: String,
    pub disabled: bool,
    pub status: StepStatus,
}

impl StepItem {
    pub fn new(id: NodeId, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            disabled: false,
            status: StepStatus::Upcoming,
        }
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Debug, Clone)]
pub struct Stepper {
    nav_id: NodeId,
    steps: Vec<StepItem>,
    active_index: usize,
    linear: bool,
    roving: RovingFocus,
}

impl Stepper {
    pub fn new(nav_id: NodeId, mut steps: Vec<StepItem>, orientation: Orientation) -> Self {
        if let Some(first) = steps.first_mut() {
            first.status = StepStatus::Active;
        }
        let focus_items = steps
            .iter()
            .map(|s| FocusItem {
                id: s.id,
                disabled: s.disabled,
            })
            .collect();
        let roving = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation,
                loop_navigation: false,
            },
        );
        Self {
            nav_id,
            steps,
            active_index: 0,
            linear: false,
            roving,
        }
    }

    pub const fn with_linear(mut self, linear: bool) -> Self {
        self.linear = linear;
        self
    }

    pub const fn nav_id(&self) -> NodeId {
        self.nav_id
    }

    pub fn steps(&self) -> &[StepItem] {
        &self.steps
    }

    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    pub fn active_step(&self) -> Option<&StepItem> {
        self.steps.get(self.active_index)
    }

    pub fn can_enter(&self, index: usize) -> bool {
        let Some(step) = self.steps.get(index) else {
            return false;
        };
        if step.disabled {
            return false;
        }
        if !self.linear || index <= self.active_index {
            return true;
        }
        // Chế độ linear: mọi bước trước `index` phải đã Completed!
        self.steps[..index]
            .iter()
            .all(|s| s.status == StepStatus::Completed)
    }

    pub fn go_to(&mut self, index: usize) -> Vec<Effect> {
        if index == self.active_index || !self.can_enter(index) {
            return Vec::new();
        }
        if let Some(prev) = self.steps.get_mut(self.active_index)
            && prev.status == StepStatus::Active
        {
            prev.status = StepStatus::Upcoming;
        }
        self.active_index = index;
        self.steps[index].status = StepStatus::Active;
        let id = self.steps[index].id;
        let mut eff = self.roving.set_focused(Some(id));
        eff.push(Effect::SelectionChanged(vec![id]));
        eff.push(Effect::RequestRedraw);
        eff
    }

    /// Đánh dấu bước hiện tại `Completed` và chuyển sang bước kế tiếp.
    pub fn next_step(&mut self) -> Vec<Effect> {
        if let Some(cur) = self.steps.get_mut(self.active_index) {
            cur.status = StepStatus::Completed;
        }
        let next = self.active_index + 1;
        if next < self.steps.len() && !self.steps[next].disabled {
            self.active_index = next;
            self.steps[next].status = StepStatus::Active;
            let id = self.steps[next].id;
            let mut eff = self.roving.set_focused(Some(id));
            eff.push(Effect::SelectionChanged(vec![id]));
            eff.push(Effect::RequestRedraw);
            eff
        } else {
            vec![Effect::RequestRedraw]
        }
    }

    pub fn prev_step(&mut self) -> Vec<Effect> {
        if self.active_index == 0 {
            return Vec::new();
        }
        self.go_to(self.active_index - 1)
    }

    pub fn mark_error(&mut self, index: usize) -> Vec<Effect> {
        if let Some(step) = self.steps.get_mut(index) {
            step.status = StepStatus::Error;
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if let Some(tid) = *target
                    && let Some(idx) = self.steps.iter().position(|s| s.id == tid)
                {
                    return self.go_to(idx);
                }
                Vec::new()
            }
            InputEvent::KeyDown { key, .. } => match key {
                Key::Enter | Key::Space => {
                    if let Some(fid) = self.roving.focused()
                        && let Some(idx) = self.steps.iter().position(|s| s.id == fid)
                    {
                        return self.go_to(idx);
                    }
                    Vec::new()
                }
                _ => self.roving.handle_key_down(key),
            },
            InputEvent::SemanticAction { target, action } => {
                if let Some(idx) = self.steps.iter().position(|s| s.id == *target) {
                    match action {
                        SemanticAction::Click => self.go_to(idx),
                        SemanticAction::Focus => self.roving.set_focused(Some(*target)),
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Navigation` + các bước `Role::Button`).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        nav_bounds: Rect,
        step_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let child_ids: Vec<NodeId> = self.steps.iter().map(|s| s.id).collect();
        let mut nodes = Vec::with_capacity(self.steps.len() + 1);
        nodes.push(
            SemanticsNode::new(self.nav_id, Role::Navigation, label)
                .with_bounds(nav_bounds)
                .with_children(child_ids),
        );
        for (i, step) in self.steps.iter().enumerate() {
            let b = step_bounds.get(i).copied().unwrap_or(nav_bounds);
            let status_txt = match step.status {
                StepStatus::Upcoming => "upcoming",
                StepStatus::Active => "current",
                StepStatus::Completed => "completed",
                StepStatus::Error => "error",
            };
            nodes.push(
                SemanticsNode::new(step.id, Role::Button, step.title.clone())
                    .with_bounds(b)
                    .with_disabled(step.disabled || !self.can_enter(i))
                    .with_selected(i == self.active_index)
                    .with_value_text(status_txt),
            );
        }
        nodes
    }
}
