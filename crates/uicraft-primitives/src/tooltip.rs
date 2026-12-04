//! Primitive `Tooltip`: Ghép `HoverIntent` (+ `SkipDelayGroup`) + `Disclosure` + `PopupPlacement`.
//! - Di chuột vào nút: đợi `open_delay_ms` (hoặc mở 0ms nếu cùng `SkipDelayGroup` vừa mở).
//! - Focus bằng bàn phím: mở ngay lập tức để người dùng bàn phím luôn thấy gợi ý.
//! - Nhấn `Escape` hoặc rời chuột/mất focus: đóng ngay.
//!
//! Spec: W3C WAI-ARIA APG Tooltip Pattern + Radix `SkipDelayGroup` + WCAG 2.2 SC 1.4.13

use uicraft_behaviors::{
    Disclosure, Effect, HoverIntent, HoverTransition, InputEvent, Key, NodeId, PopupOptions,
    PopupPosition, PopupSide, Rect, Size, SkipDelayGroup, TimerId, Timestamp,
    compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct Tooltip {
    pub(crate) trigger_id: NodeId,
    pub(crate) disclosure: Disclosure,
    hover: HoverIntent,
    hovered: bool,
    focused: bool,
    disabled: bool,
    popup_options: PopupOptions,
}

impl Tooltip {
    pub fn new(
        trigger_id: NodeId,
        tooltip_id: NodeId,
        timer_id: TimerId,
        open_delay_ms: u64,
        close_delay_ms: u64,
    ) -> Self {
        Self {
            trigger_id,
            disclosure: Disclosure::new(tooltip_id, false),
            hover: HoverIntent::new(tooltip_id, timer_id, open_delay_ms, close_delay_ms),
            hovered: false,
            focused: false,
            disabled: false,
            popup_options: PopupOptions {
                preferred_side: PopupSide::Top,
                ..PopupOptions::default()
            },
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.hovered = false;
            self.focused = false;
            let _ = self.hover.cancel();
            let _ = self.disclosure.close();
        }
        self
    }

    pub fn set_disabled(
        &mut self,
        disabled: bool,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            self.hovered = false;
            self.focused = false;
            self.close(now, group)
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub fn tooltip_id(&self) -> NodeId {
        self.disclosure.target()
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_opening(&self) -> bool {
        self.hover.is_opening()
    }

    pub const fn is_trigger_focused(&self) -> bool {
        self.focused
    }

    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        tooltip_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        let available = self.available_popup_size(viewport);
        let size = Size {
            width: tooltip_size.width.clamp(0.0, available.width),
            height: tooltip_size.height.clamp(0.0, available.height),
        };
        compute_popup_position(
            trigger_rect,
            size,
            viewport,
            self.fitted_popup_options(viewport),
        )
    }

    pub fn available_popup_size(&self, viewport: Size) -> Size {
        let margin = 2.0 * self.fitted_popup_options(viewport).viewport_padding;
        Size {
            width: (viewport.width - margin).max(0.0),
            height: (viewport.height - margin).max(0.0),
        }
    }

    fn fitted_popup_options(&self, viewport: Size) -> PopupOptions {
        let max_padding = (viewport.width.min(viewport.height) - 1.0).max(0.0) * 0.5;
        self.popup_options
            .with_viewport_padding(self.popup_options.viewport_padding.clamp(0.0, max_padding))
    }

    /// Người dùng focus vào trigger bằng bàn phím -> mở Tooltip tức thì.
    pub fn set_trigger_focused(
        &mut self,
        focused: bool,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            let mut effects = self.hover.cancel();
            effects.extend(self.disclosure.open());
            if let Some(g) = group {
                g.notify_opened(self.tooltip_id());
            }
            effects
        } else if !self.hovered {
            self.close(now, group)
        } else {
            Vec::new()
        }
    }

    pub fn close(&mut self, now: Timestamp, group: Option<&mut SkipDelayGroup>) -> Vec<Effect> {
        let mut effects = self.hover.cancel();
        if self.disclosure.is_open() {
            effects.extend(self.disclosure.close());
            if let Some(g) = group {
                g.notify_closed(self.tooltip_id(), now);
            }
        }
        effects
    }

    /// Update keyboard focus for a group and show only the newly opened tooltip.
    pub fn set_group_focus(
        tooltips: &mut [Self],
        trigger: Option<NodeId>,
        now: Timestamp,
        group: &mut SkipDelayGroup,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        let mut owner = None;
        for tooltip in tooltips.iter_mut() {
            let focused = trigger == Some(tooltip.trigger_id());
            let was_open = tooltip.is_open();
            effects.extend(tooltip.set_trigger_focused(focused, now, Some(group)));
            if focused && !was_open && tooltip.is_open() {
                owner = Some(tooltip.tooltip_id());
            }
        }
        Self::close_siblings(tooltips, owner, now, group, &mut effects);
        effects
    }

    /// Route events together so a tooltip opened by hover or focus replaces its siblings.
    pub fn handle_group_event(
        tooltips: &mut [Self],
        event: &InputEvent,
        now: Timestamp,
        group: &mut SkipDelayGroup,
        bounds: impl Fn(&Self) -> Option<(Rect, Rect)>,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        let mut owner = None;
        for tooltip in tooltips.iter_mut() {
            let was_open = tooltip.is_open();
            let geometry = if was_open && matches!(event, InputEvent::PointerMoved { .. }) {
                bounds(tooltip)
            } else {
                None
            };
            effects.extend(tooltip.handle_event_with_bounds(event, now, Some(group), geometry));
            if !was_open && tooltip.is_open() {
                owner = Some(tooltip.tooltip_id());
            }
        }
        Self::close_siblings(tooltips, owner, now, group, &mut effects);
        effects
    }

    fn close_siblings(
        tooltips: &mut [Self],
        owner: Option<NodeId>,
        now: Timestamp,
        group: &mut SkipDelayGroup,
        effects: &mut Vec<Effect>,
    ) {
        if let Some(owner) = owner {
            for tooltip in tooltips.iter_mut().filter(|tip| tip.tooltip_id() != owner) {
                effects.extend(tooltip.close(now, Some(group)));
            }
            group.notify_opened(owner);
        }
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        group: Option<&mut SkipDelayGroup>,
    ) -> Vec<Effect> {
        self.handle_event_with_bounds(event, now, group, None)
    }

    /// Supply the trigger and tooltip bounds to keep both directions of pointer travel hoverable.
    pub fn handle_event_with_bounds(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        mut group: Option<&mut SkipDelayGroup>,
        bounds: Option<(Rect, Rect)>,
    ) -> Vec<Effect> {
        if self.disabled {
            return match event {
                InputEvent::WindowFocused(false) => {
                    self.hovered = false;
                    self.focused = false;
                    self.hover.cancel()
                }
                _ => Vec::new(),
            };
        }
        match event {
            InputEvent::PointerMoved { target, position } => {
                let open = self.is_open();
                let is_over = *target == Some(self.trigger_id)
                    || (open && *target == Some(self.tooltip_id()))
                    || (open
                        && self.hovered
                        && bounds.is_some_and(|(trigger, popup)| {
                            HoverIntent::contains_vertical_gap(trigger, popup, *position)
                        }));
                if is_over == self.hovered {
                    return Vec::new();
                }
                self.hovered = is_over;

                let (transition, mut effects) = if is_over {
                    self.hover
                        .pointer_enter(self.disclosure.is_open(), now, group.as_deref_mut())
                } else {
                    self.hover
                        .pointer_leave(self.disclosure.is_open(), now, group.as_deref_mut())
                };

                match transition {
                    HoverTransition::ShouldOpen => effects.extend(self.disclosure.open()),
                    HoverTransition::ShouldClose if !self.focused => {
                        effects.extend(self.disclosure.close());
                    }
                    HoverTransition::ShouldClose => {
                        if let Some(g) = group {
                            g.notify_opened(self.tooltip_id());
                        }
                    }
                    HoverTransition::None => {}
                }
                effects
            }
            InputEvent::TimerFired(id) => {
                match self.hover.handle_timer(*id, now, group.as_deref_mut()) {
                    HoverTransition::ShouldOpen => self.disclosure.open(),
                    HoverTransition::ShouldClose if !self.focused => self.disclosure.close(),
                    HoverTransition::ShouldClose => {
                        if let Some(g) = group {
                            g.notify_opened(self.tooltip_id());
                        }
                        Vec::new()
                    }
                    HoverTransition::None => Vec::new(),
                }
            }
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                ..
            } if !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.meta
                && (self.is_open() || self.is_opening()) =>
            {
                self.close(now, group)
            }
            InputEvent::PointerDown { .. } => self.close(now, group),
            InputEvent::WindowFocused(false) => {
                self.hovered = false;
                self.close(now, group)
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Point, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

    #[test]
    fn tooltip_opens_after_delay_and_closes_on_escape() {
        let mut tip = Tooltip::new(NodeId(1), NodeId(2), TimerId(7), 400, 0);

        let e1 = tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(1)),
            },
            Timestamp(0),
            None,
        );
        assert!(!tip.is_open());
        assert!(e1.contains(&Effect::ScheduleTimer {
            id: TimerId(7),
            delay_ms: 400
        }));

        // Timer hết hạn -> mở Tooltip.
        let e2 = tip.handle_event(&InputEvent::TimerFired(TimerId(7)), Timestamp(400), None);
        assert!(tip.is_open());
        assert!(e2.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));

        // Nhấn Esc -> đóng ngay lập tức.
        tip.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(450),
            None,
        );
        assert!(!tip.is_open());
    }

    #[test]
    fn tooltip_wcag_hoverable_survives_gap_and_tooltip_body_hover() {
        let trigger = NodeId(1);
        let body = NodeId(2);
        let timer = TimerId(7);
        let mut group = SkipDelayGroup::new(400);
        let mut tip = Tooltip::new(trigger, body, timer, 300, 120);

        assert_eq!(tip.trigger_id(), trigger);
        assert_eq!(tip.tooltip_id(), body);
        assert!(!tip.is_hovered());
        assert!(!tip.is_trigger_focused());

        // Hover trigger -> schedules 300ms open timer -> fires at 300ms.
        let enter = tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(trigger),
            },
            Timestamp(0),
            Some(&mut group),
        );
        assert!(tip.is_hovered());
        assert_eq!(
            enter,
            vec![Effect::ScheduleTimer {
                id: timer,
                delay_ms: 300
            }]
        );
        tip.handle_event(
            &InputEvent::TimerFired(timer),
            Timestamp(300),
            Some(&mut group),
        );
        assert!(tip.is_open());

        // Move pointer into the gap between trigger and tooltip (`target: None`) -> starts 120ms close timer.
        let leave_gap = tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: None,
            },
            Timestamp(350),
            Some(&mut group),
        );
        assert!(!tip.is_hovered());
        assert!(tip.is_open());
        assert_eq!(
            leave_gap,
            vec![Effect::ScheduleTimer {
                id: timer,
                delay_ms: 120
            }]
        );

        // Arrive on open tooltip body within close_delay -> cancels close timer and stays open!
        let enter_body = tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(body),
            },
            Timestamp(410),
            Some(&mut group),
        );
        assert!(tip.is_hovered());
        assert!(tip.is_open());
        assert_eq!(enter_body, vec![Effect::CancelTimer(timer)]);

        // Leave tooltip body -> closes after close_delay (120ms).
        let leave_body = tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: None,
            },
            Timestamp(500),
            Some(&mut group),
        );
        assert_eq!(
            leave_body,
            vec![Effect::ScheduleTimer {
                id: timer,
                delay_ms: 120
            }]
        );
        assert!(tip.is_open());

        let closed = tip.handle_event(
            &InputEvent::TimerFired(timer),
            Timestamp(620),
            Some(&mut group),
        );
        assert!(!tip.is_open());
        assert!(closed.contains(&Effect::OpenChanged {
            target: body,
            open: false
        }));
    }

    #[test]
    fn tooltip_focus_opens_immediately_and_escape_preserves_trigger_focus() {
        let mut group = SkipDelayGroup::new(400);
        let mut tip = Tooltip::new(NodeId(10), NodeId(11), TimerId(8), 300, 120);

        let open = tip.set_trigger_focused(true, Timestamp(0), Some(&mut group));
        assert!(tip.is_open());
        assert!(tip.is_trigger_focused());
        assert!(open.contains(&Effect::OpenChanged {
            target: NodeId(11),
            open: true
        }));

        // Modifier chord Ctrl+Escape must NOT dismiss the tooltip.
        let ignored = tip.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
            Timestamp(20),
            Some(&mut group),
        );
        assert!(ignored.is_empty());
        assert!(tip.is_open());

        // Plain Escape dismisses while keeping trigger focused!
        let esc = tip.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(30),
            Some(&mut group),
        );
        assert!(!tip.is_open());
        assert!(tip.is_trigger_focused());
        assert!(esc.contains(&Effect::OpenChanged {
            target: NodeId(11),
            open: false
        }));
    }

    #[test]
    fn tooltip_window_blur_and_pointer_down_cancel_timers_and_close() {
        let timer = TimerId(9);
        let mut group = SkipDelayGroup::new(400);
        let mut tip = Tooltip::new(NodeId(20), NodeId(21), timer, 300, 120);

        // Pending open timer is cancelled by PointerDown.
        tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(20)),
            },
            Timestamp(0),
            Some(&mut group),
        );
        let cancel_on_down = tip.handle_event(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: uicraft_behaviors::PointerButton::Primary,
                target: Some(NodeId(20)),
            },
            Timestamp(50),
            Some(&mut group),
        );
        assert!(cancel_on_down.contains(&Effect::CancelTimer(timer)));
        assert!(!tip.is_open());
        tip.handle_event(
            &InputEvent::TimerFired(timer),
            Timestamp(300),
            Some(&mut group),
        );
        assert!(!tip.is_open());

        // WindowFocused(false) cancels pending open timer AND resets hovered.
        tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: None,
            },
            Timestamp(310),
            Some(&mut group),
        );
        tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(20)),
            },
            Timestamp(320),
            Some(&mut group),
        );
        assert!(tip.is_hovered());
        let cancel_on_blur = tip.handle_event(
            &InputEvent::WindowFocused(false),
            Timestamp(350),
            Some(&mut group),
        );
        assert!(!tip.is_hovered());
        assert!(cancel_on_blur.contains(&Effect::CancelTimer(timer)));

        // WindowFocused(false) also closes an open tooltip and resets hovered.
        tip.handle_event(
            &InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(NodeId(20)),
            },
            Timestamp(400),
            Some(&mut group),
        );
        tip.handle_event(
            &InputEvent::TimerFired(timer),
            Timestamp(700),
            Some(&mut group),
        );
        assert!(tip.is_open());
        let close_on_blur = tip.handle_event(
            &InputEvent::WindowFocused(false),
            Timestamp(750),
            Some(&mut group),
        );
        assert!(!tip.is_open());
        assert!(!tip.is_hovered());
        assert!(close_on_blur.contains(&Effect::OpenChanged {
            target: NodeId(21),
            open: false
        }));
    }

    #[test]
    fn tooltip_disabled_blocks_opening_and_closes_when_disabled() {
        let mut group = SkipDelayGroup::new(400);
        let mut tip =
            Tooltip::new(NodeId(30), NodeId(31), TimerId(10), 300, 120).with_disabled(true);
        assert!(tip.is_disabled());
        assert!(
            tip.set_trigger_focused(true, Timestamp(0), Some(&mut group))
                .is_empty()
        );
        assert!(!tip.is_open());
        assert!(
            tip.handle_event(
                &InputEvent::PointerMoved {
                    position: Point::default(),
                    target: Some(NodeId(30)),
                },
                Timestamp(10),
                Some(&mut group),
            )
            .is_empty()
        );
        assert!(!tip.is_hovered());
        assert!(!tip.is_open());

        // Re-enable, open via focus, then disable -> closes and clears focus/hover.
        let _ = tip.set_disabled(false, Timestamp(20), Some(&mut group));
        assert!(!tip.is_disabled());
        tip.set_trigger_focused(true, Timestamp(30), Some(&mut group));
        assert!(tip.is_open());
        let eff = tip.set_disabled(true, Timestamp(40), Some(&mut group));
        assert!(tip.is_disabled());
        assert!(!tip.is_open());
        assert!(!tip.is_trigger_focused());
        assert!(eff.contains(&Effect::OpenChanged {
            target: NodeId(31),
            open: false
        }));
    }

    #[test]
    fn tooltip_attach_described_by_and_semantics_audit_clean_open_and_closed() {
        let root_id = NodeId(1);
        let trigger_id = NodeId(40);
        let tooltip_id = NodeId(41);
        let mut tip = Tooltip::new(trigger_id, tooltip_id, TimerId(11), 300, 120);

        let trigger_bounds = Rect {
            x: 100.0,
            y: 100.0,
            width: 80.0,
            height: 32.0,
        };
        let tip_bounds = Rect {
            x: 100.0,
            y: 70.0,
            width: 140.0,
            height: 24.0,
        };

        // Closed state: no described_by, no Tooltip node.
        let closed_trig = tip.attach_described_by(
            SemanticsNode::new(trigger_id, Role::Button, "Bold").with_bounds(trigger_bounds),
        );
        assert!(closed_trig.described_by.is_empty());
        assert!(tip.semantics_node("Toggle bold", tip_bounds).is_none());
        let mut closed_tree = SemanticsTree::new(root_id);
        closed_tree
            .push(SemanticsNode::new(root_id, Role::Window, "Root").with_children([trigger_id]));
        closed_tree.push(closed_trig);
        assert!(audit_semantics_tree(&closed_tree).is_empty());

        // Open state: described_by links to tooltip_id, Role::Tooltip node mounted.
        tip.set_trigger_focused(true, Timestamp(0), None);
        let open_trig = tip.attach_described_by(
            SemanticsNode::new(trigger_id, Role::Button, "Bold").with_bounds(trigger_bounds),
        );
        assert_eq!(open_trig.described_by, [tooltip_id]);
        let tip_node = tip.semantics_node("Toggle bold", tip_bounds).unwrap();
        assert_eq!(tip_node.role, Role::Tooltip);
        assert_eq!(tip_node.label, "Toggle bold");
        let mut open_tree = SemanticsTree::new(root_id);
        open_tree.push(
            SemanticsNode::new(root_id, Role::Window, "Root")
                .with_children([trigger_id, tooltip_id]),
        );
        open_tree.push(open_trig);
        open_tree.push(tip_node);
        assert!(audit_semantics_tree(&open_tree).is_empty());
    }
}
