use uicraft::prelude::*;
use uicraft_components::{
    textarea::{
        RESIZE_HANDLE_HIT, resize_bounds as policy_bounds, textarea_part, textarea_text_part,
    },
    tokens::GeistTokens,
    validation::{self, ValidationMessages},
};

pub const ENABLED_LABEL: &str = "Release notes (max 80 chars)";
pub const ENABLED_PLACEHOLDER: &str = "Write release notes...";
pub const ENABLED_INITIAL: &str = "Ship accessible multiline editing.\nPress Enter for a new line.";
pub const DISABLED_LABEL: &str = "Archived summary";
pub const DISABLED_PLACEHOLDER: &str = "No summary";
pub const DISABLED_INITIAL: &str = "Locked after v1.0 release.";

/// Bề rộng thiết kế của khung demo (dùng chung cho đo và mount để chiều cao khớp nhau).
pub const PREVIEW_WIDTH: f64 = 320.0;
/// `field-sizing: content`: 2 → 10 dòng, vượt 10 thì cuộn dọc.
pub const AUTO_SIZE: AutoSize = AutoSize::new(2).with_max_lines(10);

/// Chiều cao ưu tiên của textarea tự giãn tại [`PREVIEW_WIDTH`] (cần `TextEngine` nên nằm ở app).
/// Khoảng chiều cao cho handle kéo giãn, suy từ [`AUTO_SIZE`].
pub fn resize_bounds(tokens: &GeistTokens) -> (f64, f64) {
    policy_bounds(tokens, AUTO_SIZE)
}

/// Khoảng bề rộng cho handle kéo ngang.
pub fn width_bounds() -> (f64, f64) {
    uicraft_components::textarea::resize_width_bounds(MAX_WIDTH)
}

/// Chiều cao toàn bộ nội dung (không kẹp `max_lines`) — dùng để biết khi nào cần scroll.
pub fn measure_content_height(
    area: &TextArea,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    width: f64,
    scale: f32,
) -> f64 {
    let part = textarea_text_part(area, ENABLED_PLACEHOLDER, tokens);
    part.preferred_height(engine, width, scale, 1, None)
}

pub fn measure_preferred_height(
    area: &TextArea,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    width: f64,
    scale: f32,
) -> f64 {
    let part = textarea_text_part(area, ENABLED_PLACEHOLDER, tokens);
    part.preferred_height(
        engine,
        width,
        scale,
        AUTO_SIZE.min_lines,
        AUTO_SIZE.max_lines,
    )
}

pub fn create_text_areas(
    enabled_id: NodeId,
    disabled_id: NodeId,
    platform: PlatformProfile,
    blink_timer: TimerId,
) -> [TextArea; 2] {
    [
        // Demo giới hạn độ dài: 80 grapheme, gõ quá sẽ bị chặn ngay trong `TextInput`.
        TextArea::multiline(enabled_id, ENABLED_INITIAL, platform)
            .with_max_length(80)
            .with_auto_size(AUTO_SIZE)
            .with_error_message(STATUS_ID)
            .with_blink_timer(blink_timer, CaretBlink::DEFAULT_INTERVAL_MS),
        TextArea::multiline(disabled_id, DISABLED_INITIAL, platform).with_disabled(true),
    ]
}

pub const COUNTER_ID: NodeId = NodeId(9_101);
pub const RESIZE_ID: NodeId = NodeId(9_103);
pub const RESIZE_WIDTH_ID: NodeId = NodeId(9_104);
pub const RESIZE_CORNER_ID: NodeId = NodeId(9_105);
pub const SCROLLBAR_ID: NodeId = NodeId(9_106);
const SCROLLBAR_WIDTH: f64 = 4.0;
/// Bề rộng tối đa cho phép kéo (CSS px).
pub const MAX_WIDTH: f64 = 640.0;
pub const STATUS_ID: NodeId = NodeId(9_102);
const COUNTER_WIDTH: f64 = 56.0;

/// Tham số mount của demo textarea (gom lại để không vượt clippy `too_many_arguments`).
pub struct TextareaMount<'a> {
    pub enabled: &'a TextArea,
    pub disabled: &'a TextArea,
    pub label_ids: [NodeId; 2],
    pub enabled_height: Option<f64>,
    pub width: Option<f64>,
    pub resize: Option<&'a Resizable>,
    pub resize_width: Option<&'a Resizable>,
    pub content_height: Option<f64>,
    pub scroll: f64,
}

pub fn mount_text_areas(
    tree: &mut UnstyledTree,
    mount: TextareaMount<'_>,
    area: Rect,
    tokens: &GeistTokens,
) {
    let TextareaMount {
        enabled,
        disabled,
        label_ids: [enabled_label_id, disabled_label_id],
        enabled_height,
        width,
        resize,
        resize_width,
        content_height,
        scroll,
    } = mount;
    let line_h = f64::from(tokens.line_height);
    let label_gap = (f64::from(tokens.gap) * 0.5).max(4.0);
    let status_gap = (f64::from(tokens.gap) * 0.5).max(2.0);
    let group_gap = f64::from(tokens.gap) * 2.0;
    // Fallback = chiều cao `min_lines` của policy, để khung demo ổn định cả khi chưa đo được.
    let enabled_h = enabled_height.unwrap_or_else(|| {
        let line = f64::from(tokens.line_height);
        let pad = f64::from(tokens.pad_y) * 2.0;
        AUTO_SIZE.min_lines.max(1) as f64 * line + pad
    });
    let disabled_h = 64.0_f64;
    // Neo CỐ ĐỊNH ở góc trên-trái: căn giữa sẽ bù một nửa phần cao thêm và làm resize lệch chuột.
    let margin = 16.0_f64;
    let row_w = width
        .unwrap_or(PREVIEW_WIDTH)
        .min((area.width - margin * 2.0).max(120.0))
        .max(120.0);
    let (start_x, top) = uicraft_components::textarea::anchored_origin(area, margin);

    mount_label(
        tree,
        enabled_label_id,
        ENABLED_LABEL,
        false,
        Rect {
            x: start_x,
            y: top,
            width: row_w,
            height: line_h,
        },
        tokens,
    );
    let enabled_box_y = top + line_h + label_gap;
    mount_text_area(
        tree,
        enabled,
        ENABLED_LABEL,
        ENABLED_PLACEHOLDER,
        Rect {
            x: start_x,
            y: enabled_box_y,
            width: row_w,
            height: enabled_h,
        },
        tokens,
    );
    mount_status(
        tree,
        enabled,
        Rect {
            x: start_x,
            y: enabled_box_y + enabled_h + status_gap,
            width: row_w,
            height: line_h,
        },
        tokens,
    );

    // Một grip duy nhất ở góc dưới-phải: 1 Tab stop, cursor `nwse-resize`.
    if let Some(handle) = resize {
        let rect = Rect {
            x: start_x + row_w - RESIZE_HANDLE_HIT,
            y: enabled_box_y + enabled_h - RESIZE_HANDLE_HIT,
            width: RESIZE_HANDLE_HIT,
            height: RESIZE_HANDLE_HIT,
        };
        tree.add_overlay(
            uicraft_components::textarea::resize_grip_part(
                RESIZE_CORNER_ID,
                uicraft_components::textarea::ResizeHandles {
                    height: handle,
                    width: resize_width,
                },
                tokens,
            )
            .z_index(2),
            rect,
        );
    }

    if let Some(content_h) = content_height
        && content_h > enabled_h + 0.5
    {
        let track_h = (enabled_h - 8.0).max(1.0);
        let thumb_h = (track_h * (enabled_h / content_h)).clamp(12.0, track_h);
        let max_scroll = (content_h - enabled_h).max(0.0);
        let ratio = if max_scroll > 0.0 {
            (scroll / max_scroll).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_y = enabled_box_y + 4.0 + (track_h - thumb_h) * ratio;
        let thumb = Rect {
            x: start_x + row_w - SCROLLBAR_WIDTH - 2.0,
            y: thumb_y,
            width: SCROLLBAR_WIDTH,
            height: thumb_h,
        };
        let thumb_color = tokens.fg_muted;
        tree.add_overlay(
            PartSpec::new(SCROLLBAR_ID)
                .z_index(2)
                .render_slot(move |cx, rect, _| {
                    cx.fill_rounded_rect(rect, (SCROLLBAR_WIDTH * 0.5) as f32, thumb_color);
                }),
            thumb,
        );
    }

    let disabled_top = enabled_box_y + enabled_h + status_gap + line_h + group_gap;
    mount_label(
        tree,
        disabled_label_id,
        DISABLED_LABEL,
        true,
        Rect {
            x: start_x,
            y: disabled_top,
            width: row_w,
            height: line_h,
        },
        tokens,
    );
    mount_text_area(
        tree,
        disabled,
        DISABLED_LABEL,
        DISABLED_PLACEHOLDER,
        Rect {
            x: start_x,
            y: disabled_top + line_h + label_gap,
            width: row_w,
            height: disabled_h,
        },
        tokens,
    );
}

fn mount_label(
    tree: &mut UnstyledTree,
    id: NodeId,
    label: &'static str,
    disabled: bool,
    rect: Rect,
    tokens: &GeistTokens,
) {
    let label_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(if disabled {
            tokens.fg_disabled
        } else {
            tokens.fg
        })
    };
    tree.add_overlay(
        PartSpec::new(id)
            .z_index(1)
            .static_text(tokens.selectable_text(label, label_style, TextAlign::Left)),
        rect,
    );
}

fn mount_text_area(
    tree: &mut UnstyledTree,
    control: &TextArea,
    label: &'static str,
    placeholder: &'static str,
    rect: Rect,
    tokens: &GeistTokens,
) {
    let layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(rect.width as f32),
            height: taffy::Dimension::length(rect.height as f32),
        },
        padding: taffy::Rect {
            left: taffy::LengthPercentage::length(tokens.pad_x),
            right: taffy::LengthPercentage::length(tokens.pad_x),
            top: taffy::LengthPercentage::length(tokens.pad_y),
            bottom: taffy::LengthPercentage::length(tokens.pad_y),
        },
        ..Default::default()
    };
    let part = textarea_part(control, label, placeholder, false, layout, tokens).z_index(1);
    tree.add_overlay(part, rect);
}

/// Bộ đếm (paint-only) + status message (live polite) dưới field.
fn mount_status(tree: &mut UnstyledTree, field: &TextArea, rect: Rect, tokens: &GeistTokens) {
    let messages = ValidationMessages::default();
    // Căn theo **content** của field (pad_x), không sát mép border.
    let pad_x = f64::from(tokens.pad_x);
    let counter_w = COUNTER_WIDTH.min(rect.width);
    if let Some(part) = validation::counter_part(field, COUNTER_ID, tokens, taffy::Style::default())
    {
        tree.add_overlay(
            part.z_index(1),
            Rect {
                x: rect.x + rect.width - counter_w - pad_x,
                y: rect.y,
                width: counter_w,
                height: rect.height,
            },
        );
    }
    if let Some(part) =
        validation::status_part(field, STATUS_ID, tokens, taffy::Style::default(), &messages)
    {
        tree.add_overlay(
            part.z_index(1),
            Rect {
                x: rect.x + pad_x,
                y: rect.y,
                width: rect.width - counter_w - pad_x * 2.0,
                height: rect.height,
            },
        );
    }
}

// Forward input to TextArea primitives using the tree's prepared text geometry.
pub fn handle_event(
    text_area: &mut TextArea,
    disabled_text_area: &mut TextArea,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    let mut effects = handle_text_input(text_area, tree, event, now);
    effects.extend(handle_text_input(disabled_text_area, tree, event, now));
    effects
}
