//! Primitive `Stepper` (Quy trình nhiều bước chuẩn Reka UI / Ark UI):
//! - Hỗ trợ 4 trạng thái mỗi bước (`Upcoming`, `Active`, `Completed`, `Error`).
//! - Chế độ `linear = true` (bắt buộc hoàn thành lần lượt, không cho nhảy cóc) hoặc `linear = false` (tự do).
//! - Điều hướng bàn phím đầy đủ bằng `RovingFocus` (`ArrowLeft`/`ArrowRight`/`ArrowUp`/`ArrowDown`/`Home`/`End`)
//!   và kích hoạt chuẩn `PressBehavior` (`Enter`/`Space` hoặc nhấn-thả chuột chính).
//!
//! Spec: Reka UI / Ark UI `Stepper`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, InvalidState, Key, NodeId, Orientation, PointerButton,
    PressBehavior, Rect, Role, RovingFocus, RovingFocusOptions, SemanticAction, SemanticsNode,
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
    completed: Vec<bool>,
    active_index: usize,
    linear: bool,
    orientation: Orientation,
    focused: bool,
    roving: RovingFocus,
    press: PressBehavior,
}

impl Stepper {
    pub fn new(nav_id: NodeId, mut steps: Vec<StepItem>, orientation: Orientation) -> Self {
        let completed: Vec<bool> = steps
            .iter()
            .map(|s| s.status == StepStatus::Completed)
            .collect();
        let active_index = steps.iter().position(|s| !s.disabled).unwrap_or(0);
        if let Some(active) = steps.get_mut(active_index) {
            active.status = StepStatus::Active;
        }
        let mut stepper = Self {
            nav_id,
            steps,
            completed,
            active_index,
            linear: false,
            orientation,
            focused: false,
            roving: RovingFocus::new(
                Vec::new(),
                RovingFocusOptions {
                    orientation,
                    loop_navigation: false,
                },
            ),
            press: PressBehavior::new(),
        };
        stepper.sync_roving();
        stepper
    }

    pub fn with_linear(mut self, linear: bool) -> Self {
        self.linear = linear;
        self.sync_roving();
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

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub const fn is_linear(&self) -> bool {
        self.linear
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn focused_step_id(&self) -> Option<NodeId> {
        self.focused.then(|| self.roving.focused()).flatten()
    }

    pub fn is_step_focused(&self, id: NodeId) -> bool {
        self.focused_step_id() == Some(id)
    }

    pub fn is_step_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.steps.iter().any(|s| s.id == id)
    }

    pub fn is_completed(&self) -> bool {
        !self.steps.is_empty()
            && self
                .steps
                .iter()
                .all(|s| s.disabled || s.status == StepStatus::Completed)
    }

    pub fn focus_stop(&self) -> Option<NodeId> {
        self.focused_step_id()
            .filter(|id| self.is_enterable_id(*id))
            .or_else(|| {
                self.active_step()
                    .filter(|_| self.can_enter(self.active_index))
                    .map(|s| s.id)
            })
            .or_else(|| {
                (0..self.steps.len())
                    .find(|&i| self.can_enter(i))
                    .map(|i| self.steps[i].id)
            })
    }

    fn is_step_completed(&self, index: usize) -> bool {
        self.completed.get(index).copied().unwrap_or(false)
            || self
                .steps
                .get(index)
                .is_some_and(|s| s.status == StepStatus::Completed)
    }

    fn is_enterable_id(&self, id: NodeId) -> bool {
        self.steps
            .iter()
            .position(|s| s.id == id)
            .is_some_and(|idx| self.can_enter(idx))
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
        // Chế độ linear: mọi bước khả dụng trước `index` phải đã Completed!
        (0..index).all(|i| self.steps[i].disabled || self.is_step_completed(i))
    }

    fn next_enabled_index(&self) -> Option<usize> {
        ((self.active_index + 1)..self.steps.len()).find(|&i| !self.steps[i].disabled)
    }

    fn prev_enabled_index(&self) -> Option<usize> {
        (0..self.active_index)
            .rev()
            .find(|&i| !self.steps[i].disabled)
    }

    pub fn can_prev(&self) -> bool {
        self.prev_enabled_index().is_some()
    }

    pub fn can_next(&self) -> bool {
        self.next_enabled_index().is_some()
    }

    fn sync_roving(&mut self) {
        let prev_focused = self.roving.focused();
        let focus_items = (0..self.steps.len())
            .map(|i| FocusItem {
                id: self.steps[i].id,
                disabled: !self.can_enter(i),
            })
            .collect();
        let mut roving = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation: self.orientation,
                loop_navigation: false,
            },
        );
        if self.focused {
            let candidate = prev_focused
                .filter(|id| self.is_enterable_id(*id))
                .or_else(|| {
                    self.active_step()
                        .filter(|_| self.can_enter(self.active_index))
                        .map(|s| s.id)
                })
                .or_else(|| {
                    (0..self.steps.len())
                        .find(|&i| self.can_enter(i))
                        .map(|i| self.steps[i].id)
                });
            let _ = roving.set_focused(candidate);
            self.focused = roving.focused().is_some();
        }
        self.roving = roving;
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if let Some(id) = target
            && self.contains(id)
            && !self.is_enterable_id(id)
        {
            return Vec::new();
        }
        let target = target.filter(|id| self.is_enterable_id(*id));
        let next_focused = target.is_some();
        if self.focused == next_focused && self.focused_step_id() == target {
            return Vec::new();
        }
        self.focused = next_focused;
        let mut eff = self.press.cancel();
        self.roving.set_focused_into(target, &mut eff);
        eff
    }

    pub fn go_to(&mut self, index: usize) -> Vec<Effect> {
        if index == self.active_index || !self.can_enter(index) {
            return Vec::new();
        }
        let prev_idx = self.active_index;
        if let Some(prev) = self.steps.get_mut(prev_idx)
            && prev.status == StepStatus::Active
        {
            prev.status = if self.completed.get(prev_idx).copied().unwrap_or(false) {
                StepStatus::Completed
            } else {
                StepStatus::Upcoming
            };
        }
        self.active_index = index;
        self.steps[index].status = StepStatus::Active;
        let id = self.steps[index].id;
        self.sync_roving();
        let mut eff = Vec::new();
        if self.focused {
            self.roving.set_focused_into(Some(id), &mut eff);
        }
        eff.push(Effect::SelectionChanged(vec![id]));
        eff.push(Effect::RequestRedraw);
        eff
    }

    /// Đánh dấu bước hiện tại `Completed` và chuyển sang bước khả dụng kế tiếp.
    pub fn next_step(&mut self) -> Vec<Effect> {
        let Some(cur) = self.steps.get_mut(self.active_index) else {
            return Vec::new();
        };
        cur.status = StepStatus::Completed;
        if let Some(flag) = self.completed.get_mut(self.active_index) {
            *flag = true;
        }
        if let Some(next) = self.next_enabled_index() {
            self.active_index = next;
            self.steps[next].status = StepStatus::Active;
            let id = self.steps[next].id;
            self.sync_roving();
            let mut eff = Vec::new();
            if self.focused {
                self.roving.set_focused_into(Some(id), &mut eff);
            }
            eff.push(Effect::SelectionChanged(vec![id]));
            eff.push(Effect::RequestRedraw);
            eff
        } else {
            self.sync_roving();
            vec![Effect::RequestRedraw]
        }
    }

    pub fn prev_step(&mut self) -> Vec<Effect> {
        let Some(prev) = self.prev_enabled_index() else {
            return Vec::new();
        };
        self.go_to(prev)
    }

    pub fn mark_error(&mut self, index: usize) -> Vec<Effect> {
        let Some(step) = self.steps.get_mut(index) else {
            return Vec::new();
        };
        if let Some(flag) = self.completed.get_mut(index) {
            *flag = false;
        }
        step.status = StepStatus::Error;
        self.sync_roving();
        vec![Effect::RequestRedraw]
    }

    pub fn clear_error(&mut self, index: usize) -> Vec<Effect> {
        let Some(step) = self.steps.get_mut(index) else {
            return Vec::new();
        };
        if step.status != StepStatus::Error {
            return Vec::new();
        }
        step.status = if index == self.active_index {
            StepStatus::Active
        } else if self.completed.get(index).copied().unwrap_or(false) {
            StepStatus::Completed
        } else {
            StepStatus::Upcoming
        };
        self.sync_roving();
        vec![Effect::RequestRedraw]
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut eff = match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                match *target {
                    Some(tid) if self.is_enterable_id(tid) => {
                        let mut out = self.set_focused(Some(tid));
                        self.press.pointer_down_into(*button, Some(tid), &mut out);
                        out
                    }
                    Some(tid) if self.contains(tid) => Vec::new(),
                    _ => {
                        if self.focused {
                            self.set_focused(None)
                        } else {
                            self.press.cancel()
                        }
                    }
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let valid = target.filter(|id| self.is_enterable_id(*id));
                self.press.pointer_up(*button, valid)
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                let is_nav_key = match self.orientation {
                    Orientation::Horizontal => {
                        matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End)
                    }
                    Orientation::Vertical => {
                        matches!(key, Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End)
                    }
                };
                if is_nav_key {
                    let mut out = self.press.cancel();
                    self.roving.handle_key_down_into(key, &mut out);
                    if self.roving.focused().is_some() {
                        self.focused = true;
                    }
                    out
                } else if matches!(key, Key::Enter | Key::Space) {
                    self.press.key_down(key, *repeat, self.focused_step_id())
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyUp { key } => self.press.key_up(key),
            InputEvent::SemanticAction { target, action } if self.is_enterable_id(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut out = self.press.cancel();
                        if let Some(idx) = self.steps.iter().position(|s| s.id == *target) {
                            out.extend(self.go_to(idx));
                        }
                        out
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        };

        if let Some(id) = eff.iter().find_map(|effect| match effect {
            Effect::Activated(id) => Some(*id),
            _ => None,
        }) && let Some(idx) = self.steps.iter().position(|s| s.id == id)
        {
            eff.extend(self.go_to(idx));
        }
        eff
    }

    pub fn navigation_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.nav_id, Role::Navigation, label)
            .with_bounds(bounds)
            .with_orientation(self.orientation)
            .with_children(self.steps.iter().map(|s| s.id))
    }

    pub fn step_semantics(&self, index: usize, bounds: Rect) -> Option<SemanticsNode> {
        let step = self.steps.get(index)?;
        let status_txt = match step.status {
            StepStatus::Upcoming => "upcoming",
            StepStatus::Active => "current",
            StepStatus::Completed => "completed",
            StepStatus::Error => "error",
        };
        let mut node = SemanticsNode::new(step.id, Role::Button, step.title.clone())
            .with_bounds(bounds)
            .with_disabled(step.disabled || !self.can_enter(index))
            .with_current_step(index == self.active_index)
            .with_pos_in_set(index + 1)
            .with_set_size(self.steps.len())
            .with_value_text(status_txt);
        if step.status == StepStatus::Error {
            node = node.with_invalid(InvalidState::True);
        }
        Some(node)
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Navigation` + các bước `Role::Button`).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        nav_bounds: Rect,
        step_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.steps.len() + 1);
        nodes.push(self.navigation_semantics(label, nav_bounds));
        for i in 0..self.steps.len() {
            let b = step_bounds.get(i).copied().unwrap_or(nav_bounds);
            if let Some(node) = self.step_semantics(i, b) {
                nodes.push(node);
            }
        }
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point, SemanticsTree, audit_semantics_tree};

    fn make_stepper(linear: bool, orientation: Orientation) -> Stepper {
        Stepper::new(
            NodeId(10),
            vec![
                StepItem::new(NodeId(11), "Account"),
                StepItem::new(NodeId(12), "Workspace"),
                StepItem::new(NodeId(13), "Review"),
            ],
            orientation,
        )
        .with_linear(linear)
    }

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    fn key_up(key: Key) -> InputEvent {
        InputEvent::KeyUp { key }
    }

    fn pointer_down(target: Option<NodeId>) -> InputEvent {
        InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target,
        }
    }

    fn pointer_up(target: Option<NodeId>) -> InputEvent {
        InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target,
        }
    }

    #[test]
    fn linear_flow_preserves_completed_steps_when_reviewing_back_and_forth() {
        let mut stepper = make_stepper(true, Orientation::Horizontal);
        assert!(stepper.is_linear());
        assert_eq!(stepper.orientation(), Orientation::Horizontal);
        assert!(!stepper.can_prev());
        assert!(stepper.can_next());
        assert!(stepper.can_enter(0));
        assert!(!stepper.can_enter(1));
        assert!(!stepper.can_enter(2));

        // Step 0 -> Step 1 -> Step 2
        stepper.next_step();
        assert_eq!(stepper.active_index(), 1);
        assert!(stepper.can_prev());
        assert!(stepper.can_next());
        assert!(stepper.can_enter(0));
        assert!(stepper.can_enter(1));
        assert!(!stepper.can_enter(2));

        stepper.next_step();
        assert_eq!(stepper.active_index(), 2);
        assert!(!stepper.can_next());
        assert!(stepper.can_enter(0));
        assert!(stepper.can_enter(1));
        assert!(stepper.can_enter(2));

        // Go back to Step 0 to review: Step 1 remains Completed, Step 2 remains enterable!
        stepper.go_to(0);
        assert_eq!(stepper.active_index(), 0);
        assert_eq!(stepper.steps()[0].status, StepStatus::Active);
        assert_eq!(stepper.steps()[1].status, StepStatus::Completed);
        assert_eq!(stepper.steps()[2].status, StepStatus::Upcoming);
        assert!(stepper.can_enter(1));
        assert!(stepper.can_enter(2));

        // Jump back forward to Step 2: Step 0 restores its Completed status!
        stepper.go_to(2);
        assert_eq!(stepper.active_index(), 2);
        assert_eq!(stepper.steps()[0].status, StepStatus::Completed);
        assert_eq!(stepper.steps()[1].status, StepStatus::Completed);
        assert_eq!(stepper.steps()[2].status, StepStatus::Active);

        // Finish Step 2 -> all enabled steps completed
        stepper.next_step();
        assert!(stepper.is_completed());
        assert_eq!(stepper.steps()[2].status, StepStatus::Completed);
    }

    #[test]
    fn skips_disabled_steps_in_next_prev_and_non_linear_flows() {
        let mut stepper = Stepper::new(
            NodeId(10),
            vec![
                StepItem::new(NodeId(11), "Step 1"),
                StepItem::new(NodeId(12), "Step 2 (Optional)").with_disabled(true),
                StepItem::new(NodeId(13), "Step 3"),
            ],
            Orientation::Horizontal,
        )
        .with_linear(true);

        assert!(!stepper.can_prev());
        assert!(stepper.can_next());
        assert!(!stepper.can_enter(1));
        assert!(!stepper.can_enter(2));

        stepper.next_step();
        assert_eq!(stepper.active_index(), 2);
        assert_eq!(stepper.steps()[0].status, StepStatus::Completed);
        assert_eq!(stepper.steps()[1].status, StepStatus::Upcoming);
        assert_eq!(stepper.steps()[2].status, StepStatus::Active);
        assert!(stepper.can_prev());
        assert!(!stepper.can_next());

        stepper.prev_step();
        assert_eq!(stepper.active_index(), 0);

        // Non-linear lets any enabled step be entered directly
        let mut free = Stepper::new(
            NodeId(20),
            vec![
                StepItem::new(NodeId(21), "A"),
                StepItem::new(NodeId(22), "B").with_disabled(true),
                StepItem::new(NodeId(23), "C"),
            ],
            Orientation::Vertical,
        );
        assert!(!free.is_linear());
        assert!(free.can_enter(2));
        assert!(!free.can_enter(1));
        free.go_to(2);
        assert_eq!(free.active_index(), 2);
    }

    #[test]
    fn roving_focus_skips_locked_steps_in_linear_mode_and_supports_vertical_keys() {
        let mut linear = make_stepper(true, Orientation::Horizontal);
        linear.next_step();
        assert_eq!(linear.active_index(), 1);
        assert_eq!(linear.focus_stop(), Some(NodeId(12)));

        linear.set_focused(Some(NodeId(12)));
        assert!(linear.is_focused());
        assert!(linear.is_step_focused(NodeId(12)));

        // Step 3 (NodeId(13)) is locked, so ArrowRight does not move onto it
        let right_locked = linear.handle_event(&key_down(Key::ArrowRight, Modifiers::default()));
        assert!(right_locked.is_empty());
        assert_eq!(linear.focused_step_id(), Some(NodeId(12)));

        // ArrowLeft moves to completed Step 1 (NodeId(11))
        linear.handle_event(&key_down(Key::ArrowLeft, Modifiers::default()));
        assert_eq!(linear.focused_step_id(), Some(NodeId(11)));

        // Vertical orientation uses ArrowDown/ArrowUp/Home/End
        let mut vertical = make_stepper(false, Orientation::Vertical);
        vertical.set_focused(Some(NodeId(11)));
        assert!(
            vertical
                .handle_event(&key_down(Key::ArrowRight, Modifiers::default()))
                .is_empty()
        );
        vertical.handle_event(&key_down(Key::ArrowDown, Modifiers::default()));
        assert_eq!(vertical.focused_step_id(), Some(NodeId(12)));
        vertical.handle_event(&key_down(Key::End, Modifiers::default()));
        assert_eq!(vertical.focused_step_id(), Some(NodeId(13)));
        vertical.handle_event(&key_down(Key::Home, Modifiers::default()));
        assert_eq!(vertical.focused_step_id(), Some(NodeId(11)));
        vertical.handle_event(&key_down(Key::ArrowDown, Modifiers::default()));
        vertical.handle_event(&key_down(Key::ArrowUp, Modifiers::default()));
        assert_eq!(vertical.focused_step_id(), Some(NodeId(11)));
    }

    #[test]
    fn press_behavior_handles_pointer_keyboard_modifiers_and_window_blur() {
        let mut stepper = make_stepper(false, Orientation::Horizontal);

        // Pointer down + release on different target cancels activation
        stepper.handle_event(&pointer_down(Some(NodeId(12))));
        assert!(stepper.is_step_pressed(NodeId(12)));
        assert_eq!(stepper.active_index(), 0);
        stepper.handle_event(&pointer_up(Some(NodeId(13))));
        assert!(!stepper.is_step_pressed(NodeId(12)));
        assert_eq!(stepper.active_index(), 0);

        // Pointer down + WindowFocused(false) cancels active press cleanly
        stepper.handle_event(&pointer_down(Some(NodeId(12))));
        assert!(stepper.is_step_pressed(NodeId(12)));
        stepper.handle_event(&InputEvent::WindowFocused(false));
        assert!(!stepper.is_step_pressed(NodeId(12)));
        stepper.handle_event(&pointer_up(Some(NodeId(12))));
        assert_eq!(stepper.active_index(), 0);

        // Pointer down + up on same enterable target activates
        stepper.handle_event(&pointer_down(Some(NodeId(12))));
        stepper.handle_event(&pointer_up(Some(NodeId(12))));
        assert_eq!(stepper.active_index(), 1);
        assert_eq!(stepper.focused_step_id(), Some(NodeId(12)));

        // Arrow move cancels keyboard press; modifier keys are ignored
        stepper.handle_event(&key_down(
            Key::ArrowRight,
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
        ));
        assert_eq!(stepper.focused_step_id(), Some(NodeId(12)));

        stepper.handle_event(&key_down(Key::ArrowRight, Modifiers::default()));
        assert_eq!(stepper.focused_step_id(), Some(NodeId(13)));
        stepper.handle_event(&key_down(
            Key::Enter,
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ));
        assert!(!stepper.is_step_pressed(NodeId(13)));

        stepper.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(stepper.is_step_pressed(NodeId(13)));
        stepper.handle_event(&key_down(Key::ArrowLeft, Modifiers::default()));
        assert!(!stepper.is_step_pressed(NodeId(13)));
        assert_eq!(stepper.focused_step_id(), Some(NodeId(12)));

        // Enter/Space Down + Up on focused step activates
        stepper.handle_event(&key_down(Key::ArrowRight, Modifiers::default()));
        stepper.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert!(stepper.is_step_pressed(NodeId(13)));
        assert_eq!(stepper.active_index(), 1);
        stepper.handle_event(&key_up(Key::Enter));
        assert!(!stepper.is_step_pressed(NodeId(13)));
        assert_eq!(stepper.active_index(), 2);

        // Clicking outside blurs stepper
        stepper.handle_event(&pointer_down(Some(NodeId(999))));
        assert!(!stepper.is_focused());
        assert_eq!(stepper.focused_step_id(), None);
    }

    #[test]
    fn semantic_actions_error_states_and_aria_audit() {
        let mut stepper = make_stepper(true, Orientation::Horizontal);

        // Locked step refuses SemanticAction::Focus and SemanticAction::Click
        assert!(
            stepper
                .handle_event(&InputEvent::SemanticAction {
                    target: NodeId(13),
                    action: SemanticAction::Focus,
                })
                .is_empty()
        );
        assert!(
            stepper
                .handle_event(&InputEvent::SemanticAction {
                    target: NodeId(13),
                    action: SemanticAction::Click,
                })
                .is_empty()
        );

        stepper.next_step();
        stepper.mark_error(1);
        assert_eq!(stepper.steps()[1].status, StepStatus::Error);

        // SemanticAction::Focus on completed step 0 and SemanticAction::Click back
        stepper.handle_event(&InputEvent::SemanticAction {
            target: NodeId(11),
            action: SemanticAction::Focus,
        });
        assert_eq!(stepper.focused_step_id(), Some(NodeId(11)));

        let nav_bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: 360.0,
            height: 32.0,
        };
        let nodes = stepper.semantics_nodes("Deployment setup", nav_bounds, &[nav_bounds; 3]);
        assert_eq!(nodes[0].role, Role::Navigation);
        assert_eq!(nodes[0].orientation, Some(Orientation::Horizontal));
        assert_eq!(nodes[0].children, [NodeId(11), NodeId(12), NodeId(13)]);

        assert_eq!(nodes[1].role, Role::Button);
        assert!(!nodes[1].current_step);
        assert!(!nodes[1].disabled);
        assert_eq!(nodes[1].pos_in_set, Some(1));
        assert_eq!(nodes[1].set_size, Some(3));
        assert_eq!(nodes[1].value_text.as_deref(), Some("completed"));
        assert!(nodes[1].selected.is_none());

        assert!(nodes[2].current_step);
        assert!(!nodes[2].disabled);
        assert_eq!(nodes[2].invalid, Some(InvalidState::True));
        assert_eq!(nodes[2].pos_in_set, Some(2));
        assert_eq!(nodes[2].value_text.as_deref(), Some("error"));

        assert!(!nodes[3].current_step);
        assert!(nodes[3].disabled);
        assert_eq!(nodes[3].pos_in_set, Some(3));
        assert_eq!(nodes[3].value_text.as_deref(), Some("upcoming"));

        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(11)));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Test")
                .with_bounds(nav_bounds)
                .with_children([NodeId(10)]),
        );
        for n in nodes {
            tree.push(n);
        }
        assert!(audit_semantics_tree(&tree).is_empty());

        // Clear error restores Active on active step
        stepper.clear_error(1);
        assert_eq!(stepper.steps()[1].status, StepStatus::Active);
        let cleared = stepper.step_semantics(1, nav_bounds).unwrap();
        assert_eq!(cleared.invalid, None);
        assert_eq!(cleared.value_text.as_deref(), Some("current"));

        // SemanticAction::Click navigates to completed step 0
        stepper.handle_event(&InputEvent::SemanticAction {
            target: NodeId(11),
            action: SemanticAction::Click,
        });
        assert_eq!(stepper.active_index(), 0);
    }
}
