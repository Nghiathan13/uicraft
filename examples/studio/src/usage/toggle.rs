use uicraft::prelude::*;
use uicraft_components::{
    toggle::{measure_toggle_width as measure_control_width, toggle_part},
    tokens::GeistTokens,
};

pub const TOGGLE_LABEL: &str = "Word wrap";
pub const TOGGLE_DISABLED_LABEL: &str = "Read-only";

#[derive(Clone, Copy)]
pub struct TogglePreviewWidths {
    pub enabled: f64,
    pub disabled: f64,
}

pub fn create_toggles(enabled_id: NodeId, disabled_id: NodeId) -> [ToggleButton; 2] {
    [
        ToggleButton::new(enabled_id, false),
        ToggleButton::new(disabled_id, false).with_disabled(true),
    ]
}

pub fn measure_toggle_widths(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> TogglePreviewWidths {
    TogglePreviewWidths {
        enabled: measure_control_width(TOGGLE_LABEL, tokens, engine, scale),
        disabled: measure_control_width(TOGGLE_DISABLED_LABEL, tokens, engine, scale),
    }
}

pub fn mount_toggles(
    tree: &mut UnstyledTree,
    toggle: &ToggleButton,
    disabled_toggle: &ToggleButton,
    area: Rect,
    widths: TogglePreviewWidths,
    tokens: &GeistTokens,
) {
    let height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap).min(area.width);
    let fit = ((area.width - gap) / (widths.enabled + widths.disabled)).clamp(0.0, 1.0);
    let enabled_width = widths.enabled * fit;
    let disabled_width = widths.disabled * fit;
    let enabled_bounds = Rect {
        x: area.x + (area.width - enabled_width - gap - disabled_width) * 0.5,
        y: area.y + (area.height - height) * 0.5,
        width: enabled_width,
        height,
    };
    let disabled_bounds = Rect {
        x: enabled_bounds.x + enabled_width + gap,
        width: disabled_width,
        ..enabled_bounds
    };
    for (control, label, bounds) in [
        (toggle, TOGGLE_LABEL, enabled_bounds),
        (disabled_toggle, TOGGLE_DISABLED_LABEL, disabled_bounds),
    ] {
        let layout = tokens.control_layout(bounds.width as f32);
        let part = toggle_part(control, label, layout, tokens).z_index(1);
        tree.add_overlay(part, bounds);
    }
}

// Forward input to ToggleButton::handle_event while keeping its label constant per WAI-ARIA APG.
pub fn handle_event(
    toggle: &mut ToggleButton,
    disabled_toggle: &mut ToggleButton,
    event: &InputEvent,
) -> Vec<Effect> {
    let mut effects = toggle.handle_event(event);
    effects.extend(disabled_toggle.handle_event(event));
    effects
}
