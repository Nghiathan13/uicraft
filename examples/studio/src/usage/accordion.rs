use uicraft::prelude::*;
use uicraft_components::{
    accordion::{accordion_heading_part, accordion_panel_part, accordion_trigger_part},
    checkbox::checkbox_part,
    tokens::GeistTokens,
};

pub const LABEL: &str = "Editor preferences";
pub const SECTIONS: [(&str, &str, CheckedState); 2] = [
    ("Appearance", "Show line numbers", CheckedState::Checked),
    (
        "Diagnostics",
        "Show inline diagnostics",
        CheckedState::Unchecked,
    ),
];

pub fn create_accordion(
    ids: [(NodeId, NodeId); 2],
    controls: [NodeId; 2],
) -> (Accordion, [Checkbox; 2]) {
    let sections = ids
        .into_iter()
        .map(|(trigger_id, content_id)| AccordionSection {
            trigger_id,
            content_id,
            disabled: false,
        })
        .collect();
    let accordion = Accordion::new(
        sections,
        AccordionMode::Single { collapsible: true },
        &[ids[0].0],
    );
    let checkboxes = std::array::from_fn(|index| Checkbox::new(controls[index], SECTIONS[index].2));
    (accordion, checkboxes)
}

pub fn tab_order(accordion: &Accordion, controls: &[Checkbox; 2]) -> Vec<NodeId> {
    let mut stops = Vec::new();
    for (section, check) in accordion.sections().iter().zip(controls) {
        if !section.disabled {
            stops.push(section.trigger_id);
        }
        if accordion.is_open(section.trigger_id) && !check.is_disabled() {
            stops.push(check.id());
        }
    }
    stops
}

pub fn contains(accordion: &Accordion, controls: &[Checkbox; 2], id: NodeId) -> bool {
    accordion.contains(id)
        || accordion
            .sections()
            .iter()
            .zip(controls)
            .any(|(section, check)| check.id() == id && accordion.is_open(section.trigger_id))
}

pub fn set_focused(
    accordion: &mut Accordion,
    controls: &mut [Checkbox; 2],
    target: Option<NodeId>,
) -> Vec<Effect> {
    let mut effects = accordion.set_focused(target.filter(|&id| accordion.contains(id)));
    for (section, check) in accordion.sections().iter().zip(controls) {
        effects.extend(
            check.set_focused(target == Some(check.id()) && accordion.is_open(section.trigger_id)),
        );
    }
    effects
}

pub fn handle_event(
    accordion: &mut Accordion,
    controls: &mut [Checkbox; 2],
    event: &InputEvent,
) -> Vec<Effect> {
    if matches!(
        event,
        InputEvent::PointerDown { .. }
            | InputEvent::PointerUp { .. }
            | InputEvent::WindowFocused(false)
    ) {
        let mut effects = accordion.handle_event(event);
        for (section, check) in accordion.sections().iter().zip(controls) {
            if accordion.is_open(section.trigger_id) {
                effects.extend(check.handle_event(event));
            } else {
                effects.extend(check.set_focused(false));
            }
        }
        return effects;
    }
    let check = accordion
        .sections()
        .iter()
        .zip(controls)
        .find_map(|(section, check)| {
            if !accordion.is_open(section.trigger_id) {
                return None;
            }
            let target = match event {
                InputEvent::SemanticAction { target, .. } => Some(*target),
                InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } if check.is_focused() => {
                    Some(check.id())
                }
                _ => None,
            };
            (target == Some(check.id())).then_some(check)
        });
    if let Some(check) = check {
        check.handle_event(event)
    } else {
        accordion.handle_event(event)
    }
}

// Include the visible panel controls in the host's ordinary Tab order.
pub fn mount_accordion(
    tree: &mut UnstyledTree,
    accordion: &Accordion,
    controls: &[Checkbox; 2],
    region: NodeId,
    headings: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(320.0);
    let height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let panel_height = height + 2.0 * gap;
    let count = accordion.sections().len() as f64;
    let open = accordion
        .sections()
        .iter()
        .filter(|section| accordion.is_open(section.trigger_id))
        .count() as f64;
    let closed_height = count * (height + gap) - gap;
    let visible_height = closed_height + open * (panel_height + gap);
    let reserved_height = visible_height.max(closed_height + panel_height + gap);
    let group = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - reserved_height) * 0.5).max(0.0),
        width,
        height: visible_height,
    };
    tree.add_overlay(
        PartSpec::new(region)
            .z_index(1)
            .semantics(SemanticsNode::new(region, Role::Group, LABEL)),
        group,
    );
    let mut y = group.y;
    for (index, section) in accordion.sections().iter().enumerate() {
        let trigger = section.trigger_id;
        let heading = headings[index];
        let row = Rect { y, height, ..group };
        if let Some(part) = accordion_heading_part(accordion, heading, trigger, 2) {
            tree.add_overlay_child(region, part, row);
        }
        tree.add_overlay_child(
            heading,
            accordion_trigger_part(
                accordion,
                trigger,
                SECTIONS[index].0,
                tokens.control_layout(width as f32),
                tokens,
            ),
            row,
        );
        y += height + gap;
        if let Some(panel) = accordion_panel_part(accordion, trigger, tokens) {
            let id = panel.id;
            tree.add_overlay_child(
                region,
                panel,
                Rect {
                    y,
                    height: panel_height,
                    ..group
                },
            );
            let check = Rect {
                x: group.x + gap,
                y: y + gap,
                width: (width - 2.0 * gap).max(0.0),
                height,
            };
            tree.add_overlay_child(
                id,
                checkbox_part(
                    &controls[index],
                    SECTIONS[index].1,
                    tokens.control_layout(check.width as f32),
                    tokens,
                ),
                check,
            );
            y += panel_height + gap;
        }
    }
}
