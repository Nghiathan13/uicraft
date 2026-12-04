//! Neutral CopyButton recipe — copies text to OS clipboard and shows temporary checkmark feedback.
//! Spec: `h=32 · font=12 · lh=16 · pad=8x12 · r=8 · icon=16 · gap=8`.
//! Installed via `uicraft add copy-button`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

pub const COPY_ICON_SVG: &str = LucideIcon::Copy.svg();
pub const CHECK_ICON_SVG: &str = LucideIcon::Check.svg();

#[derive(Debug, Clone, Copy)]
pub struct CopyButtonState {
    pub timer_id: TimerId,
    pub reset_delay_ms: u64,
    copied_until: Option<Timestamp>,
}

impl CopyButtonState {
    pub const fn new(timer_id: TimerId) -> Self {
        Self {
            timer_id,
            reset_delay_ms: 1500,
            copied_until: None,
        }
    }

    pub fn is_copied(&self, now: Timestamp) -> bool {
        self.copied_until.is_some_and(|until| now.0 < until.0)
    }

    pub fn trigger(&mut self, now: Timestamp, text: impl Into<String>) -> Vec<Effect> {
        self.copied_until = Some(Timestamp(now.0.saturating_add(self.reset_delay_ms)));
        vec![
            Effect::CopyToClipboard(text.into()),
            Effect::ScheduleTimer {
                id: self.timer_id,
                delay_ms: self.reset_delay_ms,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn on_timer(&mut self, fired: TimerId, now: Timestamp) -> bool {
        if fired == self.timer_id && self.copied_until.is_some_and(|until| now.0 >= until.0) {
            self.copied_until = None;
            return true;
        }
        false
    }

    /// Clear feedback and release its timer when the owning view is removed.
    pub fn reset(&mut self) -> Vec<Effect> {
        if self.copied_until.take().is_some() {
            vec![Effect::CancelTimer(self.timer_id), Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }
}

/// Pass the same label in both states to keep the action name stable, and use
/// a separate polite status message to confirm the copy.
pub fn copy_button_part(
    button: &Button,
    copied: bool,
    label: &'static str,
    copied_label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = tokens.clone();
    let active_label = if copied { copied_label } else { label };
    let icon_only = active_label.trim().is_empty();
    let name = if icon_only {
        "Copy to clipboard"
    } else {
        active_label
    };
    let icon = Some(
        if copied {
            LucideIcon::Check
        } else {
            LucideIcon::Copy
        }
        .icon(),
    );
    let disabled = button.is_disabled();

    PartSpec::new(button.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, button.is_pressed())
                .with_flag(PartStateFlags::SELECTED, copied)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(
            button
                .semantics_node(name, Rect::default())
                .with_focusable(!disabled),
        )
        .style(tokens.themed("copy_button", ThemeRole::Control))
        .render_slot(move |cx, rect, state| {
            let fg = if disabled || state.flags.contains(PartStateFlags::DISABLED) {
                t.fg_disabled
            } else if copied {
                t.success
            } else {
                t.fg
            };
            let icon_sz = t.icon_size as f64;
            if icon_only {
                if let Some(svg) = &icon {
                    cx.draw_svg(
                        Rect {
                            x: rect.x + ((rect.width - icon_sz) * 0.5).round(),
                            y: rect.y + ((rect.height - icon_sz) * 0.5).round(),
                            width: icon_sz,
                            height: icon_sz,
                        },
                        svg.clone(),
                        fg,
                    );
                }
            } else {
                let mut x = rect.x + t.pad_x as f64;
                if let Some(svg) = &icon {
                    cx.draw_svg(
                        Rect {
                            x,
                            y: rect.y + ((rect.height - icon_sz) * 0.5).round(),
                            width: icon_sz,
                            height: icon_sz,
                        },
                        svg.clone(),
                        fg,
                    );
                    x += icon_sz + t.gap as f64;
                }
                let lh = t.line_height as f64;
                cx.draw_text_left(
                    Rect {
                        x,
                        y: rect.y + ((rect.height - lh) * 0.5).round(),
                        width: (rect.x + rect.width - x - t.pad_x as f64).max(0.0),
                        height: lh,
                    },
                    active_label,
                    t.control_text(if copied { t.fg } else { fg }),
                );
            }
        })
}
