use uicraft::prelude::*;
use uicraft_components::{
    copy_button::{CopyButtonState, copy_button_part},
    tokens::GeistTokens,
};

pub const COMMAND: &str = "uicraft add button";
const ACTION: &str = "Copy command";
const COPIED_MESSAGE: &str = "Command copied.";

pub struct CopyPreview {
    pub button: Button,
    feedback: CopyButtonState,
    check_visible: bool,
    confirmed: bool,
}

impl CopyPreview {
    pub fn new(button: NodeId, timer: TimerId) -> Self {
        Self {
            button: Button::new(button),
            feedback: CopyButtonState::new(timer),
            check_visible: false,
            confirmed: false,
        }
    }

    pub fn hide(&mut self) -> Vec<Effect> {
        self.check_visible = false;
        self.confirmed = false;
        self.feedback.reset()
    }

    // Apply the returned effects in the app runtime to write the clipboard.
    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if let InputEvent::TimerFired(timer) = event {
            if self.feedback.on_timer(*timer, now) {
                self.check_visible = false;
                return vec![Effect::RequestRedraw];
            }
            return Vec::new();
        }
        let mut effects = self.button.handle_event(event);
        if effects.contains(&Effect::Activated(self.button.id())) {
            effects.extend(self.feedback.trigger(now, COMMAND));
            self.check_visible = self.feedback.is_copied(now);
            self.confirmed = true;
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &CopyPreview,
    [source, status]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(282.0);
    let control = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let height = 2.0 * control + line + 2.0 * gap;
    let code = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height: control,
    };
    let style = tokens
        .control_text(tokens.fg)
        .family(FontFamily::Monospace)
        .overflow(TextOverflow::Ellipsis);
    let pad = f64::from(tokens.pad_x);
    tree.add_overlay(
        PartSpec::new(source)
            .z_index(1)
            .semantics(SemanticsNode::new(source, Role::Label, COMMAND))
            .style(
                Style::new().base(
                    BoxStyle::new()
                        .bg(tokens.surface)
                        .border(1.0, tokens.border)
                        .radius(tokens.radius_ctrl),
                ),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_left_cow(
                    Rect {
                        x: rect.x + pad,
                        width: (rect.width - 2.0 * pad).max(0.0),
                        ..rect
                    },
                    COMMAND,
                    style,
                );
            }),
        code,
    );
    let button_width = width.min(138.0);
    let mut button = copy_button_part(
        &preview.button,
        preview.check_visible,
        ACTION,
        ACTION,
        tokens.control_layout(button_width as f32),
        tokens,
    );
    if let Some(node) = &mut button.semantics {
        node.described_by.push(source);
        node.controls.push(status);
    }
    let action = Rect {
        y: code.y + control + gap,
        width: button_width,
        ..code
    };
    tree.add_overlay(button.z_index(1), action);
    let message = if preview.confirmed {
        COPIED_MESSAGE
    } else {
        ""
    };
    let style = tokens.control_text(tokens.fg_muted);
    tree.add_overlay(
        PartSpec::new(status)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status, Role::Status, message)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                if !message.is_empty() {
                    cx.draw_text_left_cow(rect, message, style);
                }
            }),
        Rect {
            y: action.y + control + gap,
            height: line,
            ..code
        },
    );
}
