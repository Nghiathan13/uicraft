use uicraft::prelude::*;
use uicraft_components::{button::button_part, progress::progress_part, tokens::GeistTokens};

pub const LABEL: &str = "Model export";
pub const PREPARATION_MS: u64 = 800;
pub const STEP_MS: u64 = 320;
pub const TOTAL_STEPS: f64 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ready,
    Preparing,
    Exporting,
    Complete,
}

pub struct ProgressPreview {
    pub indicator: Progress,
    pub run: Button,
    phase: Phase,
    timer: TimerId,
}

impl ProgressPreview {
    pub fn new(indicator: NodeId, run: NodeId, timer: TimerId) -> Self {
        Self {
            indicator: Progress::determinate(indicator, 0.0, TOTAL_STEPS, 0.0),
            run: Button::new(run),
            phase: Phase::Ready,
            timer,
        }
    }

    pub fn status(&self) -> &'static str {
        match self.phase {
            Phase::Ready => "Ready to simulate a model export.",
            Phase::Preparing => "Preparing export…",
            Phase::Exporting => "Exporting model…",
            Phase::Complete => "Model export complete.",
        }
    }

    fn running(&self) -> bool {
        matches!(self.phase, Phase::Preparing | Phase::Exporting)
    }

    pub fn stop(&mut self) -> Vec<Effect> {
        if !self.running() {
            return Vec::new();
        }
        self.phase = Phase::Ready;
        let mut effects = self.indicator.set_value(Some(0.0));
        effects.push(Effect::CancelTimer(self.timer));
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if matches!(event, InputEvent::TimerFired(id) if *id == self.timer) {
            return self.tick();
        }
        let mut effects = self.run.handle_event(event);
        if effects.contains(&Effect::Activated(self.run.id())) {
            self.phase = Phase::Preparing;
            effects.extend(self.indicator.set_value(None));
            effects.push(Effect::ScheduleTimer {
                id: self.timer,
                delay_ms: PREPARATION_MS,
            });
        }
        effects
    }

    fn tick(&mut self) -> Vec<Effect> {
        let value = match self.phase {
            Phase::Preparing => {
                self.phase = Phase::Exporting;
                0.0
            }
            Phase::Exporting => self.indicator.value().unwrap_or(0.0) + 1.0,
            Phase::Ready | Phase::Complete => return Vec::new(),
        };
        let mut effects = self.indicator.set_value(Some(value));
        if value >= TOTAL_STEPS {
            self.phase = Phase::Complete;
        } else {
            effects.push(Effect::ScheduleTimer {
                id: self.timer,
                delay_ms: STEP_MS,
            });
        }
        effects
    }
}

// Forward the example button and timer events to the preview and apply its effects.
pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &ProgressPreview,
    [label, status]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(328.0);
    let line = f64::from(tokens.line_height);
    let control = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let bar_height = 8.0;
    let height = line * 2.0 + bar_height + control + 3.0 * gap;
    let header = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height: line,
    };
    let value = preview
        .indicator
        .fraction()
        .map(|fraction| format!("{}%", (fraction * 100.0).round() as u32));
    let text = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label)
            .z_index(1)
            .render_slot(move |cx, rect, _| {
                cx.draw_text_left_cow(rect, LABEL, text);
                if let Some(value) = &value {
                    cx.draw_text_right(rect, value, text);
                }
            }),
        header,
    );
    let bar = Rect {
        y: header.y + line + gap,
        height: bar_height,
        ..header
    };
    tree.add_overlay(
        progress_part(&preview.indicator, LABEL, Default::default(), tokens).z_index(1),
        bar,
    );
    let status_rect = Rect {
        y: bar.y + bar_height + gap,
        ..header
    };
    let message = preview.status();
    let muted = tokens.control_text(tokens.fg_muted);
    tree.add_overlay(
        PartSpec::new(status)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status, Role::Status, message)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, message, muted)),
        status_rect,
    );
    let button = Rect {
        y: status_rect.y + line + gap,
        width: width.min(140.0),
        height: control,
        ..header
    };
    tree.add_overlay(
        button_part(
            &preview.run,
            if preview.running() {
                "Restart export"
            } else {
                "Simulate export"
            },
            tokens.control_layout(button.width as f32),
            tokens,
        )
        .z_index(1),
        button,
    );
}
