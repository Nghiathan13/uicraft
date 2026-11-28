//! Neutral CopyButton recipe — copies text to OS clipboard and shows temporary checkmark feedback.
//! Spec: `h=32 · font=12 · lh=16 · pad=8x12 · r=8 · icon=16 · gap=8`.
//! Installed via `uicraft add copy-button`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub const COPY_ICON_SVG: &str = r#"<svg viewBox="0 0 16 16"><path d="M5 5h8v9H5zM3 11V3h8"/></svg>"#;
pub const CHECK_ICON_SVG: &str = r#"<svg viewBox="0 0 16 16"><path d="M3 8.5l3.2 3.2L13 5"/></svg>"#;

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
        if fired == self.timer_id && !self.is_copied(now) {
            self.copied_until = None;
            return true;
        }
        false
    }
}

pub fn copy_button_part(
    button: &Button,
    copied: bool,
    label: &'static str,
    copied_label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = *tokens;
    let active_label = if copied { copied_label } else { label };
    let icon = SvgIcon::parse(if copied { CHECK_ICON_SVG } else { COPY_ICON_SVG }).ok();
    let disabled = button.is_disabled();

    PartSpec::new(button.id())
        .layout(layout)
        .interactive(!disabled)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, button.is_pressed())
                .with_flag(PartStateFlags::SELECTED, copied)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(button.semantics_node(active_label, Rect::default()))
        .style(tokens.interactive_style())
        .render_slot(move |cx, rect, state| {
            let fg = if disabled || state.flags.contains(PartStateFlags::DISABLED) {
                t.fg_disabled
            } else if copied {
                t.success
            } else {
                t.fg
            };
            let icon_sz = t.icon_size as f64;
            if active_label.is_empty() {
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
