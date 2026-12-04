use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    command::{handle_command_palette_event, mount_interactive_command_palette},
    tokens::GeistTokens,
};

pub const TRIGGER_LABEL: &str = "Open command palette";
pub const PALETTE_LABEL: &str = "Command palette";
pub const INPUT_LABEL: &str = "Search commands";
pub const INPUT_PLACEHOLDER: &str = "Type a command or search...";

pub fn create_command_palette(
    [palette, backdrop, input, listbox]: [NodeId; 4],
    [close, status, scrollbar]: [NodeId; 3],
    items: [NodeId; 8],
    platform: PlatformProfile,
    timer: TimerId,
) -> CommandPalette {
    CommandPalette::new(
        palette,
        backdrop,
        vec![
            CommandItem::new(items[0], "Open File")
                .with_keywords(["open", "document"])
                .with_group("File"),
            CommandItem::new(items[1], "Deploy to Production")
                .with_keywords(["publish", "release"])
                .with_group("Release")
                .with_disabled(true),
            CommandItem::new(items[2], "Toggle Sidebar")
                .with_keywords(["panel", "navigation"])
                .with_group("View"),
            CommandItem::new(items[3], "Zoom In")
                .with_keywords(["scale", "magnify"])
                .with_group("View"),
            CommandItem::new(items[4], "Switch Theme")
                .with_keywords(["dark", "light", "appearance"])
                .with_group("Settings"),
            CommandItem::new(items[5], "Keyboard Shortcuts")
                .with_keywords(["keybindings", "hotkeys"])
                .with_group("Settings"),
            CommandItem::new(items[6], "Open Settings")
                .with_keywords(["preferences", "config"])
                .with_group("Settings"),
            CommandItem::new(items[7], "Inspect Accessibility Tree")
                .with_keywords(["aria", "semantics", "audit"])
                .with_group("View"),
        ],
        platform,
        timer,
    )
    .with_input_id(input)
    .with_listbox_id(listbox)
    .with_controls(close, status, scrollbar)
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
    area: Rect,
    size: Size,
    tokens: &GeistTokens,
) {
    let bounds = Rect {
        x: area.x + (area.width - size.width).max(0.0) * 0.5,
        y: area.y + (area.height - size.height).max(0.0) * 0.5,
        width: size.width,
        height: size.height,
    };
    let trigger = button_part(
        trigger,
        TRIGGER_LABEL,
        tokens.control_layout(size.width as f32),
        tokens,
    );
    tree.add_overlay(trigger.z_index(1), bounds);
}

pub fn mount_palette(
    tree: &mut UnstyledTree,
    palette: &mut CommandPalette,
    listbox_id: NodeId,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_interactive_command_palette(
        tree,
        palette,
        listbox_id,
        PALETTE_LABEL,
        INPUT_LABEL,
        INPUT_PLACEHOLDER,
        viewport,
        tokens,
    );
}

// While open, route input only to the command palette and apply its focus effects.
pub fn handle_event(
    tree: &UnstyledTree,
    trigger: &mut Button,
    palette: &mut CommandPalette,
    event: &InputEvent,
    now: Timestamp,
    current_focus: Option<NodeId>,
) -> Vec<Effect> {
    if palette.is_open() {
        return handle_command_palette_event(tree, palette, event, now, current_focus);
    }
    let mut effects = palette.handle_event(event, now, current_focus);
    if palette.is_open() {
        return effects;
    }
    let trigger_effects = trigger.handle_event(event);
    let activated = trigger_effects.contains(&Effect::Activated(trigger.id()));
    effects.extend(trigger_effects);
    if activated {
        effects.extend(palette.open(Some(trigger.id())));
    }
    effects
}
