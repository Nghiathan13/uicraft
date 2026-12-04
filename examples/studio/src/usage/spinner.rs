use uicraft::prelude::*;
use uicraft_components::{button::button_part, spinner::spinner_visual_part, tokens::GeistTokens};

pub const LOAD_MS: u64 = 1_800;
const FRAME_MS: u64 = 16;
const TURN_MS: u64 = 960;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Ready,
    Loading(Timestamp),
    Complete,
    Canceled,
}

pub struct SpinnerPreview {
    pub run: Button,
    stage: Stage,
    phase_turns: f32,
    reduced_motion: bool,
    frame_timer: TimerId,
    complete_timer: TimerId,
}

impl SpinnerPreview {
    pub fn new(run: NodeId, frame_timer: TimerId, complete_timer: TimerId) -> Self {
        Self {
            run: Button::new(run),
            stage: Stage::Ready,
            phase_turns: 0.0,
            reduced_motion: false,
            frame_timer,
            complete_timer,
        }
    }

    pub fn visual_state(&self) -> PartState {
        PartState::new().with_progress(self.phase_turns)
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.stage, Stage::Loading(_))
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) -> Vec<Effect> {
        if self.reduced_motion == reduced {
            return Vec::new();
        }
        self.reduced_motion = reduced;
        if !self.is_loading() {
            return Vec::new();
        }
        if reduced {
            self.phase_turns = 0.0;
            vec![Effect::CancelTimer(self.frame_timer), Effect::RequestRedraw]
        } else {
            vec![self.schedule_frame()]
        }
    }

    pub fn hide(&mut self) -> Vec<Effect> {
        if self.is_loading() {
            self.finish(Stage::Ready)
        } else {
            self.stage = Stage::Ready;
            Vec::new()
        }
    }

    fn schedule_frame(&self) -> Effect {
        Effect::ScheduleTimer {
            id: self.frame_timer,
            delay_ms: FRAME_MS,
        }
    }

    fn finish(&mut self, stage: Stage) -> Vec<Effect> {
        self.stage = stage;
        self.phase_turns = 0.0;
        vec![
            Effect::CancelTimer(self.frame_timer),
            Effect::CancelTimer(self.complete_timer),
            Effect::RequestRedraw,
        ]
    }

    fn status(&self) -> &'static str {
        match self.stage {
            Stage::Ready => "Ready to load models.",
            Stage::Loading(_) => "Loading model list…",
            Stage::Complete => "Model list loaded.",
            Stage::Canceled => "Model loading canceled.",
        }
    }

    // Forward button and timer events from the host, then apply the returned effects.
    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if let InputEvent::TimerFired(timer) = event {
            let Stage::Loading(started) = self.stage else {
                return Vec::new();
            };
            if *timer == self.complete_timer {
                return self.finish(Stage::Complete);
            }
            if *timer == self.frame_timer && !self.reduced_motion {
                let elapsed = now.0.saturating_sub(started.0);
                self.phase_turns = (elapsed % TURN_MS) as f32 / TURN_MS as f32;
                return vec![self.schedule_frame(), Effect::RequestRedraw];
            }
            return Vec::new();
        }

        let mut effects = self.run.handle_event(event);
        if effects.contains(&Effect::Activated(self.run.id())) {
            if self.is_loading() {
                effects.extend(self.finish(Stage::Canceled));
            } else {
                self.stage = Stage::Loading(now);
                effects.push(Effect::ScheduleTimer {
                    id: self.complete_timer,
                    delay_ms: LOAD_MS,
                });
                if !self.reduced_motion {
                    effects.push(self.schedule_frame());
                }
            }
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &SpinnerPreview,
    [icon, status]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(224.0);
    let size = f64::from(tokens.icon_size.max(12.0));
    let row = size.max(f64::from(tokens.line_height));
    let gap = f64::from(tokens.gap);
    let button_height = f64::from(tokens.ctrl_height);
    let frame = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - row - gap - button_height) * 0.5).max(0.0),
        width,
        height: row,
    };
    if preview.is_loading() {
        tree.add_overlay(
            spinner_visual_part(icon, size as f32, preview.phase_turns, tokens).z_index(1),
            Rect {
                y: frame.y + (row - size) * 0.5,
                width: size,
                height: size,
                ..frame
            },
        );
    }
    let message = preview.status();
    let text = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay(
        PartSpec::new(status)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status, Role::Status, message)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, message, text)),
        Rect {
            x: frame.x + size + gap,
            width: (frame.width - size - gap).max(0.0),
            ..frame
        },
    );
    let width = width.min(120.0);
    tree.add_overlay(
        button_part(
            &preview.run,
            if preview.is_loading() {
                "Cancel load"
            } else {
                "Load models"
            },
            tokens.control_layout(width as f32),
            tokens,
        )
        .z_index(1),
        Rect {
            y: frame.y + row + gap,
            width,
            height: button_height,
            ..frame
        },
    );
}
