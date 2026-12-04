use uicraft::prelude::*;
use uicraft_components::{
    avatar::avatar_part,
    button::button_part,
    card::card_part,
    skeleton::{skeleton_circle_part, skeleton_part},
    tokens::GeistTokens,
};

pub const LOAD_MS: u64 = 1_600;
const NAME: &str = "Mai Nguyễn";
const OCCUPATION: &str = "Design systems engineer";

pub struct SkeletonPreview {
    pub reload: Button,
    loading: bool,
    timer: TimerId,
}

impl SkeletonPreview {
    pub fn new(reload: NodeId, timer: TimerId) -> Self {
        Self {
            reload: Button::new(reload),
            loading: false,
            timer,
        }
    }

    pub fn start(&mut self) -> Vec<Effect> {
        self.loading = true;
        vec![
            Effect::ScheduleTimer {
                id: self.timer,
                delay_ms: LOAD_MS,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn hide(&mut self) -> Vec<Effect> {
        if std::mem::take(&mut self.loading) {
            vec![Effect::CancelTimer(self.timer)]
        } else {
            Vec::new()
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if matches!(event, InputEvent::TimerFired(timer) if *timer == self.timer)
            && std::mem::take(&mut self.loading)
        {
            return vec![Effect::RequestRedraw];
        }
        let mut effects = self.reload.handle_event(event);
        if effects.contains(&Effect::Activated(self.reload.id())) {
            effects.extend(self.start());
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &SkeletonPreview,
    [region, avatar, name, occupation, status]: [NodeId; 5],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(286.0);
    let size = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let pad_x = f64::from(tokens.pad_x);
    let height = size.max(line * 2.0) + f64::from(tokens.pad_y) * 2.0;
    let total = height + line + size + gap * 2.0;
    let frame = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - total) * 0.5).max(0.0),
        width,
        height,
    };
    tree.add_overlay(
        card_part(region, Default::default(), tokens)
            .z_index(1)
            .semantics(
                SemanticsNode::new(region, Role::Region, "Profile").with_busy(preview.loading),
            ),
        frame,
    );

    let circle = Rect {
        x: frame.x + pad_x,
        y: frame.y + (height - size) * 0.5,
        width: size,
        height: size,
    };
    let text_x = circle.x + circle.width + gap;
    let text_width = (frame.x + frame.width - pad_x - text_x).max(0.0);
    let title = Rect {
        x: text_x,
        y: frame.y + (height - 2.0 * line) * 0.5,
        width: text_width.min(100.0),
        height: line,
    };
    let detail = Rect {
        y: title.y + line,
        width: text_width.min(160.0),
        ..title
    };
    if preview.loading {
        tree.add_overlay_child(
            region,
            skeleton_circle_part(avatar, size as f32, 0.0, tokens),
            circle,
        );
    } else {
        let contact = Avatar::new(avatar, NAME, None::<String>).with_decorative(true);
        tree.add_overlay_child(region, avatar_part(&contact, tokens), circle);
    }
    for (id, text, rect, color) in [
        (name, NAME, title, tokens.fg),
        (occupation, OCCUPATION, detail, tokens.fg_muted),
    ] {
        let part = if preview.loading {
            skeleton_part(id, rect.width as f32, rect.height as f32, 0.0, tokens)
        } else {
            let style = tokens.control_text(color).overflow(TextOverflow::Ellipsis);
            PartSpec::new(id)
                .semantics(SemanticsNode::new(id, Role::Label, text))
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, text, style))
        };
        tree.add_overlay_child(region, part, rect);
    }

    let message = if preview.loading {
        "Loading profile…"
    } else {
        "Profile loaded."
    };
    let status_bounds = Rect {
        y: frame.y + frame.height + gap,
        height: line,
        ..frame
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
            .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, message, style)),
        status_bounds,
    );
    let button_width = width.min(120.0);
    tree.add_overlay(
        button_part(
            &preview.reload,
            "Reload profile",
            tokens.control_layout(button_width as f32),
            tokens,
        )
        .z_index(1),
        Rect {
            y: status_bounds.y + line + gap,
            width: button_width,
            height: size,
            ..frame
        },
    );
}
