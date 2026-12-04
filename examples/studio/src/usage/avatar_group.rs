use uicraft::prelude::*;
use uicraft_components::{
    avatar_group::{avatar_group_width, mount_avatar_group},
    tokens::GeistTokens,
};

const LABEL: &str = "Reviewers";
const MAX_VISIBLE: usize = 3;

pub fn create_members(ids: [NodeId; 5]) -> [Avatar; 5] {
    let names = ["An Nguyễn", "Bảo Trần", "Chi Lê", "Duy Phan", "Minh Vũ"];
    std::array::from_fn(|index| Avatar::new(ids[index], names[index], None::<String>))
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    members: &[Avatar],
    [group, caption]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = f64::from(avatar_group_width(members.len(), MAX_VISIBLE, tokens));
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let size = f64::from(tokens.ctrl_height);
    let x = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - line - gap - size) * 0.5).max(0.0);
    let style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(caption)
            .z_index(1)
            .static_text(tokens.selectable_text(LABEL, style, TextAlign::Left)),
        Rect {
            x,
            y,
            width,
            height: line,
        },
    );
    mount_avatar_group(
        tree,
        group,
        members,
        MAX_VISIBLE,
        LABEL,
        Rect {
            x,
            y: y + line + gap,
            width,
            height: size,
        },
        tokens,
    );
}
