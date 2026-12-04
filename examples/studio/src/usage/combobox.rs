use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_behaviors::PressBehavior;
use uicraft_components::{
    combobox::{
        combobox_input_part_labelled, combobox_tag_part, measure_combobox_popup_width,
        measure_combobox_tag_width, mount_combobox_popup,
    },
    tokens::GeistTokens,
};

pub const LABEL: &str = "UI primitives";
pub const POPUP_LABEL: &str = "UI primitives";
pub const PLACEHOLDER: &str = "Filter primitives...";
pub const OPTIONS: [(&str, bool); 5] = [
    ("RovingFocus", false),
    ("SafePolygon", false),
    ("FocusVisible", false),
    ("LegacyDrag", true),
    ("CrossContainerDnd", false),
];

#[derive(Clone)]
pub struct ComboboxMetrics {
    pub input_width: f64,
    pub popup_width: f64,
    pub tag_widths: Vec<(NodeId, f64)>,
}

impl ComboboxMetrics {
    pub fn tag_width(&self, item_id: NodeId) -> f64 {
        self.tag_widths
            .iter()
            .find(|(id, _)| *id == item_id)
            .map_or(112.0, |(_, w)| *w)
    }
}

pub fn create_combobox(input_id: NodeId, popup_id: NodeId, item_ids: [NodeId; 5]) -> Combobox {
    let items = item_ids
        .into_iter()
        .zip(OPTIONS)
        .map(|(id, (label, disabled))| ComboboxItem {
            id,
            label: label.to_owned(),
            disabled,
        })
        .collect();
    Combobox::new_multi(input_id, popup_id, items)
}

pub fn tag_id_for(combo: &Combobox, item_id: NodeId, tag_ids: [NodeId; 5]) -> Option<NodeId> {
    combo
        .items()
        .iter()
        .position(|item| item.id == item_id)
        .and_then(|idx| tag_ids.get(idx).copied())
}

pub fn item_id_for_tag(combo: &Combobox, tag_id: NodeId, tag_ids: [NodeId; 5]) -> Option<NodeId> {
    tag_ids
        .iter()
        .position(|&id| id == tag_id)
        .and_then(|idx| combo.items().get(idx).map(|item| item.id))
}

pub fn active_tag_ids(combo: &Combobox, tag_ids: [NodeId; 5]) -> Vec<NodeId> {
    combo
        .selected_ids()
        .into_iter()
        .filter_map(|item_id| tag_id_for(combo, item_id, tag_ids))
        .collect()
}

pub fn status_text(combo: &Combobox) -> Cow<'static, str> {
    let labels: Vec<&str> = combo
        .selected_items()
        .into_iter()
        .map(|item| item.label.as_str())
        .collect();
    if labels.is_empty() {
        Cow::Borrowed("Selected (0): None")
    } else {
        Cow::Owned(format!(
            "Selected ({}): {}",
            labels.len(),
            labels.join(", ")
        ))
    }
}

pub fn measure_combobox(
    combo: &Combobox,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> ComboboxMetrics {
    let popup_width = measure_combobox_popup_width(combo, tokens, engine, scale);
    let tag_widths = combo
        .items()
        .iter()
        .map(|item| {
            (
                item.id,
                measure_combobox_tag_width(&item.label, tokens, engine, scale),
            )
        })
        .collect();
    ComboboxMetrics {
        input_width: popup_width.max(320.0),
        popup_width,
        tag_widths,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_combobox_preview(
    tree: &mut UnstyledTree,
    combo: &Combobox,
    [label_id, status_id]: [NodeId; 2],
    tag_ids: [NodeId; 5],
    pressed_tag: Option<NodeId>,
    area: Rect,
    metrics: &ComboboxMetrics,
    tokens: &GeistTokens,
) {
    let line_h = f64::from(tokens.line_height);
    let row_h = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let row_gap = gap * 0.5;
    let box_w = metrics.input_width.min(area.width).max(0.0);

    let mut chip_x = 0.0;
    let mut chip_y = 0.0;
    let mut chips = Vec::new();
    for item in combo.selected_items() {
        let Some(tag_id) = tag_id_for(combo, item.id, tag_ids) else {
            continue;
        };
        let chip_w = metrics.tag_width(item.id).min(box_w);
        if chip_x > 0.0 && chip_x + chip_w > box_w {
            chip_x = 0.0;
            chip_y += row_h + row_gap;
        }
        chips.push((
            tag_id,
            &item.label,
            Rect {
                x: chip_x,
                y: chip_y,
                width: chip_w,
                height: row_h,
            },
        ));
        chip_x += chip_w + gap;
    }

    let chips_h = if chips.is_empty() {
        0.0
    } else {
        chip_y + row_h + gap
    };
    let total_h = line_h + gap + chips_h + row_h + gap + line_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let label_rect = Rect {
        x,
        y: start_y,
        width: box_w,
        height: line_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let chips_top = label_rect.y + line_h + gap;
    for (tag_id, label, mut rect) in chips {
        rect.x += x;
        rect.y += chips_top;
        let part = combobox_tag_part(
            tag_id,
            label,
            combo.is_disabled(),
            pressed_tag == Some(tag_id),
            tokens.control_layout(rect.width as f32),
            tokens,
        )
        .z_index(1);
        tree.add_overlay(part, rect);
    }

    let input_rect = Rect {
        x,
        y: chips_top + chips_h,
        width: box_w,
        height: row_h,
    };
    let input_part = combobox_input_part_labelled(
        combo,
        LABEL,
        Some(label_id),
        PLACEHOLDER,
        tokens.control_layout(box_w as f32),
        tokens,
    )
    .z_index(1);
    tree.add_overlay(input_part, input_rect);

    let status = status_text(combo);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(box_w);
    let status_w = box_w.max(420.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: input_rect.y + row_h + gap,
        width: status_w,
        height: line_h,
    };
    let status_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status.clone(), status_style);
            }),
        status_rect,
    );
}

pub fn mount_popup(
    tree: &mut UnstyledTree,
    combo: &Combobox,
    popup_width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if let Some(input_rect) = tree.bounds_of(combo.input_id()) {
        mount_combobox_popup(
            tree,
            combo,
            POPUP_LABEL,
            input_rect,
            input_rect.width.max(popup_width),
            viewport,
            tokens,
        );
    }
}

fn finish_tag_activation(
    combo: &mut Combobox,
    tag_ids: [NodeId; 5],
    mut effects: Vec<Effect>,
) -> Vec<Effect> {
    let activated_item = effects.iter().find_map(|effect| match effect {
        Effect::Activated(tag_id) => item_id_for_tag(combo, *tag_id, tag_ids),
        _ => None,
    });
    if let Some(item_id) = activated_item {
        effects.extend(combo.remove_tag(item_id));
        effects.extend(combo.set_input_focused(true));
    }
    effects
}

pub fn handle_event(
    combo: &mut Combobox,
    tag_ids: [NodeId; 5],
    tag_press: &mut PressBehavior,
    focused_node: Option<NodeId>,
    event: &InputEvent,
) -> Vec<Effect> {
    if combo.is_disabled() {
        if matches!(event, InputEvent::WindowFocused(false)) {
            let mut effects = tag_press.cancel();
            effects.extend(combo.handle_event(event));
            return effects;
        }
        return combo.handle_event(event);
    }

    let is_active_tag =
        |id| item_id_for_tag(combo, id, tag_ids).is_some_and(|item_id| combo.is_selected(item_id));

    match event {
        InputEvent::PointerDown {
            button: PointerButton::Primary,
            target: Some(tag_id),
            ..
        } if is_active_tag(*tag_id) => {
            let mut effects = combo.set_input_focused(false);
            effects.push(Effect::SetFocus(*tag_id));
            tag_press.pointer_down_into(PointerButton::Primary, Some(*tag_id), &mut effects);
            effects
        }
        InputEvent::PointerUp { button, target, .. } if tag_press.pressed().is_some() => {
            let effects = tag_press.pointer_up(*button, *target);
            finish_tag_activation(combo, tag_ids, effects)
        }
        InputEvent::KeyDown {
            key,
            repeat,
            modifiers,
        } if focused_node.is_some_and(is_active_tag)
            && !modifiers.ctrl
            && !modifiers.alt
            && !modifiers.meta =>
        {
            let tag_id = focused_node.expect("checked above");
            if matches!(key, Key::Enter) && !*repeat {
                let effects = vec![Effect::Activated(tag_id), Effect::RequestRedraw];
                finish_tag_activation(combo, tag_ids, effects)
            } else {
                tag_press.key_down(key, *repeat, Some(tag_id))
            }
        }
        InputEvent::KeyUp { key } if focused_node.is_some_and(is_active_tag) => {
            let effects = tag_press.key_up(key);
            finish_tag_activation(combo, tag_ids, effects)
        }
        InputEvent::SemanticAction { target, action } if is_active_tag(*target) => match action {
            SemanticAction::Focus => {
                let mut effects = combo.set_input_focused(false);
                effects.push(Effect::SetFocus(*target));
                effects
            }
            SemanticAction::Click => {
                let effects = vec![Effect::Activated(*target), Effect::RequestRedraw];
                finish_tag_activation(combo, tag_ids, effects)
            }
            _ => Vec::new(),
        },
        InputEvent::WindowFocused(false) => {
            let mut effects = tag_press.cancel();
            effects.extend(combo.handle_event(event));
            effects
        }
        _ => combo.handle_event(event),
    }
}
