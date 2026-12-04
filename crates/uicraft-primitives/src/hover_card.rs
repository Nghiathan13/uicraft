//! Interactive hover card composed from [`HoverIntent`], [`Disclosure`] and popup placement.
//! The pointer can cross the gap between the trigger and the non-modal card in either direction.
//!
//! Spec: Radix `HoverCard` + Floating UI `SafePolygon` + WCAG 2.2 SC 1.4.13

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, HoverIntent, HoverTransition, InputEvent, Key, NodeId, PointerButton,
    PopupOptions, PopupPosition, Rect, Role, ScrollModel, SemanticsNode, Size, TimerId, Timestamp,
    compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct HoverCard {
    trigger_id: NodeId,
    card_id: NodeId,
    timer_id: TimerId,
    disclosure: Disclosure,
    intent: HoverIntent,
    content_scroll: ScrollModel,
    pointer_inside_trigger: bool,
    pointer_inside_card_or_gap: bool,
    trigger_focused: bool,
    card_focused: bool,
    disabled: bool,
    popup_options: PopupOptions,
}

impl HoverCard {
    pub fn new(trigger_id: NodeId, card_id: NodeId, timer_id: TimerId) -> Self {
        Self {
            trigger_id,
            card_id,
            timer_id,
            disclosure: Disclosure::new(card_id, false),
            intent: HoverIntent::new(card_id, timer_id, 300, 150),
            content_scroll: ScrollModel::new(card_id, Size::default(), Size::default()),
            pointer_inside_trigger: false,
            pointer_inside_card_or_gap: false,
            trigger_focused: false,
            card_focused: false,
            disabled: false,
            popup_options: PopupOptions::default(),
        }
    }

    pub fn with_delays(mut self, open_delay_ms: u64, close_delay_ms: u64) -> Self {
        self.intent = HoverIntent::new(self.card_id, self.timer_id, open_delay_ms, close_delay_ms);
        self
    }

    pub fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        let _ = self.set_disabled(disabled);
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let had_focus = self.is_focus_within();
            self.pointer_inside_trigger = false;
            self.pointer_inside_card_or_gap = false;
            self.trigger_focused = false;
            self.card_focused = false;
            let mut eff = self.intent.cancel();
            eff.extend(self.disclosure.close());
            if had_focus {
                eff.push(Effect::ClearFocus);
            }
            eff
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

    pub const fn is_trigger_focused(&self) -> bool {
        self.trigger_focused
    }

    pub const fn is_card_focused(&self) -> bool {
        self.card_focused
    }

    pub const fn is_focus_within(&self) -> bool {
        self.trigger_focused || self.card_focused
    }

    pub const fn is_hovered(&self) -> bool {
        self.pointer_inside_trigger || self.pointer_inside_card_or_gap
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn card_id(&self) -> NodeId {
        self.card_id
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_opening(&self) -> bool {
        self.intent.is_opening()
    }

    /// Open immediately, for example when the trigger button is activated.
    pub fn open(&mut self) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let mut effects = self.intent.cancel();
        if !self.is_open() {
            let _ = self.content_scroll.scroll_to(0.0, 0.0);
        }
        effects.extend(self.disclosure.open());
        effects
    }

    /// Synchronize scroll bounds after layout of the card's body.
    pub fn set_content_heights(&mut self, viewport: f64, content: f64) {
        let _ = self.content_scroll.set_sizes(
            Size {
                width: 0.0,
                height: viewport,
            },
            Size {
                width: 0.0,
                height: content,
            },
        );
    }

    pub fn content_scroll_offset(&self) -> f64 {
        self.content_scroll.offset_y()
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        card_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, card_size, viewport, self.popup_options)
    }

    pub fn set_trigger_focused(&mut self, focused: bool) -> Vec<Effect> {
        if (self.disabled && focused) || self.trigger_focused == focused {
            return Vec::new();
        }
        self.trigger_focused = focused;
        if focused {
            self.open()
        } else if !self.card_focused && !self.is_hovered() {
            let mut eff = self.intent.cancel();
            eff.extend(self.disclosure.close());
            eff
        } else {
            Vec::new()
        }
    }

    pub fn set_card_focused(&mut self, focused: bool) -> Vec<Effect> {
        if (self.disabled && focused) || self.card_focused == focused {
            return Vec::new();
        }
        self.card_focused = focused;
        if focused {
            self.intent.cancel()
        } else if !self.trigger_focused && !self.is_hovered() {
            let mut eff = self.intent.cancel();
            eff.extend(self.disclosure.close());
            eff
        } else {
            Vec::new()
        }
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        let was_open = self.is_open();
        self.pointer_inside_card_or_gap = false;
        let mut eff = self.intent.cancel();
        eff.extend(self.disclosure.close());
        if restore_focus {
            if was_open || self.card_focused {
                self.card_focused = false;
                self.trigger_focused = true;
                eff.push(Effect::SetFocus(self.trigger_id));
            }
        } else if was_open {
            self.card_focused = false;
            self.trigger_focused = false;
        }
        eff
    }

    fn apply_transition(&mut self, tr: HoverTransition, mut eff: Vec<Effect>) -> Vec<Effect> {
        match tr {
            HoverTransition::ShouldOpen => eff.extend(self.open()),
            HoverTransition::ShouldClose if !self.is_focus_within() => {
                self.pointer_inside_card_or_gap = false;
                eff.extend(self.disclosure.close());
            }
            HoverTransition::ShouldClose | HoverTransition::None => {}
        }
        eff
    }

    fn handle_window_blur(&mut self) -> Vec<Effect> {
        let was_card_focused = self.card_focused;
        self.pointer_inside_trigger = false;
        self.pointer_inside_card_or_gap = false;
        self.card_focused = false;
        let mut eff = self.intent.cancel();
        eff.extend(self.disclosure.close());
        if was_card_focused {
            eff.push(Effect::ClearFocus);
        }
        eff
    }

    /// Handle hover, dismissal and timers using the current trigger and popup bounds.
    /// Forward wheel events targeted at the card or its descendants.
    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        trigger_rect: Rect,
        card_rect: Option<Rect>,
    ) -> Vec<Effect> {
        if self.disabled {
            return match event {
                InputEvent::WindowFocused(false) => self.handle_window_blur(),
                _ => Vec::new(),
            };
        }

        match event {
            InputEvent::PointerMoved { position, .. } => {
                let was_hovered = self.is_hovered();
                let is_open = self.is_open();
                self.pointer_inside_trigger = trigger_rect.contains(*position);
                self.pointer_inside_card_or_gap = is_open
                    && card_rect.is_some_and(|card| {
                        card.contains(*position)
                            || HoverIntent::contains_vertical_gap(trigger_rect, card, *position)
                    });
                let (transition, effects) = match (was_hovered, self.is_hovered()) {
                    (false, true) => self.intent.pointer_enter(is_open, now, None),
                    (true, false) => self.intent.pointer_leave(is_open, now, None),
                    _ => return Vec::new(),
                };
                self.apply_transition(transition, effects)
            }
            InputEvent::TimerFired(tid) => {
                let tr = self.intent.handle_timer(*tid, now, None);
                self.apply_transition(tr, Vec::new())
            }
            InputEvent::PointerWheel { delta_y, .. } if self.is_open() => {
                self.content_scroll.scroll_by(0.0, -*delta_y)
            }
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } if self.is_open() => {
                if !trigger_rect.contains(*position)
                    && !card_rect.is_some_and(|r| r.contains(*position))
                {
                    self.close(false)
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                self.pointer_inside_card_or_gap = false;
                let mut eff = self.intent.cancel();
                eff.extend(self.disclosure.close());
                if self.card_focused {
                    self.card_focused = false;
                    self.trigger_focused = true;
                    eff.push(Effect::SetFocus(self.trigger_id));
                }
                eff
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if self.is_open()
                    && self.is_focus_within()
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && !modifiers.meta =>
            {
                let page = self.content_scroll.viewport().height;
                let step = 40.0_f64.min(page);
                match key {
                    Key::ArrowUp => self.content_scroll.scroll_by(0.0, -step),
                    Key::ArrowDown => self.content_scroll.scroll_by(0.0, step),
                    Key::PageUp => self.content_scroll.scroll_by(0.0, -page),
                    Key::PageDown => self.content_scroll.scroll_by(0.0, page),
                    Key::Home => self.content_scroll.scroll_to(0.0, 0.0),
                    Key::End => self
                        .content_scroll
                        .scroll_to(0.0, self.content_scroll.max_scroll_y()),
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.handle_window_blur(),
            _ => Vec::new(),
        }
    }

    pub fn trigger_semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::Button, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_expanded(self.is_open());
        if self.is_open() {
            trig = trig.with_controls([self.card_id]);
        }
        trig
    }

    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.card_id, Role::Dialog, label)
                .with_bounds(bounds)
                .with_modal(false)
        })
    }

    pub fn semantics_node_labelled(
        &self,
        title_id: NodeId,
        description_id: NodeId,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.card_id, Role::Dialog, "")
                .with_bounds(bounds)
                .with_modal(false)
                .with_labelled_by([title_id])
                .with_described_by([description_id])
                .with_children(children)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Point, PopupAlign, PopupSide, SemanticsTree, audit_semantics_tree,
    };

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn hover_card_keeps_open_across_the_corridor_and_closes_on_leave() {
        let mut hc = HoverCard::new(NodeId(1), NodeId(2), TimerId(7)).with_delays(250, 150);
        let trig = rect(100.0, 20.0, 80.0, 24.0);
        let card = rect(100.0, 50.0, 260.0, 140.0);

        // Hover trigger schedules 250ms open timer without resetting on micro-moves inside trigger.
        let e1 = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 140.0, y: 32.0 },
                target: Some(NodeId(1)),
            },
            Timestamp(0),
            trig,
            None,
        );
        assert_eq!(
            e1,
            vec![Effect::ScheduleTimer {
                id: TimerId(7),
                delay_ms: 250
            }]
        );
        assert!(hc.is_hovered());
        let micro = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 145.0, y: 34.0 },
                target: Some(NodeId(1)),
            },
            Timestamp(120),
            trig,
            None,
        );
        assert!(micro.is_empty());

        // Timer fires at 250ms -> opens card.
        let open = hc.handle_event(
            &InputEvent::TimerFired(TimerId(7)),
            Timestamp(250),
            trig,
            Some(card),
        );
        assert!(hc.is_open());
        assert!(open.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));

        // Move diagonally through the gap between trigger and card.
        let corridor = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 195.0, y: 47.0 },
                target: None,
            },
            Timestamp(270),
            trig,
            Some(card),
        );
        assert!(corridor.is_empty());
        assert!(hc.is_open());

        // Enter card body -> stays open.
        let in_card = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 200.0, y: 80.0 },
                target: Some(NodeId(2)),
            },
            Timestamp(290),
            trig,
            Some(card),
        );
        assert!(in_card.is_empty());
        assert!(hc.is_hovered());
        assert!(hc.is_open());

        let reverse = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 195.0, y: 47.0 },
                target: None,
            },
            Timestamp(300),
            trig,
            Some(card),
        );
        assert!(reverse.is_empty());
        assert!(hc.is_hovered());

        // Leave both trigger and card -> schedules 150ms close timer ONCE; moving outside does not reset it.
        let leave = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 10.0, y: 10.0 },
                target: None,
            },
            Timestamp(310),
            trig,
            Some(card),
        );
        assert_eq!(
            leave,
            vec![Effect::ScheduleTimer {
                id: TimerId(7),
                delay_ms: 150
            }]
        );
        assert!(
            hc.handle_event(
                &InputEvent::PointerMoved {
                    position: Point { x: 12.0, y: 12.0 },
                    target: None,
                },
                Timestamp(380),
                trig,
                Some(card),
            )
            .is_empty()
        );
        assert!(hc.is_open());

        // Timer fires -> closes card.
        let closed = hc.handle_event(
            &InputEvent::TimerFired(TimerId(7)),
            Timestamp(460),
            trig,
            Some(card),
        );
        assert!(!hc.is_open());
        assert!(!hc.is_hovered());
        assert!(closed.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false
        }));
    }

    #[test]
    fn hover_card_keyboard_focus_keeps_open_across_trigger_and_card_and_closes_when_both_blur() {
        let mut hc = HoverCard::new(NodeId(1), NodeId(2), TimerId(7)).with_delays(250, 150);
        let trig = rect(100.0, 20.0, 80.0, 24.0);
        let card = rect(100.0, 50.0, 260.0, 140.0);

        // Pending hover timer is cancelled and card opens immediately (0ms) on trigger focus.
        hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 140.0, y: 32.0 },
                target: Some(NodeId(1)),
            },
            Timestamp(0),
            trig,
            None,
        );
        let open = hc.set_trigger_focused(true);
        assert!(hc.is_open());
        assert!(hc.is_trigger_focused());
        assert!(hc.is_focus_within());
        assert!(open.contains(&Effect::CancelTimer(TimerId(7))));
        assert!(open.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));

        // Leaving hover while focused does NOT close the card (even after close timer fires!).
        let leave = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 10.0, y: 10.0 },
                target: None,
            },
            Timestamp(50),
            trig,
            Some(card),
        );
        assert!(leave.contains(&Effect::ScheduleTimer {
            id: TimerId(7),
            delay_ms: 150
        }));
        let timer = hc.handle_event(
            &InputEvent::TimerFired(TimerId(7)),
            Timestamp(200),
            trig,
            Some(card),
        );
        assert!(timer.is_empty());
        assert!(hc.is_open());

        // Moving focus into the card before blurring trigger keeps card open seamlessly.
        let enter_card = hc.set_card_focused(true);
        assert!(enter_card.is_empty());
        assert!(hc.is_card_focused());
        let blur_trig = hc.set_trigger_focused(false);
        assert!(blur_trig.is_empty());
        assert!(!hc.is_trigger_focused());
        assert!(hc.is_focus_within());
        assert!(hc.is_open());

        // Tabbing past the card blurs card_focused -> closes cleanly (non-modal, not trapped).
        let blur_card = hc.set_card_focused(false);
        assert!(!hc.is_card_focused());
        assert!(!hc.is_focus_within());
        assert!(!hc.is_open());
        assert!(blur_card.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false
        }));
    }

    #[test]
    fn hover_card_escape_dismisses_and_restores_focus_from_card_only() {
        let mut hc = HoverCard::new(NodeId(10), NodeId(11), TimerId(8)).with_delays(250, 150);
        let trig = rect(100.0, 20.0, 80.0, 24.0);
        let card = rect(100.0, 50.0, 260.0, 140.0);

        // 1. Focus on trigger -> Ctrl+Escape ignored -> plain Escape closes while keeping trigger focus without SetFocus.
        hc.set_trigger_focused(true);
        assert!(hc.is_open());
        let chord = hc.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
            Timestamp(10),
            trig,
            Some(card),
        );
        assert!(chord.is_empty());
        assert!(hc.is_open());

        let esc_on_trig = hc.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(20),
            trig,
            Some(card),
        );
        assert!(!hc.is_open());
        assert!(hc.is_trigger_focused());
        assert!(!esc_on_trig.contains(&Effect::SetFocus(NodeId(10))));
        assert!(esc_on_trig.contains(&Effect::OpenChanged {
            target: NodeId(11),
            open: false
        }));

        // 2. Focus moves into card -> Escape closes AND restores focus to trigger!
        let _ = hc.set_trigger_focused(false);
        let _ = hc.set_trigger_focused(true);
        let _ = hc.set_card_focused(true);
        let _ = hc.set_trigger_focused(false);
        assert!(hc.is_open());
        assert!(hc.is_card_focused());

        let esc_on_card = hc.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(30),
            trig,
            Some(card),
        );
        assert!(!hc.is_open());
        assert!(!hc.is_card_focused());
        assert!(hc.is_trigger_focused());
        assert!(esc_on_card.contains(&Effect::SetFocus(NodeId(10))));
        assert!(esc_on_card.contains(&Effect::OpenChanged {
            target: NodeId(11),
            open: false
        }));
    }

    #[test]
    fn hover_card_outside_click_window_blur_and_disabled_behave_cleanly() {
        let mut hc = HoverCard::new(NodeId(20), NodeId(21), TimerId(9)).with_delays(250, 150);
        let trig = rect(100.0, 20.0, 80.0, 24.0);
        let card = rect(100.0, 50.0, 260.0, 140.0);

        // Outside primary pointer down closes without stealing focus; inside card/trigger stays open.
        hc.set_trigger_focused(true);
        hc.set_card_focused(true);
        hc.set_trigger_focused(false);
        assert!(
            hc.handle_event(
                &InputEvent::PointerDown {
                    position: Point { x: 150.0, y: 100.0 },
                    button: PointerButton::Primary,
                    target: Some(NodeId(21)),
                },
                Timestamp(10),
                trig,
                Some(card),
            )
            .is_empty()
        );
        assert!(hc.is_open());

        let outside_click = hc.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 10.0, y: 10.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(99)),
            },
            Timestamp(20),
            trig,
            Some(card),
        );
        assert!(!hc.is_open());
        assert!(!hc.is_focus_within());
        assert!(!outside_click.contains(&Effect::SetFocus(NodeId(20))));
        assert!(outside_click.contains(&Effect::OpenChanged {
            target: NodeId(21),
            open: false
        }));

        // WindowFocused(false) cancels pending open timer so stale TimerFired cannot open later.
        let sched = hc.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 140.0, y: 32.0 },
                target: Some(NodeId(20)),
            },
            Timestamp(30),
            trig,
            None,
        );
        assert!(sched.contains(&Effect::ScheduleTimer {
            id: TimerId(9),
            delay_ms: 250
        }));
        let blur = hc.handle_event(&InputEvent::WindowFocused(false), Timestamp(60), trig, None);
        assert!(blur.contains(&Effect::CancelTimer(TimerId(9))));
        assert!(!hc.is_hovered());
        let stale_timer = hc.handle_event(
            &InputEvent::TimerFired(TimerId(9)),
            Timestamp(280),
            trig,
            None,
        );
        assert!(stale_timer.is_empty());
        assert!(!hc.is_open());

        // WindowFocused(false) closes open card and emits ClearFocus if card was focused.
        hc.set_trigger_focused(true);
        hc.set_card_focused(true);
        hc.set_trigger_focused(false);
        let close_on_blur = hc.handle_event(
            &InputEvent::WindowFocused(false),
            Timestamp(300),
            trig,
            Some(card),
        );
        assert!(!hc.is_open());
        assert!(!hc.is_card_focused());
        assert!(close_on_blur.contains(&Effect::ClearFocus));
        assert!(close_on_blur.contains(&Effect::OpenChanged {
            target: NodeId(21),
            open: false
        }));

        // Disabled blocks hover & focus, and set_disabled(true) closes open card & clears state.
        let dis = HoverCard::new(NodeId(30), NodeId(31), TimerId(10)).with_disabled(true);
        assert!(dis.is_disabled());
        let mut dis_mut = dis;
        assert!(dis_mut.set_trigger_focused(true).is_empty());
        assert!(dis_mut.set_card_focused(true).is_empty());
        assert!(
            dis_mut
                .handle_event(
                    &InputEvent::PointerMoved {
                        position: Point { x: 140.0, y: 32.0 },
                        target: Some(NodeId(30)),
                    },
                    Timestamp(310),
                    trig,
                    None,
                )
                .is_empty()
        );
        assert!(!dis_mut.is_open());

        let dis_eff = dis_mut.set_disabled(false);
        assert!(dis_eff.contains(&Effect::RequestRedraw));
        dis_mut.set_trigger_focused(true);
        assert!(dis_mut.is_open());
        let close_dis = dis_mut.set_disabled(true);
        assert!(!dis_mut.is_open());
        assert!(!dis_mut.is_focus_within());
        assert!(close_dis.contains(&Effect::ClearFocus));
        assert!(close_dis.contains(&Effect::OpenChanged {
            target: NodeId(31),
            open: false
        }));
    }

    #[test]
    fn hover_card_trigger_and_labelled_semantics_pass_aria_audit_closed_and_open() {
        let root_id = NodeId(1);
        let trigger_id = NodeId(40);
        let card_id = NodeId(41);
        let title_id = NodeId(42);
        let desc_id = NodeId(43);
        let action_id = NodeId(44);

        let mut hc = HoverCard::new(trigger_id, card_id, TimerId(11)).with_popup_options(
            PopupOptions::default()
                .with_side(PopupSide::Top)
                .with_align(PopupAlign::End),
        );
        let pos = hc.compute_popup_rect(
            rect(200.0, 300.0, 100.0, 32.0),
            Size {
                width: 320.0,
                height: 150.0,
            },
            Size {
                width: 800.0,
                height: 600.0,
            },
        );
        assert_eq!(pos.side, PopupSide::Top);

        let trig_bounds = rect(100.0, 40.0, 96.0, 32.0);
        let card_bounds = rect(100.0, 78.0, 320.0, 150.0);

        // Closed state: Role::Button, expanded=false, no controls, no card node.
        let closed_trig = hc.trigger_semantics_node("@uicraft", trig_bounds);
        assert_eq!(closed_trig.role, Role::Button);
        assert_eq!(closed_trig.expanded, Some(false));
        assert!(!closed_trig.disabled);
        assert!(closed_trig.controls.is_empty());
        assert!(
            hc.semantics_node_labelled(
                title_id,
                desc_id,
                card_bounds,
                [title_id, desc_id, action_id],
            )
            .is_none()
        );
        let mut closed_tree = SemanticsTree::new(root_id);
        closed_tree
            .push(SemanticsNode::new(root_id, Role::Window, "Root").with_children([trigger_id]));
        closed_tree.push(closed_trig);
        assert!(audit_semantics_tree(&closed_tree).is_empty());

        // Open state: expanded=true, controls=[card_id], non-modal Role::Dialog with labelled_by/described_by.
        hc.set_trigger_focused(true);
        let open_trig = hc.trigger_semantics_node("@uicraft", trig_bounds);
        assert_eq!(open_trig.expanded, Some(true));
        assert_eq!(open_trig.controls, [card_id]);
        let card_node = hc
            .semantics_node_labelled(
                title_id,
                desc_id,
                card_bounds,
                [title_id, desc_id, action_id],
            )
            .unwrap();
        assert_eq!(card_node.role, Role::Dialog);
        assert!(!card_node.modal);
        assert_eq!(card_node.labelled_by, [title_id]);
        assert_eq!(card_node.described_by, [desc_id]);
        assert_eq!(card_node.children, [title_id, desc_id, action_id]);

        let mut open_tree = SemanticsTree::new(root_id);
        open_tree.push(
            SemanticsNode::new(root_id, Role::Window, "Root").with_children([trigger_id, card_id]),
        );
        open_tree.push(open_trig);
        open_tree.push(card_node);
        open_tree.push(SemanticsNode::new(title_id, Role::Heading, "UICraft").with_level(2));
        open_tree.push(SemanticsNode::new(
            desc_id,
            Role::Label,
            "Headless Rust UI primitives.",
        ));
        open_tree.push(SemanticsNode::new(action_id, Role::Button, "Follow"));
        let violations = audit_semantics_tree(&open_tree);
        assert!(
            violations.is_empty(),
            "HoverCard ARIA violations: {violations:?}"
        );
    }
}
