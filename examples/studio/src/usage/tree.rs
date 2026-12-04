use std::borrow::Cow;

use uicraft::{behaviors::TreeNodeData, prelude::*};
use uicraft_components::{
    tokens::GeistTokens,
    tree::{TreeRenderConfig, measure_tree_width, mount_tree, tree_height},
};

pub const LABEL: &str = "Workspace explorer";
pub const TOGGLE_ID_OFFSET: u64 = 100;
pub const CHECKBOX_ID_OFFSET: u64 = 200;
const NODE_ID_MIN: u64 = 9210;
const NODE_ID_MAX: u64 = 9218;

pub const fn toggle_id(id: NodeId) -> Option<NodeId> {
    if id.0 >= NODE_ID_MIN && id.0 <= NODE_ID_MAX {
        Some(NodeId(id.0 + TOGGLE_ID_OFFSET))
    } else {
        None
    }
}

pub const fn checkbox_id(id: NodeId) -> Option<NodeId> {
    if id.0 >= NODE_ID_MIN && id.0 <= NODE_ID_MAX {
        Some(NodeId(id.0 + CHECKBOX_ID_OFFSET))
    } else {
        None
    }
}

pub fn toggle_owner(target: NodeId) -> Option<NodeId> {
    let raw = target.0.checked_sub(TOGGLE_ID_OFFSET)?;
    (NODE_ID_MIN..=NODE_ID_MAX)
        .contains(&raw)
        .then_some(NodeId(raw))
}

pub fn checkbox_owner(target: NodeId) -> Option<NodeId> {
    let raw = target.0.checked_sub(CHECKBOX_ID_OFFSET)?;
    (NODE_ID_MIN..=NODE_ID_MAX)
        .contains(&raw)
        .then_some(NodeId(raw))
}

pub fn owns_node(tree: &Tree, id: NodeId) -> bool {
    tree.contains(id)
        || toggle_owner(id).is_some_and(|node| tree.contains(node))
        || checkbox_owner(id).is_some_and(|node| tree.contains(node))
}

pub fn create_tree(ids: [NodeId; 9], timer_id: TimerId) -> Tree {
    let [
        crates,
        behaviors,
        behaviors_tree,
        behaviors_focus,
        primitives,
        primitives_data,
        examples,
        studio_main,
        cargo_lock,
    ] = ids;

    Tree::new(
        vec![
            TreeNodeData {
                id: crates,
                label: "crates".into(),
                parent: None,
                disabled: false,
            },
            TreeNodeData {
                id: behaviors,
                label: "uicraft-behaviors".into(),
                parent: Some(crates),
                disabled: false,
            },
            TreeNodeData {
                id: behaviors_tree,
                label: "tree.rs".into(),
                parent: Some(behaviors),
                disabled: false,
            },
            TreeNodeData {
                id: behaviors_focus,
                label: "focus.rs".into(),
                parent: Some(behaviors),
                disabled: false,
            },
            TreeNodeData {
                id: primitives,
                label: "uicraft-primitives".into(),
                parent: Some(crates),
                disabled: false,
            },
            TreeNodeData {
                id: primitives_data,
                label: "data_grid.rs".into(),
                parent: Some(primitives),
                disabled: false,
            },
            TreeNodeData {
                id: examples,
                label: "examples".into(),
                parent: None,
                disabled: false,
            },
            TreeNodeData {
                id: studio_main,
                label: "studio/main.rs".into(),
                parent: Some(examples),
                disabled: false,
            },
            TreeNodeData {
                id: cargo_lock,
                label: "Cargo.lock (locked)".into(),
                parent: None,
                disabled: true,
            },
        ],
        [crates],
        true,
        timer_id,
    )
}

pub fn checked_leaf_counts(tree: &Tree) -> (usize, usize) {
    let collection = tree.collection();
    let leaves: Vec<NodeId> = collection
        .nodes()
        .iter()
        .filter(|n| !n.disabled && !collection.has_children(n.id))
        .map(|n| n.id)
        .collect();
    let checked = leaves
        .iter()
        .filter(|&&id| tree.checked_state(id) == CheckedState::Checked)
        .count();
    (checked, leaves.len())
}

pub fn status_text(tree: &Tree) -> String {
    let focused = tree
        .focused()
        .and_then(|id| tree.collection().find(id))
        .map_or("None", |n| n.label.as_str());
    let selected = tree
        .selected_id()
        .and_then(|id| tree.collection().find(id))
        .map_or("None", |n| n.label.as_str());
    let (checked_leaves, total_leaves) = checked_leaf_counts(tree);
    let visible = tree.visible_rows().len();
    format!(
        "Focus: {focused} · Selected: {selected} · Checked: {checked_leaves}/{total_leaves} leaves · Visible: {visible}"
    )
}

pub fn measure_width(
    tree: &Tree,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let label_metrics = engine.measure_text_aligned(
        LABEL,
        tokens.control_text(tokens.fg),
        TextAlign::Left,
        None,
        scale,
    );
    let label_w = ((f64::from(label_metrics.width) * pixel_scale).ceil() / pixel_scale).ceil();
    measure_tree_width(tree, tokens, engine, scale)
        .max(label_w)
        .max(280.0)
}

#[allow(clippy::too_many_arguments)]
pub fn mount_tree_preview(
    ui_tree: &mut UnstyledTree,
    tree: &Tree,
    [tree_id, label_id, status_id]: [NodeId; 3],
    focused_node: Option<NodeId>,
    hovered_node: Option<NodeId>,
    area: Rect,
    width: f64,
    tokens: &GeistTokens,
) {
    let label_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_w = width.min(area.width).max(0.0);
    let avail_h = (area.height - 2.0 * (label_h + gap)).max(f64::from(tokens.ctrl_height) + 8.0);
    let box_h = tree_height(tree, tokens).min(avail_h);
    let total_h = label_h + gap + box_h + gap + label_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let label_rect = Rect {
        x,
        y: start_y,
        width: box_w,
        height: label_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    ui_tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let tree_rect = Rect {
        x,
        y: label_rect.y + label_h + gap,
        width: box_w,
        height: box_h,
    };
    let config = TreeRenderConfig::new(LABEL)
        .with_labelled_by(Some(label_id))
        .with_focused_node(focused_node)
        .with_hovered_node(hovered_node)
        .with_toggle_id_for(toggle_id)
        .with_checkbox_id_for(checkbox_id);
    mount_tree(ui_tree, tree, tree_id, tree_rect, &config, tokens);

    let status = status_text(tree);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(box_w);
    let status_w = box_w.max(480.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: tree_rect.y + box_h + gap,
        width: status_w,
        height: label_h,
    };
    let status_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    ui_tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, Cow::Owned(status.clone()), status_style);
            }),
        status_rect,
    );
}

pub fn handle_event(tree: &mut Tree, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
    tree.handle_event_with_parts(event, now, checkbox_owner, toggle_owner)
}
