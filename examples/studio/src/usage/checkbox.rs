use uicraft::prelude::*;
use uicraft_components::{
    checkbox::{checkbox_part, measure_checkbox_width as measure_control_width},
    tokens::GeistTokens,
};

pub const MASTER_LABEL: &str = "Select all";
pub const CHILD_LABELS: [&str; 2] = ["Auto-save", "Format on save"];
pub const DISABLED_LABEL: &str = "Read-only lock";

pub fn create_checkboxes([master, child1, child2, disabled]: [NodeId; 4]) -> [Checkbox; 4] {
    [
        Checkbox::new(master, CheckedState::Indeterminate),
        Checkbox::new(child1, CheckedState::Checked),
        Checkbox::new(child2, CheckedState::Unchecked),
        Checkbox::new(disabled, CheckedState::Unchecked).with_disabled(true),
    ]
}

pub fn measure_checkbox_width(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> f64 {
    [
        MASTER_LABEL,
        CHILD_LABELS[0],
        CHILD_LABELS[1],
        DISABLED_LABEL,
    ]
    .into_iter()
    .map(|label| measure_control_width(label, tokens, engine, scale))
    .fold(0.0, f64::max)
}

pub fn mount_checkboxes(
    tree: &mut UnstyledTree,
    checkboxes: &[Checkbox; 4],
    area: Rect,
    width: f64,
    tokens: &GeistTokens,
) {
    let [master, child1, child2, disabled] = checkboxes;
    let ctrl_h = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let row_w = width.min(area.width);
    let total_h = 4.0 * ctrl_h + 3.0 * gap;
    let start_x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    let row = |index: usize| Rect {
        x: start_x,
        y: start_y + index as f64 * (ctrl_h + gap),
        width: row_w,
        height: ctrl_h,
    };
    let layout = tokens.control_layout(row_w as f32);

    let mut master_part = checkbox_part(master, MASTER_LABEL, layout.clone(), tokens).z_index(1);
    if let Some(semantics) = master_part.semantics.take() {
        master_part = master_part.semantics(semantics.with_controls([child1.id(), child2.id()]));
    }
    tree.add_overlay(master_part, row(0));
    for (index, (checkbox, label)) in [
        (child1, CHILD_LABELS[0]),
        (child2, CHILD_LABELS[1]),
        (disabled, DISABLED_LABEL),
    ]
    .into_iter()
    .enumerate()
    {
        let part = checkbox_part(checkbox, label, layout.clone(), tokens).z_index(1);
        tree.add_overlay(part, row(index + 1));
    }
}

// Forward input to all checkboxes, then synchronize the tri-state master and child group.
pub fn handle_event(checkboxes: &mut [Checkbox; 4], event: &InputEvent) -> Vec<Effect> {
    let master_before = checkboxes[0].state();
    let child1_before = checkboxes[1].state();
    let child2_before = checkboxes[2].state();

    let mut effects = Vec::new();
    for checkbox in checkboxes.iter_mut() {
        effects.extend(checkbox.handle_event(event));
    }

    if checkboxes[0].state() != master_before {
        let next = checkboxes[0].state();
        effects.extend(checkboxes[1].set_state(next));
        effects.extend(checkboxes[2].set_state(next));
    } else if checkboxes[1].state() != child1_before || checkboxes[2].state() != child2_before {
        let next = match (checkboxes[1].is_checked(), checkboxes[2].is_checked()) {
            (true, true) => CheckedState::Checked,
            (false, false) => CheckedState::Unchecked,
            _ => CheckedState::Indeterminate,
        };
        effects.extend(checkboxes[0].set_state(next));
    }
    effects
}
