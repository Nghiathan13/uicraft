use uicraft::prelude::*;
use uicraft_components::{
    description_list::{DescriptionListEntry, mount_description_list},
    tokens::GeistTokens,
};

const LABEL: &str = "Model details";
pub const MODEL_DETAILS: [(&str, &str); 3] = [
    ("Model", "Qwen3 4B"),
    ("Quantization", "Q4_K_M"),
    (
        "Storage",
        "Stored locally for offline inference in the workspace model cache.",
    ),
];

pub fn mount_preview(
    tree: &mut UnstyledTree,
    [list, caption]: [NodeId; 2],
    row_ids: [[NodeId; 3]; 3],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(340.0);
    let x = area.x + (area.width - width) * 0.5;
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let caption_height = line + gap;
    let entries: [_; 3] = std::array::from_fn(|index| DescriptionListEntry {
        ids: row_ids[index],
        term: MODEL_DETAILS[index].0,
        definition: MODEL_DETAILS[index].1,
    });
    mount_description_list(
        tree,
        list,
        LABEL,
        &entries,
        Rect {
            x,
            y: area.y + caption_height,
            width,
            height: (area.height - caption_height).max(0.0),
        },
        tokens,
    );
    if let Some(bounds) = tree.bounds_of(list) {
        let style = tokens.control_text(tokens.fg);
        tree.add_overlay(
            PartSpec::new(caption).static_text(tokens.selectable_text(
                LABEL,
                style,
                TextAlign::Left,
            )),
            Rect {
                x,
                y: bounds.y - gap - line,
                width,
                height: line,
            },
        );
    }
}
