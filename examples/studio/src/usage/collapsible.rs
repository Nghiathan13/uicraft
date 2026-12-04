use uicraft::prelude::*;
use uicraft_components::{
    checkbox::checkbox_part,
    collapsible::{collapsible_panel_part, collapsible_trigger_for_panel_part},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Details";
pub const CONTROL_LABEL: &str = "Show timestamps";

pub fn create_collapsible([trigger, panel, checkbox]: [NodeId; 3]) -> (Collapsible, Checkbox) {
    (
        Collapsible::new(trigger, panel, true),
        Checkbox::new(checkbox, CheckedState::Checked),
    )
}

pub fn tab_order(disclosure: &Collapsible, check: &Checkbox) -> impl Iterator<Item = NodeId> {
    [
        (!disclosure.is_disabled()).then_some(disclosure.trigger_id()),
        (disclosure.is_open() && !check.is_disabled()).then_some(check.id()),
    ]
    .into_iter()
    .flatten()
}

pub fn contains(disclosure: &Collapsible, check: &Checkbox, id: NodeId) -> bool {
    id == disclosure.trigger_id() || (disclosure.is_open() && id == check.id())
}

pub fn set_focused(
    disclosure: &mut Collapsible,
    check: &mut Checkbox,
    target: Option<NodeId>,
) -> Vec<Effect> {
    let mut effects = disclosure.set_focused(target == Some(disclosure.trigger_id()));
    effects.extend(check.set_focused(disclosure.is_open() && target == Some(check.id())));
    effects
}

pub fn handle_event(
    disclosure: &mut Collapsible,
    check: &mut Checkbox,
    event: &InputEvent,
) -> Vec<Effect> {
    let panel_had_focus = check.is_focused();
    let mut effects = match event {
        InputEvent::PointerDown { .. }
        | InputEvent::PointerUp { .. }
        | InputEvent::WindowFocused(false) => {
            let mut effects = disclosure.handle_event(event);
            if disclosure.is_open() {
                effects.extend(check.handle_event(event));
            }
            effects
        }
        InputEvent::SemanticAction { target, .. }
            if disclosure.is_open() && *target == check.id() =>
        {
            check.handle_event(event)
        }
        InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. }
            if disclosure.is_open() && panel_had_focus =>
        {
            check.handle_event(event)
        }
        _ => disclosure.handle_event(event),
    };
    if panel_had_focus && !disclosure.is_open() {
        effects.extend(check.set_focused(false));
        effects.extend(disclosure.set_focused(true));
    }
    effects
}

// Include the checkbox in Tab order while the panel is visible.
pub fn mount_collapsible(
    tree: &mut UnstyledTree,
    disclosure: &Collapsible,
    check: &Checkbox,
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(280.0);
    let height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let panel_height = height + 2.0 * gap;
    let trigger = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height - gap - panel_height) * 0.5).max(0.0),
        width,
        height,
    };
    tree.add_overlay(
        collapsible_trigger_for_panel_part(
            disclosure,
            LABEL,
            tokens.control_layout(width as f32),
            tokens,
        )
        .z_index(1),
        trigger,
    );
    if let Some(panel) = collapsible_panel_part(disclosure, tokens) {
        let id = panel.id;
        let panel_bounds = Rect {
            y: trigger.y + height + gap,
            height: panel_height,
            ..trigger
        };
        tree.add_overlay(panel.z_index(1), panel_bounds);
        let row = Rect {
            x: panel_bounds.x + gap,
            y: panel_bounds.y + gap,
            width: (width - 2.0 * gap).max(0.0),
            height,
        };
        tree.add_overlay_child(
            id,
            checkbox_part(
                check,
                CONTROL_LABEL,
                tokens.control_layout(row.width as f32),
                tokens,
            ),
            row,
        );
    }
}
