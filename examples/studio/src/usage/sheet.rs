use uicraft::behaviors::FocusItem;
use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    sheet::mount_sheet_overlay,
    tokens::GeistTokens,
};

pub const TRIGGER_LABEL: &str = "Open sheet";
pub const SHEET_TITLE: &str = "Workspace settings";
pub const SHEET_DESCRIPTION: &str =
    "Review workspace preferences and save or dismiss without leaving the current view.";
pub const CLOSE_LABEL: &str = "Close";
pub const ACTION_LABEL: &str = "Save changes";
pub const SHEET_WIDTH: f64 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetStatus {
    #[default]
    Ready,
    Saved,
    Dismissed,
}

impl SheetStatus {
    pub const fn text(self) -> &'static str {
        match self {
            Self::Ready => "Status: Ready",
            Self::Saved => "Status: Saved",
            Self::Dismissed => "Status: Dismissed",
        }
    }
}

pub fn create_sheet([sheet_id, backdrop_id, close_id, save_id]: [NodeId; 4]) -> Sheet {
    Sheet::new(
        sheet_id,
        SheetSide::Right,
        [FocusItem::enabled(close_id), FocusItem::enabled(save_id)],
    )
    .with_backdrop(backdrop_id)
    .with_close_button(close_id)
}

pub fn measure_trigger(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> Size {
    let resolved = button_style(tokens).resolve(&PartState::new());
    let style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..TextStyle::default()
    };
    let align = resolved.text_align.unwrap_or(TextAlign::Center);
    let pixel_scale = f64::from(scale.max(0.01));
    let width = engine
        .measure_text_aligned(TRIGGER_LABEL, style, align, None, scale)
        .width;
    let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
    Size {
        width: (width + 2.0 * f64::from(tokens.pad_x)).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

pub fn mount_trigger(
    tree: &mut UnstyledTree,
    trigger: &Button,
    status_id: NodeId,
    status: SheetStatus,
    area: Rect,
    size: Size,
    tokens: &GeistTokens,
) {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let total_h = size.height + gap + line;
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    let trigger_bounds = Rect {
        x: area.x + (area.width - size.width).max(0.0) * 0.5,
        y: top_y,
        width: size.width,
        height: size.height,
    };
    let trigger_part = button_part(
        trigger,
        TRIGGER_LABEL,
        tokens.control_layout(size.width as f32),
        tokens,
    );
    tree.add_overlay(trigger_part.z_index(1), trigger_bounds);

    let status_w = (area.width - 2.0 * f64::from(tokens.pad_x))
        .clamp(0.0, 240.0)
        .max(size.width.min(area.width));
    let status_bounds = Rect {
        x: area.x + (area.width - status_w).max(0.0) * 0.5,
        y: trigger_bounds.y + size.height + gap,
        width: status_w,
        height: line,
    };
    let status_text = status.text();
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status_text)
                    .with_live(LiveRegion::Polite),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status_text, status_style);
            }),
        status_bounds,
    );
}

pub fn mount_sheet(
    tree: &mut UnstyledTree,
    sheet: &Sheet,
    [title, description, close, action]: [NodeId; 4],
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_sheet_overlay(
        tree,
        sheet,
        title,
        description,
        close,
        action,
        SHEET_TITLE,
        SHEET_DESCRIPTION,
        CLOSE_LABEL,
        ACTION_LABEL,
        viewport,
        SHEET_WIDTH.min(viewport.width.max(0.0)),
        tokens,
    );
}

// While open, route input only to the sheet and drive spring ticks until settled.
#[allow(clippy::too_many_arguments)]
pub fn handle_event(
    trigger: &mut Button,
    sheet: &mut Sheet,
    save_id: NodeId,
    status: &mut SheetStatus,
    event: &InputEvent,
    now: Timestamp,
    panel: Rect,
    anim_timer: TimerId,
) -> Vec<Effect> {
    if matches!(event, InputEvent::TimerFired(id) if *id == anim_timer) {
        let mut effects = Vec::new();
        if sheet.tick(now) {
            effects.push(Effect::RequestRedraw);
        }
        if !sheet.is_settled() {
            effects.push(Effect::ScheduleTimer {
                id: anim_timer,
                delay_ms: 16,
            });
        }
        return effects;
    }
    if sheet.is_open() {
        let mut effects = sheet.handle_event(event, now, panel);
        if effects.contains(&Effect::Activated(save_id)) {
            *status = SheetStatus::Saved;
            effects.extend(sheet.close(now));
        } else if !sheet.is_open() {
            *status = SheetStatus::Dismissed;
        }
        if !sheet.is_settled() {
            effects.push(Effect::ScheduleTimer {
                id: anim_timer,
                delay_ms: 16,
            });
        }
        return effects;
    }
    let mut effects = trigger.handle_event(event);
    if effects.contains(&Effect::Activated(trigger.id())) {
        effects.extend(sheet.open(Some(trigger.id()), now));
        if !sheet.is_settled() {
            effects.push(Effect::ScheduleTimer {
                id: anim_timer,
                delay_ms: 16,
            });
        }
    }
    effects
}
