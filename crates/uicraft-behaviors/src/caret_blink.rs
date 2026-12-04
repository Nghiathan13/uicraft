//! Timer-driven caret visibility shared by text editors.
//!
//! Spec: Win32 GetCaretBlinkTime (visibility toggle interval in milliseconds)

use crate::{Effect, InputEvent, TimerId};

/// Blink state shared by text editors. The host owns the timer and sends its events back.
#[derive(Debug, Clone)]
pub struct CaretBlink {
    timer: Option<TimerId>,
    interval_ms: u64,
    visible: bool,
    suspended: bool,
}

impl Default for CaretBlink {
    fn default() -> Self {
        Self::new()
    }
}

impl CaretBlink {
    pub const DEFAULT_INTERVAL_MS: u64 = 530;

    pub const fn new() -> Self {
        Self {
            timer: None,
            interval_ms: Self::DEFAULT_INTERVAL_MS,
            visible: false,
            suspended: false,
        }
    }

    pub fn with_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.timer = Some(timer);
        self.interval_ms = interval_ms.max(100);
        self
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Show the caret and start a fresh interval after a focus, edit or navigation change.
    pub fn restart(&mut self, effects: &mut Vec<Effect>) {
        if self.suspended {
            return;
        }
        if !self.visible && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        self.visible = true;
        self.schedule(effects);
    }

    pub fn stop(&mut self, effects: &mut Vec<Effect>) {
        self.suspended = false;
        self.hide(effects);
    }

    fn hide(&mut self, effects: &mut Vec<Effect>) {
        self.visible = false;
        if let Some(id) = self.timer {
            effects.push(Effect::CancelTimer(id));
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, focused: bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        match event {
            InputEvent::WindowFocused(false) if focused && !self.suspended => {
                self.suspended = true;
                self.hide(&mut effects);
                effects.push(Effect::RequestRedraw);
            }
            InputEvent::WindowFocused(true) if self.suspended => {
                self.suspended = false;
                if focused {
                    self.restart(&mut effects);
                }
            }
            InputEvent::TimerFired(id) if focused && !self.suspended && self.timer == Some(*id) => {
                self.visible = !self.visible;
                self.schedule(&mut effects);
                effects.push(Effect::RequestRedraw);
            }
            _ => {}
        }
        effects
    }

    fn schedule(&self, effects: &mut Vec<Effect>) {
        if let Some(id) = self.timer {
            effects.push(Effect::ScheduleTimer {
                id,
                delay_ms: self.interval_ms,
            });
        }
    }
}
