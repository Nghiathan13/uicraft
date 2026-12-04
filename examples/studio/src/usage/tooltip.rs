use uicraft::{behaviors::SkipDelayGroup, prelude::*};
use uicraft_components::{
    toggle::{measure_toggle_width, toggle_part},
    tokens::GeistTokens,
    tooltip::{measure_tooltip_size_for_viewport, mount_tooltip},
};

pub const LABELS: [&str; 2] = ["Bold", "Italic"];
pub const TOOLTIP_TEXTS: [&str; 2] = if cfg!(target_os = "macos") {
    ["Toggle bold (⌘B)", "Toggle italic (⌘I)"]
} else {
    ["Toggle bold (Ctrl+B)", "Toggle italic (Ctrl+I)"]
};
pub const OPEN_DELAY_MS: u64 = 300;
pub const CLOSE_DELAY_MS: u64 = 120;
pub const SKIP_DELAY_WINDOW_MS: u64 = 400;

pub fn create_tooltips(
    trigger_ids: [NodeId; 2],
    tooltip_ids: [NodeId; 2],
    timer_ids: [TimerId; 2],
) -> ([ToggleButton; 2], [Tooltip; 2], SkipDelayGroup) {
    (
        trigger_ids.map(|id| ToggleButton::new(id, false)),
        [
            Tooltip::new(
                trigger_ids[0],
                tooltip_ids[0],
                timer_ids[0],
                OPEN_DELAY_MS,
                CLOSE_DELAY_MS,
            ),
            Tooltip::new(
                trigger_ids[1],
                tooltip_ids[1],
                timer_ids[1],
                OPEN_DELAY_MS,
                CLOSE_DELAY_MS,
            ),
        ],
        SkipDelayGroup::new(SKIP_DELAY_WINDOW_MS),
    )
}

pub fn measure_triggers(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> [Size; 2] {
    LABELS.map(|label| Size {
        width: measure_toggle_width(label, tokens, engine, scale),
        height: f64::from(tokens.ctrl_height),
    })
}

pub fn measure_tooltips(
    tooltips: &[Tooltip; 2],
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
    viewport: Size,
) -> [Size; 2] {
    std::array::from_fn(|i| {
        measure_tooltip_size_for_viewport(
            &tooltips[i],
            TOOLTIP_TEXTS[i],
            tokens,
            engine,
            scale,
            viewport,
        )
    })
}

pub fn mount_triggers(
    tree: &mut UnstyledTree,
    triggers: &[ToggleButton; 2],
    tooltips: &[Tooltip; 2],
    area: Rect,
    sizes: [Size; 2],
    tokens: &GeistTokens,
) {
    let gap = f64::from(tokens.gap);
    let fit = ((area.width - gap).max(0.0) / (sizes[0].width + sizes[1].width).max(1.0)).min(1.0);
    let widths = [sizes[0].width * fit, sizes[1].width * fit];
    let row_w = widths[0] + gap + widths[1];
    let mut x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let y = area.y + ((area.height - sizes[0].height) * 0.5).max(0.0);

    for (((button, tooltip), label), (width, size)) in triggers
        .iter()
        .zip(tooltips.iter())
        .zip(LABELS)
        .zip(widths.into_iter().zip(sizes))
    {
        let rect = Rect {
            x,
            y,
            width,
            height: size.height,
        };
        let mut part =
            toggle_part(button, label, tokens.control_layout(width as f32), tokens).z_index(1);
        part = part.semantics(tooltip.attach_described_by(button.semantics_node(label, rect)));
        tree.add_overlay(part, rect);
        x += width + gap;
    }
}

pub fn mount_tooltips(
    tree: &mut UnstyledTree,
    tooltips: &[Tooltip; 2],
    sizes: [Size; 2],
    viewport: Size,
    tokens: &GeistTokens,
) {
    for ((tooltip, text), size) in tooltips.iter().zip(TOOLTIP_TEXTS).zip(sizes) {
        let Some(anchor) = tree.bounds_of(tooltip.trigger_id()) else {
            continue;
        };
        mount_tooltip(
            tree,
            tooltip,
            tooltip.tooltip_id(),
            text,
            anchor,
            size,
            viewport,
            tokens,
        );
    }
}

pub fn handle_event(
    tree: &UnstyledTree,
    triggers: &mut [ToggleButton; 2],
    tooltips: &mut [Tooltip; 2],
    group: &mut SkipDelayGroup,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    for trigger in triggers.iter_mut() {
        effects.extend(trigger.handle_event(event));
    }
    effects.extend(Tooltip::handle_group_event(
        tooltips,
        event,
        now,
        group,
        |tooltip| {
            tree.bounds_of(tooltip.trigger_id())
                .zip(tree.bounds_of(tooltip.tooltip_id()))
        },
    ));
    effects
}

pub fn handle_shortcut(
    triggers: &mut [ToggleButton; 2],
    event: &InputEvent,
    platform: PlatformProfile,
) -> Option<Vec<Effect>> {
    let InputEvent::KeyDown {
        key: Key::Character(text),
        modifiers,
        repeat,
    } = event
    else {
        return None;
    };
    let index = ["b", "i"]
        .iter()
        .position(|name| text.eq_ignore_ascii_case(name))?;
    let key = Key::Character(text.clone());
    if !KeyChord::primary(key.clone()).matches(&key, *modifiers, platform) {
        return None;
    }
    Some(if *repeat {
        Vec::new()
    } else {
        triggers[index].toggle()
    })
}
