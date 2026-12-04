//! Widget helpers dùng chung cho Studio chrome (đặt part theo toạ độ tuyệt đối).

use uicraft_behaviors::{NodeId, Rect};
use uicraft_runtime::{BoxStyle, PartSpec, Style, TextAlign, UnstyledTree};

/// Thêm 1 Part theo toạ độ tuyệt đối (overlay), z_index mặc định 1.
pub fn place_part(tree: &mut UnstyledTree, mut spec: PartSpec, rect: Rect) {
    if spec.z_index <= 0 {
        spec.z_index = 1;
    }
    tree.add_overlay(spec, rect);
}

/// Nhãn text thuần, dùng cơ chế chọn chữ mặc định của cây.
pub fn place_label(
    tree: &mut UnstyledTree,
    id: NodeId,
    rect: Rect,
    text: String,
    color: uicraft_runtime::Color,
    size: f32,
    bold: bool,
) {
    place_part(
        tree,
        PartSpec::new(id).text(text).style(
            Style::new().base(
                BoxStyle::new()
                    .text(size, bold, (color.r, color.g, color.b))
                    .text_align(TextAlign::Left),
            ),
        ),
        rect,
    );
}
