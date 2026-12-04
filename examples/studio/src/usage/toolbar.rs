use uicraft::prelude::*;
use uicraft_components::{
    tokens::GeistTokens,
    toolbar::{toolbar_button_part, toolbar_button_width, toolbar_container_part},
};

pub const LABEL: &str = "Text size";
pub const BUTTONS: [&str; 3] = ["Smaller", "Reset", "Larger"];
pub const DEFAULT_SIZE: u8 = 16;
const MIN_SIZE: u8 = 12;
const MAX_SIZE: u8 = 26;
const STEP: u8 = 2;

pub fn create_toolbar(ids: [NodeId; 3]) -> Toolbar {
    Toolbar::horizontal(ids)
}

pub fn handle_toolbar(
    toolbar: &mut Toolbar,
    [smaller, reset, larger]: [NodeId; 3],
    size: &mut u8,
    event: &InputEvent,
) -> Vec<Effect> {
    let mut effects = toolbar.handle_event(event);
    let previous = *size;
    for effect in &effects {
        if let Effect::Activated(id) = effect {
            if *id == smaller {
                *size = size.saturating_sub(STEP).max(MIN_SIZE);
            } else if *id == larger {
                *size = size.saturating_add(STEP).min(MAX_SIZE);
            } else if *id == reset {
                *size = DEFAULT_SIZE;
            }
        }
    }
    if *size != previous {
        effects.push(Effect::RequestRedraw);
    }
    effects
}

pub fn measure_items(tokens: &GeistTokens, text: &mut TextEngine, scale: f32) -> [f64; 3] {
    BUTTONS.map(|label| toolbar_button_width(label, tokens, text, scale))
}

pub fn mount_toolbar(
    tree: &mut UnstyledTree,
    toolbar: &Toolbar,
    [toolbar_id, sample_id]: [NodeId; 2],
    area: Rect,
    widths: [f64; 3],
    size: u8,
    tokens: &GeistTokens,
) {
    let gap = f64::from(tokens.gap);
    let width = widths.iter().sum::<f64>() + 2.0 * gap;
    let height = f64::from(tokens.ctrl_height);
    let sample_height = f64::from(MAX_SIZE) * 1.25;
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height - gap - sample_height) * 0.5).max(0.0),
        width,
        height,
    };
    tree.add_overlay(
        toolbar_container_part(toolbar, toolbar_id, LABEL).z_index(1),
        bounds,
    );
    let mut x = bounds.x;
    for ((item, label), width) in toolbar.items().iter().zip(BUTTONS).zip(widths) {
        let item_bounds = Rect { x, width, ..bounds };
        let part = toolbar_button_part(
            toolbar,
            item.id,
            label,
            tokens.control_layout(width as f32),
            tokens,
        );
        tree.add_overlay_child(toolbar_id, part, item_bounds);
        x += width + gap;
    }

    let caption = format!("Sample text · {size} px");
    let text_style = TextStyle {
        size: f32::from(size),
        line_height: Some(1.25),
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg)
    };
    tree.add_overlay(
        PartSpec::new(sample_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(sample_id, Role::Status, caption.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_centered(rect, &caption, text_style)),
        Rect {
            y: bounds.y + height + gap,
            height: sample_height,
            ..area
        },
    );
}
