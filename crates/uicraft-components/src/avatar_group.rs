//! Neutral AvatarGroup recipe — overlapping `32x32` circular avatars with canvas ring + `+N` overflow.
//! Installed via `uicraft add avatar-group`.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

fn visible_count(count: usize, max_visible: usize) -> usize {
    count.min(max_visible.max(1))
}

pub fn avatar_group_width(count: usize, max_visible: usize, tokens: &GeistTokens) -> f32 {
    let visible = visible_count(count, max_visible);
    let slots = visible + usize::from(count > visible);
    if slots == 0 {
        0.0
    } else {
        tokens.ctrl_height + (slots - 1) as f32 * (tokens.ctrl_height * 0.72)
    }
}

fn slot_bounds(bounds: Rect, slot: usize, tokens: &GeistTokens) -> Rect {
    let size = f64::from(tokens.ctrl_height);
    let step = f64::from(tokens.ctrl_height * 0.72);
    Rect {
        x: bounds.x + slot as f64 * step,
        y: bounds.y,
        width: size,
        height: size,
    }
}

/// An initials-only visual group with a caller-supplied text alternative.
/// Prefer `mount_avatar_group` when the roster contains full identities.
pub fn avatar_group_part(
    id: NodeId,
    initials: &[&str],
    max_visible: usize,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let cap = visible_count(initials.len(), max_visible);
    let visible: Vec<String> = initials
        .iter()
        .take(cap)
        .map(|s| (*s).to_string())
        .collect();
    let overflow = initials.len() - cap;
    stack_part(id, visible, overflow, tokens).semantics(SemanticsNode::new(
        id,
        Role::Group,
        aria_label,
    ))
}

/// Mount the stack and its named member list. Supply the width returned by
/// `avatar_group_width`. Overflow members remain in reading order even
/// when their portraits are represented visually by the count badge.
pub fn mount_avatar_group(
    tree: &mut UnstyledTree,
    id: NodeId,
    members: &[Avatar],
    max_visible: usize,
    label: &'static str,
    bounds: Rect,
    tokens: &GeistTokens,
) {
    let visible = visible_count(members.len(), max_visible);
    let initials = members[..visible].iter().map(Avatar::initials).collect();
    let mut entries = Vec::new();
    for (index, avatar) in members.iter().enumerate() {
        let item_bounds = if index < visible {
            slot_bounds(bounds, index, tokens)
        } else {
            Rect::default()
        };
        if let Some(mut semantics) = avatar.informative_semantics(item_bounds) {
            semantics.role = Role::ListItem;
            entries.push(semantics);
        }
    }
    let role = if entries.is_empty() {
        Role::Group
    } else {
        Role::List
    };
    tree.add_overlay(
        stack_part(id, initials, members.len() - visible, tokens)
            .z_index(1)
            .semantics(SemanticsNode::new(id, role, label)),
        bounds,
    );
    let total = entries.len();
    for (index, item) in entries.into_iter().enumerate() {
        let bounds = item.bounds;
        tree.add_overlay_child(
            id,
            PartSpec::new(item.id).semantics(item.with_pos_in_set(index + 1).with_set_size(total)),
            bounds,
        );
    }
}

fn stack_part(id: NodeId, visible: Vec<String>, overflow: usize, tokens: &GeistTokens) -> PartSpec {
    let total_width = avatar_group_width(visible.len() + overflow, visible.len(), tokens);
    let badge_text = (overflow > 0).then(|| format!("+{overflow}"));
    let t = tokens.clone();

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(total_width),
                height: taffy::Dimension::length(t.ctrl_height),
            },
            ..Default::default()
        })
        .render_slot(move |cx, rect, _| {
            for (idx, label) in visible.iter().enumerate() {
                let circle = slot_bounds(rect, idx, &t);
                cx.fill_rounded_rect(circle, 999.0, t.surface_elevated);
                cx.stroke_rounded_rect(circle, 999.0, 2.0, t.canvas);
                cx.stroke_rounded_rect(circle, 999.0, 1.0, t.border);
                cx.draw_text_centered(
                    circle,
                    label,
                    TextStyle::new(t.font_size, GeistTokens::rgb(t.fg)).weight(600),
                );
            }

            if let Some(badge_text) = &badge_text {
                let badge = slot_bounds(rect, visible.len(), &t);
                cx.fill_rounded_rect(badge, 999.0, t.surface_hover);
                cx.stroke_rounded_rect(badge, 999.0, 2.0, t.canvas);
                cx.stroke_rounded_rect(badge, 999.0, 1.0, t.border_strong);
                cx.draw_text_centered(
                    badge,
                    badge_text,
                    TextStyle::new(t.font_size - 1.0, GeistTokens::rgb(t.fg_muted)).weight(600),
                );
            }
        })
}
