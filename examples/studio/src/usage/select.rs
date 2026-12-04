use uicraft::prelude::*;
use uicraft_components::{
    icons::LucideIcon,
    select::{
        mount_select_popup_with_icons, select_popup_content_width, select_trigger_label_size,
        select_trigger_part,
    },
    tokens::GeistTokens,
};

pub const LABEL: &str = "Renderer";

pub struct SelectSize {
    values: Vec<(NodeId, Size)>,
    placeholder: Size,
    pub popup_width: f64,
}

impl SelectSize {
    pub fn trigger_size(&self, select: &Select) -> Size {
        select
            .selected_id()
            .and_then(|id| self.values.iter().find(|(option, _)| *option == id))
            .map_or(self.placeholder, |(_, size)| *size)
    }
}

fn option_icon(select: &Select, id: NodeId) -> Option<LucideIcon> {
    match select
        .options()
        .iter()
        .find(|option| option.id == id)?
        .value
        .as_str()
    {
        "auto" => Some(LucideIcon::WandSparkles),
        "cpu" => Some(LucideIcon::Cpu),
        "gpu" => Some(LucideIcon::Gpu),
        _ => None,
    }
}

pub fn create_select(
    trigger: NodeId,
    popup: NodeId,
    options: [NodeId; 3],
    timer: TimerId,
) -> Select {
    Select::new(
        trigger,
        popup,
        options
            .into_iter()
            .zip([
                ("auto", "Automatic"),
                ("cpu", "CPU software renderer"),
                ("gpu", "GPU acceleration"),
            ])
            .map(|(id, (value, label))| SelectOption {
                id,
                value: value.into(),
                label: label.into(),
                disabled: false,
            }),
        Some(options[0]),
        timer,
    )
    .with_apg_behavior()
}

pub fn measure_select(
    select: &Select,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> SelectSize {
    SelectSize {
        values: select
            .options()
            .iter()
            .map(|option| {
                let size = select_trigger_label_size(&option.label, tokens, engine, scale);
                (option.id, size)
            })
            .collect(),
        placeholder: select_trigger_label_size(LABEL, tokens, engine, scale),
        popup_width: select_popup_content_width(select, tokens, engine, scale, |id| {
            option_icon(select, id).is_some()
        }),
    }
}

pub fn mount_trigger(
    tree: &mut UnstyledTree,
    select: &Select,
    label_id: NodeId,
    area: Rect,
    size: &SelectSize,
    tokens: &GeistTokens,
) {
    let trigger = size.trigger_size(select);
    let width = trigger.width.min(area.width);
    let gap = f64::from(tokens.gap);
    let height = f64::from(tokens.line_height);
    let label_bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + (area.height - trigger.height - height - gap).max(0.0) * 0.5,
        width,
        height,
    };
    let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg));
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .static_text(tokens.selectable_text(LABEL, style, TextAlign::Left)),
        label_bounds,
    );
    let bounds = Rect {
        y: label_bounds.y + height + gap,
        height: trigger.height,
        ..label_bounds
    };
    let part = select_trigger_part(
        select,
        select.trigger_id(),
        LABEL,
        tokens.control_layout(bounds.width as f32),
        tokens,
    );
    tree.add_overlay(part.z_index(1), bounds);
}

// Forward input to Select::handle_event. When the host changes focus, call set_trigger_focused.
pub fn mount_popup(
    tree: &mut UnstyledTree,
    select: &Select,
    popup_width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if let Some(trigger) = tree.bounds_of(select.trigger_id()) {
        mount_select_popup_with_icons(
            tree,
            select,
            trigger,
            trigger.width.max(popup_width),
            viewport,
            tokens,
            |id| option_icon(select, id).map(LucideIcon::icon),
        );
    }
}
