//! Primitive `Carousel` (Khung trượt Slide chuẩn WAI-ARIA APG / WCAG 2.2):
//! - Hỗ trợ `loop_slides`, nút `prev` / `next`, nút `pause/play` (WCAG 2.2.2), chỉ báo chấm `dots` (`Role::Tab`),
//!   `Role::TabPanel` (`slide_panel_id`), phím `ArrowLeft`/`ArrowRight`/`Home`/`End`/`Enter`/`Space`.
//! - Hỗ trợ Autoplay dùng đồng hồ ảo (`TimerId`), tự động tạm dừng khi hover, focus, hoặc `reduced_motion` (WCAG 2.3.3),
//!   và tuân thủ quy tắc `LiveRegion::Off` khi đang tự động xoay / `LiveRegion::Polite` khi tạm dừng.
//!
//! Spec: W3C WAI-ARIA APG Carousel Pattern + WCAG 2.2 SC 2.2.2 & 2.3.3 + Reka UI Carousel

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, LiveRegion, NodeId, Orientation, PointerButton, PressBehavior, Rect,
    Role, SemanticAction, SemanticsNode, TimerId,
};

#[derive(Debug, Clone)]
pub struct Carousel {
    region_id: NodeId,
    prev_id: NodeId,
    next_id: NodeId,
    status_id: NodeId,
    tablist_id: NodeId,
    dot_ids: Vec<NodeId>,
    pause_button_id: Option<NodeId>,
    slide_panel_id: Option<NodeId>,
    active_index: usize,
    loop_slides: bool,
    autoplay_timer: Option<(TimerId, u64)>,
    paused_by_user: bool,
    stopped_by_focus: bool,
    stopped_at_end: bool,
    hovered: bool,
    focused: bool,
    reduced_motion: bool,
    motion_opted_in: bool,
    window_focused: bool,
    focused_control: Option<NodeId>,
    press: PressBehavior,
}

impl Carousel {
    pub fn new(
        region_id: NodeId,
        prev_id: NodeId,
        next_id: NodeId,
        status_id: NodeId,
        tablist_id: NodeId,
        dot_ids: Vec<NodeId>,
    ) -> Self {
        Self {
            region_id,
            prev_id,
            next_id,
            status_id,
            tablist_id,
            dot_ids,
            pause_button_id: None,
            slide_panel_id: None,
            active_index: 0,
            loop_slides: true,
            autoplay_timer: None,
            paused_by_user: false,
            stopped_by_focus: false,
            stopped_at_end: false,
            hovered: false,
            focused: false,
            reduced_motion: false,
            motion_opted_in: false,
            window_focused: true,
            focused_control: None,
            press: PressBehavior::new(),
        }
    }

    pub const fn with_loop(mut self, loop_slides: bool) -> Self {
        self.loop_slides = loop_slides;
        if loop_slides {
            self.stopped_at_end = false;
        }
        self
    }

    pub const fn with_autoplay(mut self, timer_id: TimerId, interval_ms: u64) -> Self {
        self.autoplay_timer = Some((timer_id, interval_ms));
        self
    }

    pub const fn with_pause_button(mut self, pause_id: NodeId) -> Self {
        self.pause_button_id = Some(pause_id);
        self
    }

    pub const fn with_slide_panel(mut self, panel_id: NodeId) -> Self {
        self.slide_panel_id = Some(panel_id);
        self
    }

    pub const fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub const fn with_initially_paused(mut self) -> Self {
        self.paused_by_user = true;
        self
    }

    pub const fn region_id(&self) -> NodeId {
        self.region_id
    }

    pub const fn prev_id(&self) -> NodeId {
        self.prev_id
    }

    pub const fn next_id(&self) -> NodeId {
        self.next_id
    }

    pub const fn status_id(&self) -> NodeId {
        self.status_id
    }

    pub const fn tablist_id(&self) -> NodeId {
        self.tablist_id
    }

    pub const fn pause_button_id(&self) -> Option<NodeId> {
        self.pause_button_id
    }

    pub const fn slide_panel_id(&self) -> Option<NodeId> {
        self.slide_panel_id
    }

    pub fn dot_ids(&self) -> &[NodeId] {
        &self.dot_ids
    }

    pub fn slide_count(&self) -> usize {
        self.dot_ids.len()
    }

    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    pub const fn is_looping(&self) -> bool {
        self.loop_slides
    }

    pub const fn has_autoplay(&self) -> bool {
        self.autoplay_timer.is_some()
    }

    pub const fn is_paused_by_user(&self) -> bool {
        self.paused_by_user
    }

    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub const fn is_reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub const fn focused_control(&self) -> Option<NodeId> {
        self.focused_control
    }

    pub const fn is_autoplay_paused(&self) -> bool {
        !self.is_rotation_requested() || self.hovered || !self.window_focused
    }

    /// Rotation intent excludes temporary pauses while hovered or in the background.
    pub const fn is_rotation_requested(&self) -> bool {
        !self.paused_by_user
            && !self.stopped_by_focus
            && !self.stopped_at_end
            && (!self.reduced_motion || self.motion_opted_in)
    }

    pub fn is_autoplay_running(&self) -> bool {
        self.autoplay_timer.is_some() && !self.is_autoplay_paused() && self.slide_count() > 1
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn is_slide_picker(&self, id: NodeId) -> bool {
        self.dot_ids.contains(&id)
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        let picker = self
            .focused_control
            .filter(|&id| self.is_slide_picker(id))
            .or_else(|| self.dot_ids.get(self.active_index).copied());
        [
            self.pause_button_id,
            self.can_prev().then_some(self.prev_id),
            self.can_next().then_some(self.next_id),
            picker,
            self.slide_panel_id,
        ]
        .into_iter()
        .flatten()
    }

    pub fn can_prev(&self) -> bool {
        self.slide_count() > 1 && (self.loop_slides || self.active_index > 0)
    }

    pub fn can_next(&self) -> bool {
        self.slide_count() > 1 && (self.loop_slides || self.active_index + 1 < self.slide_count())
    }

    pub fn status_text(&self) -> String {
        let total = self.slide_count();
        let current = if total == 0 { 0 } else { self.active_index + 1 };
        format!("Slide {current} of {total}")
    }

    pub fn owns_node(&self, id: NodeId) -> bool {
        id == self.region_id
            || id == self.prev_id
            || id == self.next_id
            || id == self.status_id
            || id == self.tablist_id
            || self.pause_button_id == Some(id)
            || self.slide_panel_id == Some(id)
            || self.dot_ids.contains(&id)
    }

    fn is_pressable(&self, id: NodeId) -> bool {
        (id == self.prev_id && self.can_prev())
            || (id == self.next_id && self.can_next())
            || self.pause_button_id == Some(id)
            || self.is_slide_picker(id)
    }

    fn sync_autoplay_into(&self, eff: &mut Vec<Effect>) {
        if let Some((tid, ms)) = self.autoplay_timer {
            if self.is_autoplay_paused() || self.slide_count() <= 1 {
                eff.push(Effect::CancelTimer(tid));
            } else {
                eff.push(Effect::ScheduleTimer {
                    id: tid,
                    delay_ms: ms,
                });
            }
        }
    }

    fn recover_disabled_button_focus(&mut self, eff: &mut Vec<Effect>) {
        let replacement = if self.focused_control == Some(self.prev_id) && !self.can_prev() {
            if self.can_next() {
                Some(self.next_id)
            } else {
                self.dot_ids
                    .get(self.active_index)
                    .copied()
                    .or(self.pause_button_id)
            }
        } else if self.focused_control == Some(self.next_id) && !self.can_next() {
            if self.can_prev() {
                Some(self.prev_id)
            } else {
                self.dot_ids
                    .get(self.active_index)
                    .copied()
                    .or(self.pause_button_id)
            }
        } else {
            return;
        };

        self.focused_control = replacement;
        if let Some(target) = replacement {
            eff.push(Effect::SetFocus(target));
        } else {
            self.focused = false;
            eff.push(Effect::ClearFocus);
        }
    }

    /// Khởi động bộ hẹn giờ autoplay ban đầu (nếu `with_autoplay` được bật).
    pub fn start_autoplay(&self) -> Vec<Effect> {
        if let Some((tid, ms)) = self.autoplay_timer
            && !self.is_autoplay_paused()
            && self.slide_count() > 1
        {
            vec![Effect::ScheduleTimer {
                id: tid,
                delay_ms: ms,
            }]
        } else {
            Vec::new()
        }
    }

    pub fn set_paused(&mut self, paused: bool) -> Vec<Effect> {
        self.paused_by_user = paused;
        self.stopped_by_focus = false;
        self.motion_opted_in = !paused && self.reduced_motion;
        if !paused {
            self.stopped_at_end = false;
            if !self.loop_slides && !self.can_next() && self.slide_count() > 1 {
                let mut effects = self.go_to(0);
                if !self.is_autoplay_running() {
                    self.sync_autoplay_into(&mut effects);
                }
                return effects;
            }
        }
        let mut eff = Vec::with_capacity(2);
        self.sync_autoplay_into(&mut eff);
        eff.push(Effect::RequestRedraw);
        eff
    }

    pub fn toggle_paused(&mut self) -> Vec<Effect> {
        self.set_paused(self.is_rotation_requested())
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) -> Vec<Effect> {
        if self.reduced_motion == reduced {
            return Vec::new();
        }
        self.reduced_motion = reduced;
        self.motion_opted_in = false;
        let mut eff = vec![Effect::RequestRedraw];
        self.sync_autoplay_into(&mut eff);
        eff
    }

    pub fn set_hovered(&mut self, hovered: bool) -> Vec<Effect> {
        if self.hovered == hovered {
            return Vec::new();
        }
        self.hovered = hovered;
        let mut eff = vec![Effect::RequestRedraw];
        self.sync_autoplay_into(&mut eff);
        eff
    }

    pub fn go_to(&mut self, index: usize) -> Vec<Effect> {
        if self.dot_ids.is_empty() {
            return Vec::new();
        }
        let next = index.min(self.dot_ids.len() - 1);
        if next == self.active_index {
            return Vec::new();
        }
        self.active_index = next;
        let ended = !self.loop_slides && !self.can_next();
        self.stopped_at_end |= ended;
        let mut eff = vec![
            Effect::SelectionChanged(vec![self.dot_ids[next]]),
            Effect::RequestRedraw,
        ];
        self.press.cancel_into(&mut eff);
        if self
            .focused_control
            .is_some_and(|id| self.dot_ids.contains(&id))
            && let Some(&dot) = self.dot_ids.get(next)
            && self.focused_control != Some(dot)
        {
            self.focused_control = Some(dot);
            eff.push(Effect::SetFocus(dot));
        }
        self.recover_disabled_button_focus(&mut eff);
        if ended || self.is_autoplay_running() {
            self.sync_autoplay_into(&mut eff);
        }
        eff
    }

    pub fn next_slide(&mut self) -> Vec<Effect> {
        let n = self.slide_count();
        if n <= 1 {
            return Vec::new();
        }
        let target = if self.active_index + 1 < n {
            self.active_index + 1
        } else if self.loop_slides {
            0
        } else {
            return Vec::new();
        };
        self.go_to(target)
    }

    pub fn prev_slide(&mut self) -> Vec<Effect> {
        let n = self.slide_count();
        if n <= 1 {
            return Vec::new();
        }
        let target = if self.active_index > 0 {
            self.active_index - 1
        } else if self.loop_slides {
            n - 1
        } else {
            return Vec::new();
        };
        self.go_to(target)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.focused == focused && (focused || self.focused_control.is_none()) {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            self.stopped_by_focus = true;
        }
        let mut eff = Vec::with_capacity(3);
        if !focused {
            self.focused_control = None;
            self.press.cancel_into(&mut eff);
        }
        if !eff.contains(&Effect::RequestRedraw) {
            eff.push(Effect::RequestRedraw);
        }
        self.sync_autoplay_into(&mut eff);
        eff
    }

    pub fn set_focused_control(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        self.set_control_focus(target, true)
    }

    fn set_control_focus(&mut self, target: Option<NodeId>, stop_rotation: bool) -> Vec<Effect> {
        let target = target.filter(|&id| self.is_pressable(id) || self.slide_panel_id == Some(id));
        let next_focused = target.is_some();
        if self.focused_control == target && self.focused == next_focused {
            return Vec::new();
        }
        self.focused_control = target;
        self.focused = next_focused;
        if stop_rotation && next_focused {
            self.stopped_by_focus = true;
        }
        let mut eff = Vec::with_capacity(3);
        if self.press.pressed().is_some_and(|pid| Some(pid) != target) {
            self.press.cancel_into(&mut eff);
        }
        if !eff.contains(&Effect::RequestRedraw) {
            eff.push(Effect::RequestRedraw);
        }
        self.sync_autoplay_into(&mut eff);
        eff
    }

    fn focus_control_with_effect(&mut self, target: NodeId, stop_rotation: bool) -> Vec<Effect> {
        let mut eff = self.set_control_focus(Some(target), stop_rotation);
        if !eff.contains(&Effect::SetFocus(target)) {
            eff.push(Effect::SetFocus(target));
        }
        eff
    }

    fn activate_control(&mut self, id: NodeId) -> Vec<Effect> {
        if id == self.prev_id {
            self.prev_slide()
        } else if id == self.next_id {
            self.next_slide()
        } else if self.pause_button_id == Some(id) {
            self.toggle_paused()
        } else if let Some(idx) = self.dot_ids.iter().position(|&d| d == id) {
            self.go_to(idx)
        } else {
            Vec::new()
        }
    }

    fn finish_press(&mut self, mut effects: Vec<Effect>) -> Vec<Effect> {
        if let Some(id) = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => Some(*id),
            _ => None,
        }) && self.is_pressable(id)
        {
            effects.extend(self.activate_control(id));
        }
        effects
    }

    fn navigate_picker(&mut self, current: NodeId, key: &Key) -> Vec<Effect> {
        let Some(index) = self.dot_ids.iter().position(|&id| id == current) else {
            return Vec::new();
        };
        let count = self.slide_count();
        let target = match key {
            Key::ArrowLeft => index.checked_sub(1).unwrap_or(count - 1),
            Key::ArrowRight => (index + 1) % count,
            Key::Home => 0,
            Key::End => count - 1,
            _ => return Vec::new(),
        };
        let mut effects = self.go_to(target);
        let target = self.dot_ids[target];
        if self.focused_control != Some(target) {
            effects.extend(self.focus_control_with_effect(target, true));
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { target, .. } => {
                self.set_hovered(target.is_some_and(|id| self.owns_node(id)))
            }
            InputEvent::TimerFired(tid)
                if self.autoplay_timer.is_some_and(|(id, _)| id == *tid)
                    && self.is_autoplay_running() =>
            {
                self.next_slide()
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if let Some(id) = target.filter(|&id| self.is_pressable(id)) {
                    let mut effects = self.focus_control_with_effect(id, false);
                    self.press
                        .pointer_down_into(PointerButton::Primary, Some(id), &mut effects);
                    effects
                } else if self.focused && !target.is_some_and(|id| self.owns_node(id)) {
                    let mut effects = self.set_focused_control(None);
                    effects.push(Effect::ClearFocus);
                    effects
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let effects = self.press.pointer_up(*button, *target);
                self.finish_press(effects)
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                let Some(ctrl) = self.focused_control else {
                    return Vec::new();
                };
                match key {
                    Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                        self.navigate_picker(ctrl, key)
                    }
                    Key::Enter if !*repeat && self.is_pressable(ctrl) => {
                        let mut effects = self.press.cancel();
                        effects.extend(self.activate_control(ctrl));
                        effects
                    }
                    Key::Space if self.is_pressable(ctrl) => {
                        self.press.key_down(key, *repeat, Some(ctrl))
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyUp { key: Key::Space } => {
                let effects = self.press.key_up(&Key::Space);
                self.finish_press(effects)
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Click if self.is_pressable(*target) => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.activate_control(*target));
                    effects
                }
                SemanticAction::Focus
                    if self.is_pressable(*target) || self.slide_panel_id == Some(*target) =>
                {
                    self.focus_control_with_effect(*target, true)
                }
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(focused) if self.window_focused != *focused => {
                self.window_focused = *focused;
                let mut effects = Vec::new();
                if !focused {
                    self.hovered = false;
                    self.press.cancel_into(&mut effects);
                }
                self.sync_autoplay_into(&mut effects);
                if !effects.contains(&Effect::RequestRedraw) {
                    effects.push(Effect::RequestRedraw);
                }
                effects
            }
            _ => Vec::new(),
        }
    }

    pub fn region_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> SemanticsNode {
        SemanticsNode::new(self.region_id, Role::Region, label)
            .with_bounds(bounds)
            .with_role_description("carousel")
            .with_children(children)
    }

    pub fn prev_button_semantics(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.prev_id, Role::Button, "Previous slide")
            .with_bounds(bounds)
            .with_disabled(!self.can_prev())
    }

    pub fn next_button_semantics(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.next_id, Role::Button, "Next slide")
            .with_bounds(bounds)
            .with_disabled(!self.can_next())
    }

    pub fn pause_button_semantics(&self, bounds: Rect) -> Option<SemanticsNode> {
        self.pause_button_id.map(|id| {
            let label = if self.is_rotation_requested() {
                "Pause automatic slide rotation"
            } else {
                "Start automatic slide rotation"
            };
            SemanticsNode::new(id, Role::Button, label).with_bounds(bounds)
        })
    }

    pub fn status_semantics(&self, bounds: Rect) -> SemanticsNode {
        let live = if self.is_autoplay_running() {
            LiveRegion::Off
        } else {
            LiveRegion::Polite
        };
        SemanticsNode::new(self.status_id, Role::Status, self.status_text())
            .with_bounds(bounds)
            .with_live(live)
            .with_live_atomic(true)
    }

    pub fn tablist_semantics(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.tablist_id, Role::TabList, "Choose a slide to display")
            .with_bounds(bounds)
            .with_orientation(Orientation::Horizontal)
            .with_children(self.dot_ids.iter().copied())
    }

    pub fn dot_semantics(&self, index: usize, bounds: Rect) -> Option<SemanticsNode> {
        let &dot_id = self.dot_ids.get(index)?;
        let mut node = SemanticsNode::new(dot_id, Role::Tab, format!("Slide {}", index + 1))
            .with_bounds(bounds)
            .with_selected(index == self.active_index)
            .with_pos_in_set(index + 1)
            .with_set_size(self.slide_count());
        if index == self.active_index
            && let Some(panel_id) = self.slide_panel_id
        {
            node = node.with_controls([panel_id]);
        }
        Some(node)
    }

    pub fn slide_panel_semantics(
        &self,
        title: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.slide_panel_id.map(|panel_id| {
            let mut node = SemanticsNode::new(panel_id, Role::TabPanel, title)
                .with_bounds(bounds)
                .with_focusable(true)
                .with_children(children);
            if let Some(&active_dot) = self.dot_ids.get(self.active_index) {
                node = node.with_labelled_by([active_dot]);
            }
            node
        })
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: `Role::Region` + Pause/Prev/Next `Button` + optional `TabPanel` + `Status` + `TabList` -> Dots `Tab`.
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        region_bounds: Rect,
        prev_bounds: Rect,
        next_bounds: Rect,
        dot_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let mut children = Vec::with_capacity(6);
        if let Some(pause_id) = self.pause_button_id {
            children.push(pause_id);
        }
        children.push(self.prev_id);
        children.push(self.next_id);
        if let Some(panel_id) = self.slide_panel_id {
            children.push(panel_id);
        }
        children.push(self.status_id);
        children.push(self.tablist_id);

        let mut nodes = Vec::with_capacity(self.dot_ids.len() + 6);
        nodes.push(self.region_semantics(label, region_bounds, children));
        if let Some(pause_node) = self.pause_button_semantics(prev_bounds) {
            nodes.push(pause_node);
        }
        nodes.push(self.prev_button_semantics(prev_bounds));
        nodes.push(self.next_button_semantics(next_bounds));
        if let Some(panel_node) = self.slide_panel_semantics(self.status_text(), region_bounds, [])
        {
            nodes.push(panel_node);
        }
        nodes.push(self.status_semantics(region_bounds));
        nodes.push(self.tablist_semantics(region_bounds));
        for i in 0..self.dot_ids.len() {
            let b = dot_bounds.get(i).copied().unwrap_or(region_bounds);
            if let Some(dot) = self.dot_semantics(i, b) {
                nodes.push(dot);
            }
        }
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use uicraft_behaviors::{Modifiers, Point, SemanticsTree, audit_semantics_tree};

    fn test_rect() -> Rect {
        Rect {
            x: 10.0,
            y: 10.0,
            width: 300.0,
            height: 160.0,
        }
    }

    fn audit_carousel(car: &Carousel, focused: Option<NodeId>) {
        let nodes = car.semantics_nodes(
            "Release highlights",
            test_rect(),
            test_rect(),
            test_rect(),
            &vec![test_rect(); car.slide_count()],
        );
        let mut owned = HashSet::new();
        for n in &nodes {
            for &c in &n.children {
                owned.insert(c);
            }
        }
        let root_children: Vec<NodeId> = nodes
            .iter()
            .filter(|n| !owned.contains(&n.id))
            .map(|n| n.id)
            .collect();
        let mut tree = SemanticsTree::with_capacity(NodeId(0), nodes.len() + 1);
        tree.focused = focused;
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Carousel Test")
                .with_bounds(test_rect())
                .with_children(root_children),
        );
        for n in nodes {
            tree.push(n);
        }
        let violations = audit_semantics_tree(&tree);
        assert!(
            violations.is_empty(),
            "WAI-ARIA 1.2 violations: {violations:?}"
        );
    }

    fn full_carousel() -> Carousel {
        Carousel::new(
            NodeId(10),
            NodeId(12),
            NodeId(13),
            NodeId(16),
            NodeId(15),
            vec![NodeId(20), NodeId(21), NodeId(22), NodeId(23)],
        )
        .with_pause_button(NodeId(11))
        .with_slide_panel(NodeId(14))
        .with_loop(true)
        .with_autoplay(TimerId(77), 4000)
    }

    #[test]
    fn pause_button_pointer_keyboard_and_semantic_action_toggle_autoplay_and_live_region() {
        let mut car = full_carousel();
        assert_eq!(car.region_id(), NodeId(10));
        assert_eq!(car.pause_button_id(), Some(NodeId(11)));
        assert_eq!(car.prev_id(), NodeId(12));
        assert_eq!(car.next_id(), NodeId(13));
        assert_eq!(car.slide_panel_id(), Some(NodeId(14)));
        assert_eq!(car.tablist_id(), NodeId(15));
        assert_eq!(car.status_id(), NodeId(16));
        assert_eq!(
            car.dot_ids(),
            &[NodeId(20), NodeId(21), NodeId(22), NodeId(23)]
        );
        assert!(car.is_looping());
        assert!(car.has_autoplay());
        assert!(car.owns_node(NodeId(11)));
        assert!(car.owns_node(NodeId(14)));
        assert!(car.owns_node(NodeId(15)));
        assert!(car.owns_node(NodeId(16)));
        assert!(!car.owns_node(NodeId(999)));

        // Autoplay running -> LiveRegion::Off
        assert!(car.is_autoplay_running());
        assert_eq!(car.status_semantics(test_rect()).live, LiveRegion::Off);
        audit_carousel(&car, None);

        // Press feedback and focus are immediate. Releasing elsewhere cancels the action.
        let down = car.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        assert!(car.is_autoplay_running());
        assert!(car.is_pressed(NodeId(11)));
        assert_eq!(car.focused_control(), Some(NodeId(11)));
        assert!(down.contains(&Effect::SetFocus(NodeId(11))));
        car.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(12)),
        });
        assert!(car.is_autoplay_running());
        car.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        let up = car.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        assert!(car.is_paused_by_user());
        assert!(!car.is_pressed(NodeId(11)));
        assert!(up.contains(&Effect::CancelTimer(TimerId(77))));
        assert_eq!(car.status_semantics(test_rect()).live, LiveRegion::Polite);
        assert!(car.status_semantics(test_rect()).live_atomic);
        let pause_sem = car.pause_button_semantics(test_rect()).unwrap();
        assert_eq!(pause_sem.label.as_ref(), "Start automatic slide rotation");
        assert!(pause_sem.pressed.is_none());
        audit_carousel(&car, Some(NodeId(11)));

        // Enter & Space toggle pause when focused_control is pause button (repeat ignored).
        let _ = car.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: true,
            modifiers: Modifiers::default(),
        });
        assert!(car.is_paused_by_user());

        let _ = car.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!car.is_paused_by_user());

        let _ = car.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!car.is_paused_by_user());
        assert!(car.is_pressed(NodeId(11)));
        let _ = car.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(!car.is_pressed(NodeId(11)));
        assert!(car.is_paused_by_user());

        // SemanticAction::Click toggles pause.
        let _ = car.handle_event(&InputEvent::SemanticAction {
            target: NodeId(11),
            action: SemanticAction::Click,
        });
        assert!(!car.is_paused_by_user());
    }

    #[test]
    fn reduced_motion_and_window_blur_halt_autoplay_and_set_live_polite() {
        let mut car = full_carousel();
        assert!(car.is_autoplay_running());

        let rm_on = car.set_reduced_motion(true);
        assert!(car.is_reduced_motion());
        assert!(car.is_autoplay_paused());
        assert!(!car.is_autoplay_running());
        assert!(rm_on.contains(&Effect::CancelTimer(TimerId(77))));
        assert_eq!(car.status_semantics(test_rect()).live, LiveRegion::Polite);

        // TimerFired ignored under reduced motion.
        assert!(
            car.handle_event(&InputEvent::TimerFired(TimerId(77)))
                .is_empty()
        );
        assert_eq!(car.active_index(), 0);

        let rm_off = car.set_reduced_motion(false);
        assert!(!car.is_reduced_motion());
        assert!(car.is_autoplay_running());
        assert!(rm_off.contains(&Effect::ScheduleTimer {
            id: TimerId(77),
            delay_ms: 4000,
        }));
        assert_eq!(car.status_semantics(test_rect()).live, LiveRegion::Off);

        // Hover + WindowFocused(false) clears hover and cancels running timer.
        let _ = car.set_hovered(true);
        assert!(car.is_hovered());
        assert!(car.is_autoplay_paused());
        let blur_hovered = car.handle_event(&InputEvent::WindowFocused(false));
        assert!(!car.is_hovered());
        assert!(blur_hovered.contains(&Effect::RequestRedraw));

        assert!(!car.is_autoplay_running());
        assert!(blur_hovered.contains(&Effect::CancelTimer(TimerId(77))));
        assert!(
            car.handle_event(&InputEvent::TimerFired(TimerId(77)))
                .is_empty()
        );
        let resumed = car.handle_event(&InputEvent::WindowFocused(true));
        assert!(resumed.contains(&Effect::ScheduleTimer {
            id: TimerId(77),
            delay_ms: 4000
        }));
        car.set_focused_control(Some(NodeId(13)));
        car.set_focused_control(None);
        assert!(!car.is_autoplay_running());
        assert!(!car.is_rotation_requested());
        assert!(
            car.handle_event(&InputEvent::TimerFired(TimerId(77)))
                .is_empty()
        );
        car.set_reduced_motion(true);
        car.handle_event(&InputEvent::SemanticAction {
            target: NodeId(11),
            action: SemanticAction::Click,
        });
        assert!(car.is_autoplay_running());
        assert!(car.is_reduced_motion());
        car.set_reduced_motion(false);
        car.set_reduced_motion(true);
        assert!(!car.is_autoplay_running());
    }

    #[test]
    fn roving_focus_in_dots_modifier_guards_and_non_looping_boundaries() {
        let mut car = full_carousel().with_loop(false);

        // Non-looping boundary checks at slide 0.
        assert!(!car.can_prev());
        assert!(car.can_next());
        assert!(car.prev_button_semantics(test_rect()).disabled);
        assert!(!car.next_button_semantics(test_rect()).disabled);
        audit_carousel(&car, None);

        // Focus first dot via SemanticAction::Focus.
        let focus_eff = car.handle_event(&InputEvent::SemanticAction {
            target: NodeId(20),
            action: SemanticAction::Focus,
        });
        assert_eq!(car.focused_control(), Some(NodeId(20)));
        assert!(car.is_focused());
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(20))));

        // Modifiers (Ctrl/Alt/Meta) must be ignored.
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            assert!(
                car.handle_event(&InputEvent::KeyDown {
                    key: Key::ArrowRight,
                    repeat: false,
                    modifiers,
                })
                .is_empty()
            );
            assert_eq!(car.active_index(), 0);
        }

        // ArrowRight, End, Home, ArrowLeft rove focus across dots and update TabPanel labelled_by.
        let r1 = car.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(car.active_index(), 1);
        assert_eq!(car.focused_control(), Some(NodeId(21)));
        assert!(r1.contains(&Effect::SetFocus(NodeId(21))));
        let panel_sem = car
            .slide_panel_semantics("Slide 2", test_rect(), [])
            .unwrap();
        assert_eq!(panel_sem.role, Role::TabPanel);
        assert_eq!(panel_sem.labelled_by, vec![NodeId(21)]);
        let dot1_sem = car.dot_semantics(1, test_rect()).unwrap();
        assert_eq!(dot1_sem.pos_in_set, Some(2));
        assert_eq!(dot1_sem.set_size, Some(4));
        assert_eq!(dot1_sem.controls, vec![NodeId(14)]);
        assert_eq!(dot1_sem.selected, Some(true));
        audit_carousel(&car, Some(NodeId(21)));

        let end = car.handle_event(&InputEvent::KeyDown {
            key: Key::End,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(car.active_index(), 3);
        assert_eq!(car.focused_control(), Some(NodeId(23)));
        assert!(end.contains(&Effect::SetFocus(NodeId(23))));
        assert!(!car.can_next());
        assert!(car.next_button_semantics(test_rect()).disabled);
        audit_carousel(&car, Some(NodeId(23)));

        let home = car.handle_event(&InputEvent::KeyDown {
            key: Key::Home,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(car.active_index(), 0);
        assert_eq!(car.focused_control(), Some(NodeId(20)));
        assert!(home.contains(&Effect::SetFocus(NodeId(20))));

        // Keyboard Enter on Prev/Next buttons + focus recovery when button becomes disabled at boundary!
        let _ = car.set_focused_control(Some(NodeId(13)));
        assert!(
            car.handle_event(&InputEvent::KeyDown {
                key: Key::ArrowRight,
                repeat: false,
                modifiers: Modifiers::default(),
            })
            .is_empty()
        );
        let _ = car.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(car.active_index(), 1);

        let _ = car.set_focused_control(Some(NodeId(12)));
        let _ = car.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(car.active_index(), 0);
        // Prev button just became disabled -> focus recovered away from disabled Prev!
        assert_eq!(car.focused_control(), Some(NodeId(13)));
        audit_carousel(&car, car.focused_control());
    }

    #[test]
    fn non_looping_rotation_stops_at_the_end_and_can_explicitly_restart() {
        let mut car = full_carousel().with_loop(false);
        let timer = InputEvent::TimerFired(TimerId(77));
        car.handle_event(&timer);
        car.handle_event(&timer);
        let last = car.handle_event(&timer);
        assert_eq!(car.active_index(), 3);
        assert!(!car.is_autoplay_running());
        assert!(last.contains(&Effect::CancelTimer(TimerId(77))));
        assert_eq!(car.status_semantics(test_rect()).live, LiveRegion::Polite);
        assert_eq!(
            car.pause_button_semantics(test_rect()).unwrap().label,
            "Start automatic slide rotation"
        );
        let restart = car.handle_event(&InputEvent::SemanticAction {
            target: NodeId(11),
            action: SemanticAction::Click,
        });
        assert_eq!(car.active_index(), 0);
        assert!(car.is_autoplay_running());
        assert!(restart.contains(&Effect::ScheduleTimer {
            id: TimerId(77),
            delay_ms: 4000
        }));
        car.go_to(3);
        car.prev_slide();
        assert!(!car.is_autoplay_running());
    }

    #[test]
    fn basic_carousel_without_optional_pause_or_panel_audits_cleanly() {
        let mut car = Carousel::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            NodeId(4),
            NodeId(5),
            vec![NodeId(6), NodeId(7)],
        );
        assert_eq!(car.pause_button_id(), None);
        assert_eq!(car.slide_panel_id(), None);
        assert!(car.pause_button_semantics(test_rect()).is_none());
        assert!(
            car.slide_panel_semantics("Slide", test_rect(), [])
                .is_none()
        );
        assert_eq!(car.status_text(), "Slide 1 of 2");
        audit_carousel(&car, None);

        let _ = car.go_to(1);
        assert_eq!(car.status_text(), "Slide 2 of 2");
        audit_carousel(&car, None);
    }
}
