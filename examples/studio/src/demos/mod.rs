//! Điều phối dựng cây Unstyled Parts & xử lý sự kiện cho toàn bộ 47 màn hình demo (51 Primitives).

pub mod part1_focus_select;
pub mod part2_overlays_inputs;
pub mod part3_grid_dnd_scroll;

use uicraft_behaviors::{Effect, InputEvent, NodeId, Rect, SemanticsNode, Timestamp};
use uicraft_runtime::{
    BoxStyle, Color, PartSpec, PartState, PartStateFlags, Style, TextStyle, UnstyledTree,
};

use crate::catalog::PrimitiveDemo;
use crate::state::{DemoStage, ThemePalette};

/// Tiện ích thêm 1 Part có tọa độ tuyệt đối trong sân khấu (dùng `add_overlay` với `z_index = 1` cho nội dung thường,
/// `z_index >= 20` cho Popover/Dialog/Menu/Sheet để Z-order Hit-Test luôn chính xác 100%!).
pub fn place_part(tree: &mut UnstyledTree, mut spec: PartSpec, rect: Rect) {
    if spec.z_index <= 0 {
        spec.z_index = 1;
    }
    tree.add_overlay(spec, rect);
}

/// Thêm nhanh 1 nhãn thông tin trạng thái (không tương tác, không tạo rác semantics).
pub fn place_label(
    tree: &mut UnstyledTree,
    id: NodeId,
    rect: Rect,
    text: String,
    color: Color,
    size: f32,
    bold: bool,
) {
    place_part(
        tree,
        PartSpec::new(id).z_index(1).render_slot(move |cx, r, _| {
            cx.draw_text_left(
                r,
                &text,
                TextStyle::new(size, (color.r, color.g, color.b)).bold(bold),
            );
        }),
        rect,
    );
}

/// Thêm nhanh 1 node Semantics ẩn vị trí (dùng cho container như `Toolbar`, `TabList`, `RadioGroup`, `Tree`...).
pub fn place_semantics_container(tree: &mut UnstyledTree, sem: SemanticsNode, rect: Rect) {
    place_part(tree, PartSpec::new(sem.id).z_index(1).semantics(sem), rect);
}

/// Style nút phụ/thẻ nhỏ sinh động theo `ThemePalette` (0 màu cứng).
pub fn chip_style(pal: &ThemePalette, active: bool) -> Style {
    let base_bg = if active {
        pal.accent
    } else {
        pal.surface_hover
    };
    let text_rgb = if active {
        (255, 255, 255)
    } else {
        (pal.fg.r, pal.fg.g, pal.fg.b)
    };
    Style::new()
        .base(
            BoxStyle::new()
                .bg(base_bg)
                .border(1.0, if active { pal.accent } else { pal.border })
                .radius(6.0)
                .text(13.0, active, text_rgb),
        )
        .when(PartStateFlags::HOVER, BoxStyle::new().border(1.5, pal.ring))
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, pal.ring),
        )
}

/// Tạo `PartState` chuẩn từ trạng thái bật/chọn/khóa.
pub fn part_state(selected: bool, checked: bool, disabled: bool) -> PartState {
    PartState::new()
        .with_flag(PartStateFlags::SELECTED, selected)
        .with_flag(PartStateFlags::CHECKED, checked)
        .with_flag(PartStateFlags::DISABLED, disabled)
}

/// Dựng toàn bộ Unstyled Parts cho `demo` đang chọn trên vùng `stage_rect`.
pub fn build_demo(
    stage: &mut DemoStage,
    demo: PrimitiveDemo,
    tree: &mut UnstyledTree,
    pal: &ThemePalette,
    stage_rect: Rect,
) {
    use PrimitiveDemo::*;
    match demo {
        Buttons | Toolbar | Tabs | RadioGroup | CheckboxSwitch | Breadcrumb | Stepper
        | Carousel | Listbox | Select | Combobox | Dropdown | CommandPalette => {
            part1_focus_select::build(stage, demo, tree, pal, stage_rect)
        }
        Dialog | AlertDialog | Sheet | Popover | AccordionCollapsible | Tooltip | HoverCard
        | NavigationMenu | MenuBarContext | TextInputArea | CodeEditorLab | PasswordInput
        | Editable | TagsInput | OtpInput | Sliders | NumberInput | TimeField | RatingGroup
        | Resizable | ColorPicker => {
            part2_overlays_inputs::build(stage, demo, tree, pal, stage_rect)
        }
        Calendar | DatePicker | DateRangePicker | DataGrid | SortableList | KanbanBoard
        | FileDropZone | ScrollArea | Tree | Pagination | ProgressMeter | ToastQueue
        | AnimationLab | AgentGuardrails | EngineLab => {
            part3_grid_dnd_scroll::build(stage, demo, tree, pal, stage_rect)
        }
    }
}

/// Đẩy sự kiện vào primitive đang hoạt động; trả về `(effects, optional_theme_switch_idx)`.
pub fn handle_demo_event(
    stage: &mut DemoStage,
    demo: PrimitiveDemo,
    event: &InputEvent,
    now: Timestamp,
) -> (Vec<Effect>, Option<usize>) {
    stage.last_now = now;
    use PrimitiveDemo::*;
    match demo {
        Buttons | Toolbar | Tabs | RadioGroup | CheckboxSwitch | Breadcrumb | Stepper
        | Carousel | Listbox | Select | Combobox | Dropdown | CommandPalette => {
            part1_focus_select::handle_event(stage, demo, event, now)
        }
        Dialog | AlertDialog | Sheet | Popover | AccordionCollapsible | Tooltip | HoverCard
        | NavigationMenu | MenuBarContext | TextInputArea | CodeEditorLab | PasswordInput
        | Editable | TagsInput | OtpInput | Sliders | NumberInput | TimeField | RatingGroup
        | Resizable | ColorPicker => (
            part2_overlays_inputs::handle_event(stage, demo, event, now),
            None,
        ),
        Calendar | DatePicker | DateRangePicker | DataGrid | SortableList | KanbanBoard
        | FileDropZone | ScrollArea | Tree | Pagination | ProgressMeter | ToastQueue
        | AnimationLab | AgentGuardrails | EngineLab => (
            part3_grid_dnd_scroll::handle_event(stage, demo, event, now),
            None,
        ),
    }
}
