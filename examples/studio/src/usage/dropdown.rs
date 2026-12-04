use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    dropdown::{
        dropdown_menu_width, dropdown_trigger_part, dropdown_trigger_size, handle_dropdown_event,
        mount_dropdown_menu,
    },
    tokens::GeistTokens,
};

pub const TRIGGER_LABEL: &str = "Actions";
pub const MENU_LABEL: &str = "Actions";
pub const ITEMS: [(&str, bool); 4] = [
    ("Edit", false),
    ("Duplicate", false),
    ("Archive", true),
    ("Delete", false),
];

#[derive(Clone, Copy)]
pub struct DropdownSize {
    pub trigger: Size,
    pub menu_width: f64,
}

pub fn status_text(last_action: Option<&'static str>) -> Cow<'static, str> {
    match last_action {
        Some(action) => format!("Last action: {action}").into(),
        None => "Last action: None".into(),
    }
}

pub fn create_dropdown(
    trigger: NodeId,
    menu: NodeId,
    items: [NodeId; 4],
    timer: TimerId,
) -> Dropdown {
    Dropdown::new(
        trigger,
        menu,
        items
            .into_iter()
            .zip(ITEMS)
            .map(|(id, (label, disabled))| DropdownItem {
                id,
                label: label.to_owned(),
                disabled,
            }),
        timer,
    )
}

pub fn measure_dropdown(
    dropdown: &Dropdown,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> DropdownSize {
    DropdownSize {
        trigger: dropdown_trigger_size(TRIGGER_LABEL, tokens, engine, scale),
        menu_width: dropdown_menu_width(dropdown, tokens, engine, scale),
    }
}

pub fn mount_trigger(
    tree: &mut UnstyledTree,
    dropdown: &Dropdown,
    status_id: NodeId,
    last_action: Option<&'static str>,
    area: Rect,
    size: DropdownSize,
    tokens: &GeistTokens,
) {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let total_h = size.trigger.height + gap + line;
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    let trigger_bounds = Rect {
        x: area.x + (area.width - size.trigger.width).max(0.0) * 0.5,
        y: top_y,
        width: size.trigger.width,
        height: size.trigger.height,
    };
    let part = dropdown_trigger_part(
        dropdown,
        dropdown.trigger_id(),
        TRIGGER_LABEL,
        tokens.control_layout(size.trigger.width as f32),
        tokens,
    );
    tree.add_overlay(part.z_index(1), trigger_bounds);

    let status_w = (area.width - 2.0 * f64::from(tokens.pad_x))
        .clamp(0.0, 240.0)
        .max(size.trigger.width.min(area.width));
    let status_bounds = Rect {
        x: area.x + (area.width - status_w).max(0.0) * 0.5,
        y: trigger_bounds.y + size.trigger.height + gap,
        width: status_w,
        height: line,
    };
    let status = status_text(last_action);
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status.clone(), status_style);
            }),
        status_bounds,
    );
}

pub fn mount_menu(
    tree: &mut UnstyledTree,
    dropdown: &Dropdown,
    menu_width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if let Some(trigger) = tree.bounds_of(dropdown.trigger_id()) {
        mount_dropdown_menu(
            tree,
            dropdown,
            MENU_LABEL,
            trigger,
            trigger.width.max(menu_width),
            viewport,
            tokens,
        );
    }
}

pub fn handle_event(
    tree: &UnstyledTree,
    dropdown: &mut Dropdown,
    item_ids: [NodeId; 4],
    last_action: &mut Option<&'static str>,
    event: &InputEvent,
    now: Timestamp,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    let effects = handle_dropdown_event(tree, dropdown, event, now, tokens);
    for effect in &effects {
        if let Effect::Activated(id) = *effect
            && let Some(idx) = item_ids.iter().position(|item_id| *item_id == id)
            && !ITEMS[idx].1
        {
            *last_action = Some(ITEMS[idx].0);
        }
    }
    effects
}
