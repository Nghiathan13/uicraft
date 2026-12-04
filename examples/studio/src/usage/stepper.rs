use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    stepper::{measure_stepper_step_widths, mount_stepper},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Deployment setup";
pub const STEPS: [(&str, &str); 3] = [
    (
        "Account",
        "Confirm the maintainer identity and billing email.",
    ),
    (
        "Workspace",
        "Choose the cluster region and environment name.",
    ),
    ("Review", "Verify deployment settings before publishing."),
];

#[derive(Clone)]
pub struct StepperWidths {
    pub steps: Vec<f64>,
    pub prev: f64,
    pub next: f64,
}

pub fn create_stepper(
    nav_id: NodeId,
    step_ids: [NodeId; 3],
    prev_id: NodeId,
    next_id: NodeId,
) -> (Stepper, Button, Button) {
    let items = step_ids
        .into_iter()
        .zip(STEPS)
        .map(|(id, (title, _))| StepItem::new(id, title))
        .collect();
    let stepper = Stepper::new(nav_id, items, Orientation::Horizontal).with_linear(true);
    let prev = Button::new(prev_id).with_disabled(!stepper.can_prev());
    let next = Button::new(next_id).with_disabled(stepper.is_completed());
    (stepper, prev, next)
}

pub fn tab_order(stepper: &Stepper, prev: &Button, next: &Button) -> Vec<NodeId> {
    let mut stops = Vec::with_capacity(3);
    if let Some(step_id) = stepper.focus_stop() {
        stops.push(step_id);
    }
    if !prev.is_disabled() {
        stops.push(prev.id());
    }
    if !next.is_disabled() {
        stops.push(next.id());
    }
    stops
}

pub fn contains(stepper: &Stepper, prev: &Button, next: &Button, id: NodeId) -> bool {
    stepper.contains(id) || id == prev.id() || id == next.id()
}

pub fn set_focused(
    stepper: &mut Stepper,
    prev: &mut Button,
    next: &mut Button,
    target: Option<NodeId>,
) -> Vec<Effect> {
    let stepper_target = target.filter(|id| stepper.contains(*id));
    let mut effects = stepper.set_focused(stepper_target);
    effects.extend(prev.set_focused(target == Some(prev.id())));
    effects.extend(next.set_focused(target == Some(next.id())));
    effects
}

pub fn sync_buttons(stepper: &Stepper, prev: &mut Button, next: &mut Button) -> Vec<Effect> {
    let mut effects = prev.set_disabled(!stepper.can_prev());
    effects.extend(next.set_disabled(stepper.is_completed()));
    effects
}

pub fn handle_event(
    stepper: &mut Stepper,
    prev: &mut Button,
    next: &mut Button,
    event: &InputEvent,
) -> Vec<Effect> {
    let mut effects = match event {
        InputEvent::PointerDown { .. }
        | InputEvent::PointerUp { .. }
        | InputEvent::WindowFocused(false) => {
            let mut out = stepper.handle_event(event);
            out.extend(prev.handle_event(event));
            out.extend(next.handle_event(event));
            out
        }
        InputEvent::SemanticAction { target, .. } if *target == prev.id() => {
            prev.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if *target == next.id() => {
            next.handle_event(event)
        }
        InputEvent::SemanticAction { target, .. } if stepper.contains(*target) => {
            stepper.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if prev.is_focused() => {
            prev.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if next.is_focused() => {
            next.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if stepper.is_focused() => {
            stepper.handle_event(event)
        }
        _ => Vec::new(),
    };

    if effects.contains(&Effect::Activated(prev.id())) {
        effects.extend(stepper.prev_step());
    } else if effects.contains(&Effect::Activated(next.id())) {
        effects.extend(stepper.next_step());
    }
    effects.extend(sync_buttons(stepper, prev, next));
    effects
}

pub fn measure_widths(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> StepperWidths {
    let dummy = Stepper::new(
        NodeId(0),
        STEPS
            .iter()
            .enumerate()
            .map(|(i, (title, _))| StepItem::new(NodeId(i as u64 + 1), *title))
            .collect(),
        Orientation::Horizontal,
    );
    let steps = measure_stepper_step_widths(&dummy, tokens, engine, scale);
    let style = button_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let mut measure_button = |label: &str| {
        [PartStateFlags::NONE, PartStateFlags::DISABLED]
            .into_iter()
            .map(|flags| {
                let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                let text = TextStyle {
                    size: resolved.font_size.unwrap_or(tokens.font_size),
                    bold: resolved.font_bold.unwrap_or(false),
                    family: resolved.font_family.unwrap_or_default(),
                    weight: resolved.font_weight,
                    italic: resolved.font_italic.unwrap_or(false),
                    ..TextStyle::default()
                };
                let metrics = engine.measure_text_aligned(
                    label,
                    text,
                    resolved.text_align.unwrap_or(TextAlign::Center),
                    None,
                    scale,
                );
                let w = (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale;
                (w + 2.0 * f64::from(tokens.pad_x)).ceil()
            })
            .fold(0.0, f64::max)
    };
    StepperWidths {
        steps,
        prev: measure_button("Back").max(f64::from(tokens.ctrl_height) * 2.0),
        next: measure_button("Continue")
            .max(measure_button("Finish"))
            .max(f64::from(tokens.ctrl_height) * 2.25),
    }
}

pub fn mount_wizard(
    tree: &mut UnstyledTree,
    stepper: &Stepper,
    [prev, next]: [&Button; 2],
    [status_id, detail_id]: [NodeId; 2],
    area: Rect,
    widths: &StepperWidths,
    tokens: &GeistTokens,
) {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let ctrl_h = f64::from(tokens.ctrl_height);
    let connector_len = (gap * 2.5).max(16.0);
    let connectors_w = stepper.steps().len().saturating_sub(1) as f64 * connector_len;
    let natural_steps_w: f64 = widths.steps.iter().sum();
    let max_w = area.width.max(0.0);
    let fit = if natural_steps_w > 0.0 && natural_steps_w + connectors_w > max_w {
        ((max_w - connectors_w).max(0.0) / natural_steps_w).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let fitted_steps: Vec<f64> = widths.steps.iter().map(|w| w * fit).collect();
    let stepper_w = fitted_steps.iter().sum::<f64>() + connectors_w;
    let content_w = stepper_w.max(widths.prev + gap + widths.next).min(max_w);
    let total_h = line + gap + ctrl_h + gap + line + gap + ctrl_h;
    let x = area.x + ((area.width - content_w) * 0.5).max(0.0);
    let y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let status = if stepper.is_completed() {
        format!("All {} steps completed", stepper.steps().len())
    } else if let Some(active) = stepper.active_step() {
        if active.status == StepStatus::Error {
            format!(
                "Step {} of {} · {} (error)",
                stepper.active_index() + 1,
                stepper.steps().len(),
                active.title
            )
        } else {
            format!(
                "Step {} of {} · {}",
                stepper.active_index() + 1,
                stepper.steps().len(),
                active.title
            )
        }
    } else {
        "No steps".to_owned()
    };
    let status_text = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_left(rect, &status, status_text)),
        Rect {
            x,
            y,
            width: content_w,
            height: line,
        },
    );

    let stepper_y = y + line + gap;
    let _ = mount_stepper(
        tree,
        stepper,
        LABEL,
        Point { x, y: stepper_y },
        &fitted_steps,
        tokens,
    );

    let detail = if stepper.is_completed() {
        "All deployment steps verified and ready to launch."
    } else {
        STEPS
            .get(stepper.active_index())
            .map_or("", |(_, desc)| *desc)
    };
    let detail_text = tokens.control_text(tokens.fg_muted);
    let detail_y = stepper_y + ctrl_h + gap;
    tree.add_overlay(
        PartSpec::new(detail_id)
            .z_index(1)
            .semantics(SemanticsNode::new(detail_id, Role::Label, detail))
            .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, detail, detail_text)),
        Rect {
            x,
            y: detail_y,
            width: content_w,
            height: line,
        },
    );

    let btn_y = detail_y + line + gap;
    let prev_w = widths.prev.min(content_w);
    let next_w = widths.next.min((content_w - prev_w - gap).max(0.0));
    let next_label = if stepper.can_next() {
        "Continue"
    } else {
        "Finish"
    };
    tree.add_overlay(
        button_part(prev, "Back", tokens.control_layout(prev_w as f32), tokens).z_index(1),
        Rect {
            x,
            y: btn_y,
            width: prev_w,
            height: ctrl_h,
        },
    );
    tree.add_overlay(
        button_part(
            next,
            next_label,
            tokens.control_layout(next_w as f32),
            tokens,
        )
        .z_index(1),
        Rect {
            x: x + prev_w + gap,
            y: btn_y,
            width: next_w,
            height: ctrl_h,
        },
    );
}
