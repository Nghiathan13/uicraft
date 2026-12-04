//! Primitive `ToastQueue`: Quản lý hàng đợi thông báo tự biến mất theo Timer,
//! hỗ trợ tạm dừng (pause) đếm ngược khi người dùng di chuột / focus vào toast hoặc mất focus cửa sổ,
//! và chạy tiếp phần thời gian còn lại khi rời chuột / blur (resume)!
//!
//! Spec: W3C Open UI + Sonner / Zag.js `Toast` + WAI-ARIA Live Regions + WCAG 2.2 SC 2.2.1 & 4.1.3

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PointerButton, PressBehavior, SemanticAction, TimerId,
    Timestamp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastTone {
    #[default]
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: NodeId,
    pub timer_id: TimerId,
    pub title: String,
    pub description: Option<String>,
    pub tone: ToastTone,
    pub dismiss_id: Option<NodeId>,
    pub action_id: Option<NodeId>,
    pub action_label: Option<String>,
    pub remaining_ms: u64,
    auto_dismiss: bool,
    started_at: Option<Timestamp>,
}

impl ToastItem {
    pub fn new(id: NodeId, timer_id: TimerId, title: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            id,
            timer_id,
            title: title.into(),
            description: None,
            tone: ToastTone::Info,
            dismiss_id: None,
            action_id: None,
            action_label: None,
            remaining_ms: duration_ms,
            auto_dismiss: duration_ms > 0,
            started_at: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub const fn with_tone(mut self, tone: ToastTone) -> Self {
        self.tone = tone;
        self
    }

    pub const fn with_dismiss(mut self, dismiss_id: NodeId) -> Self {
        self.dismiss_id = Some(dismiss_id);
        self
    }

    pub fn with_action(mut self, action_id: NodeId, label: impl Into<String>) -> Self {
        self.action_id = Some(action_id);
        self.action_label = Some(label.into());
        self
    }

    pub const fn is_auto_dismiss(&self) -> bool {
        self.auto_dismiss
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.id == id || self.dismiss_id == Some(id) || self.action_id == Some(id)
    }
}

#[derive(Debug, Clone)]
pub struct ToastQueue {
    toasts: Vec<ToastItem>,
    max_visible: usize,
    paused: bool,
    pause_on_hover: bool,
    hovered_by_pointer: bool,
    focused_inside: bool,
    window_unfocused: bool,
    manual_paused: bool,
    focused_control: Option<NodeId>,
    press: PressBehavior,
}

impl ToastQueue {
    pub fn new(max_visible: usize) -> Self {
        Self {
            toasts: Vec::new(),
            max_visible: max_visible.max(1),
            paused: false,
            pause_on_hover: true,
            hovered_by_pointer: false,
            focused_inside: false,
            window_unfocused: false,
            manual_paused: false,
            focused_control: None,
            press: PressBehavior::new(),
        }
    }

    /// Bật/tắt cơ chế tự động tạm dừng đếm ngược khi rê chuột lên toast (mặc định `true` — WCAG 2.2.1 / Sonner).
    pub const fn with_pause_on_hover(mut self, pause_on_hover: bool) -> Self {
        self.pause_on_hover = pause_on_hover;
        self
    }

    pub fn items(&self) -> &[ToastItem] {
        &self.toasts
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub const fn is_hovered(&self) -> bool {
        self.hovered_by_pointer
    }

    pub const fn is_focus_within(&self) -> bool {
        self.focused_inside
    }

    pub fn is_button_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.toasts.iter().any(|t| t.contains(id))
    }

    pub fn focus_stops(&self) -> Vec<NodeId> {
        let mut stops = Vec::with_capacity(self.toasts.len() * 2);
        for toast in &self.toasts {
            if let Some(action_id) = toast.action_id {
                stops.push(action_id);
            }
            if let Some(dismiss_id) = toast.dismiss_id {
                stops.push(dismiss_id);
            }
        }
        stops
    }

    fn is_button(&self, id: NodeId) -> bool {
        self.toasts
            .iter()
            .any(|t| t.action_id == Some(id) || t.dismiss_id == Some(id))
    }

    fn toast_id_for_button(&self, btn_id: NodeId) -> Option<(NodeId, bool)> {
        for toast in &self.toasts {
            if toast.action_id == Some(btn_id) {
                return Some((toast.id, true));
            }
            if toast.dismiss_id == Some(btn_id) {
                return Some((toast.id, false));
            }
        }
        None
    }

    const fn should_be_paused(&self) -> bool {
        self.manual_paused
            || self.hovered_by_pointer
            || self.focused_inside
            || self.window_unfocused
    }

    fn sync_pause(&mut self, now: Timestamp) -> Vec<Effect> {
        if self.should_be_paused() {
            self.pause_timers(now)
        } else {
            self.resume_timers(now)
        }
    }

    fn pause_timers(&mut self, now: Timestamp) -> Vec<Effect> {
        if self.paused {
            return Vec::new();
        }
        self.paused = true;
        let mut effects = Vec::new();
        for toast in &mut self.toasts {
            if let Some(started) = toast.started_at.take() {
                let elapsed = now.elapsed_since(started);
                toast.remaining_ms = toast.remaining_ms.saturating_sub(elapsed);
                effects.push(Effect::CancelTimer(toast.timer_id));
            }
        }
        effects
    }

    fn resume_timers(&mut self, now: Timestamp) -> Vec<Effect> {
        if !self.paused {
            return Vec::new();
        }
        self.paused = false;
        let mut effects = Vec::new();
        let mut expired_ids = Vec::new();

        for toast in &mut self.toasts {
            if toast.auto_dismiss && toast.remaining_ms == 0 {
                expired_ids.push(toast.id);
            } else if toast.auto_dismiss {
                toast.started_at = Some(now);
                effects.push(Effect::ScheduleTimer {
                    id: toast.timer_id,
                    delay_ms: toast.remaining_ms,
                });
            }
        }

        for id in expired_ids {
            effects.extend(self.dismiss(id));
        }

        effects
    }

    /// Thêm một thông báo mới; tự cắt bỏ toast cũ nhất nếu vượt `max_visible`.
    pub fn push(
        &mut self,
        id: NodeId,
        timer_id: TimerId,
        title: impl Into<String>,
        duration_ms: u64,
        now: Timestamp,
    ) -> Vec<Effect> {
        self.push_item(ToastItem::new(id, timer_id, title, duration_ms), now)
    }

    /// Thêm một [`ToastItem`] đầy đủ cấu hình; tự cắt bỏ toast cũ nhất nếu vượt `max_visible`.
    pub fn push_item(&mut self, mut item: ToastItem, now: Timestamp) -> Vec<Effect> {
        let mut effects = Vec::new();

        while self.toasts.len() >= self.max_visible {
            let evicted = self.toasts.remove(0);
            if self.focused_control.is_some_and(|id| evicted.contains(id)) {
                self.focused_control = None;
                self.focused_inside = false;
                effects.push(Effect::ClearFocus);
            }
            if self.press.pressed().is_some_and(|id| evicted.contains(id)) {
                self.press.cancel_into(&mut effects);
            }
            effects.push(Effect::CancelTimer(evicted.timer_id));
            effects.push(Effect::OpenChanged {
                target: evicted.id,
                open: false,
            });
        }

        let id = item.id;
        let timer_id = item.timer_id;
        let schedule = !self.paused && item.auto_dismiss && item.remaining_ms > 0;
        item.started_at = schedule.then_some(now);
        let delay_ms = item.remaining_ms;
        self.toasts.push(item);

        effects.push(Effect::OpenChanged {
            target: id,
            open: true,
        });
        if schedule {
            effects.push(Effect::ScheduleTimer {
                id: timer_id,
                delay_ms,
            });
        }
        effects.extend(self.sync_pause(now));
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn dismiss(&mut self, id: NodeId) -> Vec<Effect> {
        let Some(pos) = self.toasts.iter().position(|t| t.id == id) else {
            return Vec::new();
        };
        let removed = self.toasts.remove(pos);
        let mut effects = Vec::new();
        if self
            .focused_control
            .is_some_and(|fid| removed.contains(fid))
        {
            self.focused_control = None;
            self.focused_inside = false;
            effects.push(Effect::ClearFocus);
        }
        if self
            .press
            .pressed()
            .is_some_and(|pid| removed.contains(pid))
        {
            self.press.cancel_into(&mut effects);
        }
        if self.toasts.is_empty() {
            self.hovered_by_pointer = false;
            if self.focused_control.take().is_some() && !effects.contains(&Effect::ClearFocus) {
                effects.push(Effect::ClearFocus);
            }
            self.focused_inside = false;
            self.paused = self.should_be_paused();
        }
        effects.push(Effect::CancelTimer(removed.timer_id));
        effects.push(Effect::OpenChanged {
            target: removed.id,
            open: false,
        });
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn dismiss_all(&mut self) -> Vec<Effect> {
        if self.toasts.is_empty() {
            return Vec::new();
        }
        let mut effects = Vec::with_capacity(self.toasts.len() * 2 + 2);
        for removed in self.toasts.drain(..) {
            effects.push(Effect::CancelTimer(removed.timer_id));
            effects.push(Effect::OpenChanged {
                target: removed.id,
                open: false,
            });
        }
        self.hovered_by_pointer = false;
        self.focused_inside = false;
        if self.focused_control.take().is_some() {
            effects.push(Effect::ClearFocus);
        }
        self.press.cancel_into(&mut effects);
        self.paused = self.should_be_paused();
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_focus_target(&mut self, target: Option<NodeId>, now: Timestamp) -> Vec<Effect> {
        let next_control = target.filter(|&id| self.contains(id));
        let next_inside = next_control.is_some();
        if self.focused_control == next_control && self.focused_inside == next_inside {
            return Vec::new();
        }
        let prev_control = self.focused_control;
        self.focused_control = next_control;
        self.focused_inside = next_inside;

        let mut effects = Vec::new();
        if let Some(pressed_id) = self.press.pressed()
            && Some(pressed_id) != next_control
        {
            self.press.cancel_into(&mut effects);
        }
        if let Some(id) = next_control {
            effects.push(Effect::SetFocus(id));
        } else if prev_control.is_some() {
            effects.push(Effect::ClearFocus);
        }
        effects.extend(self.sync_pause(now));
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    /// Tạm dừng đồng hồ tự tắt của toàn bộ toast (khi người dùng rê chuột / focus vào đọc).
    pub fn pause(&mut self, now: Timestamp) -> Vec<Effect> {
        self.manual_paused = true;
        self.sync_pause(now)
    }

    /// Tiếp tục đếm ngược đúng phần thời gian `remaining_ms` còn lại!
    pub fn resume(&mut self, now: Timestamp) -> Vec<Effect> {
        self.manual_paused = false;
        self.sync_pause(now)
    }

    fn activate_button(&mut self, btn_id: NodeId, now: Timestamp, effects: &mut Vec<Effect>) {
        let Some((toast_id, is_action)) = self.toast_id_for_button(btn_id) else {
            return;
        };
        if is_action && !effects.contains(&Effect::Activated(btn_id)) {
            effects.push(Effect::Activated(btn_id));
        }
        effects.extend(self.dismiss(toast_id));
        effects.extend(self.sync_pause(now));
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::TimerFired(timer_id) => {
                if let Some(id) = self
                    .toasts
                    .iter()
                    .find(|t| t.timer_id == *timer_id)
                    .map(|t| t.id)
                {
                    self.dismiss(id)
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Xử lý sự kiện kèm đồng hồ ảo `now` (WCAG 2.2 SC 2.2.1 Timing Adjustable / Sonner / Zag.js):
    /// - Rê chuột lên bất kỳ phần nào của toast (thẻ, nút hành động, nút đóng) -> tự động `pause` để đọc.
    /// - Rời chuột ra ngoài toàn bộ toast -> tự động `resume` đếm tiếp đúng phần `remaining_ms`.
    /// - Focus vào nút bên trong toast -> tạm dừng; rời khỏi toast -> đếm tiếp.
    /// - Mất focus cửa sổ (`WindowFocused(false)`) -> hủy press & tạm dừng để tránh mất thông báo.
    pub fn handle_event_at(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { target, .. } if self.pause_on_hover => {
                let over_toast = target.is_some_and(|tid| self.contains(tid));
                if over_toast && !self.hovered_by_pointer {
                    self.hovered_by_pointer = true;
                    self.sync_pause(now)
                } else if !over_toast && self.hovered_by_pointer {
                    self.hovered_by_pointer = false;
                    self.sync_pause(now)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let valid_btn = target.filter(|id| self.is_button(*id));
                let mut effects = if valid_btn.is_some() || self.focused_inside {
                    self.set_focus_target(valid_btn, now)
                } else {
                    Vec::new()
                };
                self.press
                    .pointer_down_into(PointerButton::Primary, valid_btn, &mut effects);
                effects
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let valid_btn = target.filter(|id| self.is_button(*id));
                let mut effects = self.press.pointer_up(PointerButton::Primary, valid_btn);
                if let Some(btn_id) = effects.iter().find_map(|eff| match eff {
                    Effect::Activated(id) => Some(*id),
                    _ => None,
                }) {
                    self.activate_button(btn_id, now, &mut effects);
                }
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                if *key == Key::Escape && !*repeat && self.focused_inside {
                    let toast_id = self
                        .focused_control
                        .and_then(|cid| self.toasts.iter().find(|t| t.contains(cid)).map(|t| t.id))
                        .or_else(|| self.toasts.last().map(|t| t.id));
                    if let Some(id) = toast_id {
                        let mut effects = self.press.cancel();
                        effects.extend(self.dismiss(id));
                        effects.extend(self.sync_pause(now));
                        return effects;
                    }
                    return Vec::new();
                }
                let focused_btn = self.focused_control.filter(|id| self.is_button(*id));
                self.press.key_down(key, *repeat, focused_btn)
            }
            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                if let Some(btn_id) = effects.iter().find_map(|eff| match eff {
                    Effect::Activated(id) => Some(*id),
                    _ => None,
                }) {
                    self.activate_button(btn_id, now, &mut effects);
                }
                effects
            }
            InputEvent::SemanticAction { target, action } if self.is_button(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focus_target(Some(*target), now),
                    SemanticAction::Click => {
                        let mut effects = self.press.cancel();
                        effects.push(Effect::Activated(*target));
                        self.activate_button(*target, now, &mut effects);
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::TimerFired(_) => {
                let mut effects = self.handle_event(event);
                if !effects.is_empty() {
                    effects.extend(self.sync_pause(now));
                }
                effects
            }
            InputEvent::WindowFocused(focused) => {
                if *focused {
                    self.window_unfocused = false;
                    self.sync_pause(now)
                } else {
                    let mut effects = self.press.cancel();
                    self.window_unfocused = true;
                    effects.extend(self.sync_pause(now));
                    effects
                }
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Point, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

    #[test]
    fn toast_pauses_resumes_remaining_time_and_evicts_oldest() {
        let mut q = ToastQueue::new(2);

        let e1 = q.push(NodeId(1), TimerId(1), "Saved", 3000, Timestamp(100));
        assert!(e1.contains(&Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 3000
        }));

        // Sau 1000ms (t=1100), người dùng rê chuột vào -> tạm dừng, còn lại 2000ms!
        let pause_e = q.pause(Timestamp(1100));
        assert!(pause_e.contains(&Effect::CancelTimer(TimerId(1))));
        assert_eq!(q.items()[0].remaining_ms, 2000);

        // Rời chuột ở t=5000 -> hẹn lại đúng 2000ms còn lại.
        let resume_e = q.resume(Timestamp(5000));
        assert!(resume_e.contains(&Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 2000
        }));

        // Đẩy thêm 2 toast nữa vượt max_visible=2 -> toast 1 bị đẩy ra.
        q.push(NodeId(2), TimerId(2), "Copied", 2000, Timestamp(5100));
        let e3 = q.push(NodeId(3), TimerId(3), "Uploaded", 2000, Timestamp(5200));
        assert!(e3.contains(&Effect::CancelTimer(TimerId(1))));
        assert_eq!(q.items().len(), 2);
        assert_eq!(q.items()[0].id, NodeId(2));

        // TimerFired(TimerId(2)) -> tự xóa toast 2.
        q.handle_event(&InputEvent::TimerFired(TimerId(2)));
        assert_eq!(q.items().len(), 1);
        assert_eq!(q.items()[0].id, NodeId(3));
    }

    #[test]
    fn toast_auto_pauses_on_pointer_hover_and_resumes_on_leave() {
        let mut q = ToastQueue::new(3);
        q.push(NodeId(10), TimerId(10), "Sync complete", 4000, Timestamp(0));

        // Rê chuột vào toast ở t=1500 -> tự pause, còn 2500ms!
        let hover_eff = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point { x: 10.0, y: 10.0 },
                target: Some(NodeId(10)),
            },
            Timestamp(1500),
        );
        assert!(q.is_paused());
        assert!(q.is_hovered());
        assert!(hover_eff.contains(&Effect::CancelTimer(TimerId(10))));
        assert_eq!(q.items()[0].remaining_ms, 2500);

        // Rời chuột ở t=6000 -> tự resume đúng 2500ms còn lại!
        let leave_eff = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point { x: 500.0, y: 500.0 },
                target: None,
            },
            Timestamp(6000),
        );
        assert!(!q.is_paused());
        assert!(!q.is_hovered());
        assert!(leave_eff.contains(&Effect::ScheduleTimer {
            id: TimerId(10),
            delay_ms: 2500,
        }));
    }

    #[test]
    fn persistent_toast_survives_pause_and_resume() {
        let mut q = ToastQueue::new(3);
        let push_eff = q.push_item(
            ToastItem::new(NodeId(20), TimerId(20), "Offline mode", 0)
                .with_description("Changes will sync when reconnected.")
                .with_dismiss(NodeId(21)),
            Timestamp(0),
        );
        assert!(
            !push_eff
                .iter()
                .any(|e| matches!(e, Effect::ScheduleTimer { .. }))
        );
        assert_eq!(q.items().len(), 1);
        assert!(!q.items()[0].is_auto_dismiss());

        let pause_eff = q.pause(Timestamp(500));
        assert!(q.is_paused());
        assert!(pause_eff.is_empty());

        let resume_eff = q.resume(Timestamp(1500));
        assert!(!q.is_paused());
        assert!(resume_eff.is_empty());
        assert_eq!(q.items().len(), 1);
        assert_eq!(q.items()[0].id, NodeId(20));
    }

    #[test]
    fn hover_buttons_focus_target_and_window_blur_pause_and_resume_precisely() {
        let mut q = ToastQueue::new(3);
        q.push_item(
            ToastItem::new(NodeId(30), TimerId(30), "Saved", 5000)
                .with_action(NodeId(31), "Undo")
                .with_dismiss(NodeId(32)),
            Timestamp(0),
        );
        assert!(q.contains(NodeId(30)));
        assert!(q.contains(NodeId(31)));
        assert!(q.contains(NodeId(32)));
        assert_eq!(q.focus_stops(), vec![NodeId(31), NodeId(32)]);

        // Hovering the dismiss button pauses countdown.
        let hover_dismiss = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(32)),
            },
            Timestamp(1000),
        );
        assert!(q.is_hovered());
        assert!(q.is_paused());
        assert!(hover_dismiss.contains(&Effect::CancelTimer(TimerId(30))));
        assert_eq!(q.items()[0].remaining_ms, 4000);

        // Moving onto the action button keeps it hovered/paused without restarting.
        let hover_action = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(31)),
            },
            Timestamp(1500),
        );
        assert!(hover_action.is_empty());
        assert!(q.is_hovered());
        assert!(q.is_paused());

        // Focus inside while still hovered keeps pause; leaving pointer while still focused STILL stays paused!
        let focus_eff = q.set_focus_target(Some(NodeId(31)), Timestamp(1600));
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(31))));
        assert!(q.is_focus_within());
        assert!(q.is_paused());

        let leave_while_focused = q.handle_event_at(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: None,
            },
            Timestamp(2000),
        );
        assert!(!q.is_hovered());
        assert!(q.is_focus_within());
        assert!(q.is_paused());
        assert!(
            !leave_while_focused
                .iter()
                .any(|e| matches!(e, Effect::ScheduleTimer { .. }))
        );

        // Blurring out resumes exact remaining 4000ms.
        let blur_eff = q.set_focus_target(None, Timestamp(3000));
        assert!(blur_eff.contains(&Effect::ClearFocus));
        assert!(!q.is_focus_within());
        assert!(!q.is_paused());
        assert!(blur_eff.contains(&Effect::ScheduleTimer {
            id: TimerId(30),
            delay_ms: 4000,
        }));

        // WindowFocused(false) pauses at t=4500 (2500ms left); WindowFocused(true) resumes 2500ms.
        let win_blur = q.handle_event_at(&InputEvent::WindowFocused(false), Timestamp(4500));
        assert!(q.is_paused());
        assert!(win_blur.contains(&Effect::CancelTimer(TimerId(30))));
        assert_eq!(q.items()[0].remaining_ms, 2500);

        let win_focus = q.handle_event_at(&InputEvent::WindowFocused(true), Timestamp(9000));
        assert!(!q.is_paused());
        assert!(win_focus.contains(&Effect::ScheduleTimer {
            id: TimerId(30),
            delay_ms: 2500,
        }));
    }

    #[test]
    fn action_dismiss_escape_semantic_click_and_modifier_guards_work() {
        let mut q = ToastQueue::new(3);
        q.push_item(
            ToastItem::new(NodeId(40), TimerId(40), "Archived", 5000)
                .with_action(NodeId(41), "Undo")
                .with_dismiss(NodeId(42)),
            Timestamp(0),
        );
        q.push_item(
            ToastItem::new(NodeId(50), TimerId(50), "Deleted", 5000)
                .with_tone(ToastTone::Error)
                .with_dismiss(NodeId(52)),
            Timestamp(100),
        );

        // Focus toast 1's Undo button; modifier chord must not activate or dismiss.
        q.set_focus_target(Some(NodeId(41)), Timestamp(200));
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
                q.handle_event_at(
                    &InputEvent::KeyDown {
                        key: Key::Escape,
                        repeat: false,
                        modifiers,
                    },
                    Timestamp(210),
                )
                .is_empty()
            );
            assert!(
                q.handle_event_at(
                    &InputEvent::KeyDown {
                        key: Key::Enter,
                        repeat: false,
                        modifiers,
                    },
                    Timestamp(220),
                )
                .is_empty()
            );
            assert!(!q.is_button_pressed(NodeId(41)));
            assert!(
                q.handle_event_at(&InputEvent::KeyUp { key: Key::Enter }, Timestamp(230))
                    .is_empty()
            );
        }
        assert_eq!(q.items().len(), 2);

        // Space press/release on Undo emits Activated(action_id) and dismisses toast 1,
        // and resumes toast 2 since focus left.
        q.handle_event_at(
            &InputEvent::KeyDown {
                key: Key::Space,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(300),
        );
        assert!(q.is_button_pressed(NodeId(41)));
        let undo_eff = q.handle_event_at(&InputEvent::KeyUp { key: Key::Space }, Timestamp(350));
        assert!(undo_eff.contains(&Effect::Activated(NodeId(41))));
        assert!(undo_eff.contains(&Effect::OpenChanged {
            target: NodeId(40),
            open: false,
        }));
        assert!(undo_eff.contains(&Effect::CancelTimer(TimerId(40))));
        assert!(undo_eff.contains(&Effect::ClearFocus));
        assert!(!q.is_focus_within());
        assert!(!q.is_paused());
        assert_eq!(q.items().len(), 1);
        assert_eq!(q.items()[0].id, NodeId(50));

        // Escape while focused on toast 2 dismisses toast 2.
        q.set_focus_target(Some(NodeId(52)), Timestamp(400));
        let esc_eff = q.handle_event_at(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(450),
        );
        assert!(esc_eff.contains(&Effect::OpenChanged {
            target: NodeId(50),
            open: false,
        }));
        assert!(esc_eff.contains(&Effect::CancelTimer(TimerId(50))));
        assert!(q.items().is_empty());
        assert!(!q.is_focus_within());
        assert!(!q.is_paused());

        // SemanticAction::Click works on action_id and dismiss_id; pointer drag-off cancels press.
        q.push_item(
            ToastItem::new(NodeId(60), TimerId(60), "Exported", 4000)
                .with_action(NodeId(61), "Open")
                .with_dismiss(NodeId(62)),
            Timestamp(500),
        );
        q.handle_event_at(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(62)),
            },
            Timestamp(510),
        );
        assert!(q.is_button_pressed(NodeId(62)));
        let drag_off = q.handle_event_at(
            &InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: None,
            },
            Timestamp(520),
        );
        assert!(!q.is_button_pressed(NodeId(62)));
        assert_eq!(q.items().len(), 1);
        assert!(!drag_off.contains(&Effect::CancelTimer(TimerId(60))));

        let sem_act = q.handle_event_at(
            &InputEvent::SemanticAction {
                target: NodeId(61),
                action: SemanticAction::Click,
            },
            Timestamp(530),
        );
        assert!(sem_act.contains(&Effect::Activated(NodeId(61))));
        assert!(q.items().is_empty());

        q.push_item(
            ToastItem::new(NodeId(70), TimerId(70), "Notice", 4000).with_dismiss(NodeId(72)),
            Timestamp(600),
        );
        let sem_dismiss = q.handle_event_at(
            &InputEvent::SemanticAction {
                target: NodeId(72),
                action: SemanticAction::Click,
            },
            Timestamp(610),
        );
        assert!(sem_dismiss.contains(&Effect::OpenChanged {
            target: NodeId(70),
            open: false,
        }));
        assert!(q.items().is_empty());
    }

    #[test]
    fn tone_maps_to_aria_live_roles_and_passes_audit() {
        let mut q = ToastQueue::new(3);
        q.push_item(
            ToastItem::new(NodeId(1), TimerId(1), "Saved", 5000)
                .with_description("Workspace settings synced.")
                .with_tone(ToastTone::Success)
                .with_action(NodeId(2), "Undo")
                .with_dismiss(NodeId(3)),
            Timestamp(0),
        );
        q.push_item(
            ToastItem::new(NodeId(4), TimerId(2), "Sync failed", 6000)
                .with_description("Unable to reach server.")
                .with_tone(ToastTone::Error)
                .with_dismiss(NodeId(5)),
            Timestamp(10),
        );

        let b = Rect {
            x: 10.0,
            y: 10.0,
            width: 300.0,
            height: 60.0,
        };
        let nodes = q.semantics_nodes(|_| b);
        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "App")
                .with_children([NodeId(1), NodeId(4)]),
        );
        for node in nodes {
            tree.push(node);
        }
        let violations = audit_semantics_tree(&tree);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");

        let ok_node = tree.find(NodeId(1)).unwrap();
        assert_eq!(ok_node.role, Role::Status);
        assert_eq!(ok_node.live, uicraft_behaviors::LiveRegion::Polite);
        assert!(ok_node.live_atomic);
        assert_eq!(ok_node.children, [NodeId(2), NodeId(3)]);
        assert!(ok_node.label.contains("Saved"));
        assert!(ok_node.label.contains("Workspace settings synced."));

        let err_node = tree.find(NodeId(4)).unwrap();
        assert_eq!(err_node.role, Role::Alert);
        assert_eq!(err_node.live, uicraft_behaviors::LiveRegion::Assertive);
        assert!(err_node.live_atomic);
        assert_eq!(err_node.children, [NodeId(5)]);

        assert_eq!(tree.find(NodeId(2)).unwrap().role, Role::Button);
        assert_eq!(tree.find(NodeId(2)).unwrap().label, "Undo");
        assert_eq!(tree.find(NodeId(3)).unwrap().role, Role::Button);
        assert_eq!(tree.find(NodeId(3)).unwrap().label, "Dismiss notification");
        assert_eq!(tree.find(NodeId(5)).unwrap().role, Role::Button);
    }
}
