//! Neutral TextArea recipe — multiline editor (`font=12 · lh=16 · pad=8x12 · r=8`).
//! Installed via `uicraft add textarea`. Prepare text parts after tree layout
//! and route input events with `handle_text_input` for pointer selection.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::{GeistTokens, RESIZE_POINTER_TARGET_SIZE, ThemeRole};

pub fn textarea_style(tokens: &GeistTokens) -> Style {
    tokens.themed("textarea", ThemeRole::Input)
}

/// `TextPart` của textarea (style + insets). Dùng chung cho paint và cho phép đo
/// [`TextPart::preferred_height`] ở app/runtime để tự giãn chiều cao.
pub fn textarea_text_part(area: &TextArea, placeholder: &str, tokens: &GeistTokens) -> TextPart {
    let color = if area.is_disabled() {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    editor_text_part(
        area,
        placeholder,
        TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
            .line_height(tokens.line_height / tokens.font_size.max(1.0)),
        TextEditPaintStyle::new(style, selection, color),
    )
    .with_insets(
        f64::from(tokens.pad_y),
        f64::from(tokens.pad_x),
        f64::from(tokens.pad_y),
        f64::from(tokens.pad_x),
    )
}

pub fn textarea_part(
    area: &TextArea,
    aria_label: impl Into<Cow<'static, str>>,
    placeholder: &str,
    invalid: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    // Lỗi chỉ được công bố sau khi app gọi `validate()` (tránh tô đỏ field còn trống).
    let invalid = invalid || area.visible_validation() != ValidationState::Valid;
    let mut semantics = area.semantics_node(aria_label, Rect::default());
    if !placeholder.is_empty() {
        semantics = semantics.with_placeholder(placeholder);
    }
    if invalid {
        semantics = semantics.with_invalid(InvalidState::True);
    }
    let disabled = semantics.disabled;
    let readonly = semantics.read_only;
    let text = textarea_text_part(area, placeholder, tokens);
    let layout = auto_size_layout(area, tokens, layout);

    PartSpec::new(area.id())
        .layout(layout)
        .interactive(true)
        .text_input(!disabled)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Text
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::INVALID, invalid)
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::READ_ONLY, readonly),
        )
        .text_part(text)
        .semantics(semantics)
        .style(textarea_style(tokens))
}

/// Kẹp chiều cao theo policy `field-sizing: content`: `min_lines`/`max_lines` × line-height + padding.
///
/// Chiều cao **thực tế** do app/runtime đo và truyền vào `layout` (xem `TextPart::preferred_height`);
/// recipe chỉ đảm bảo `min_height`/`max_height` khớp policy.
fn auto_size_layout(
    area: &TextArea,
    tokens: &GeistTokens,
    mut layout: taffy::Style,
) -> taffy::Style {
    let Some(auto) = area.auto_size() else {
        return layout;
    };
    let line_height = f64::from(tokens.line_height);
    let padding = f64::from(tokens.pad_y) * 2.0;
    let min_lines = auto.min_lines.max(1);
    layout.min_size.height =
        taffy::LengthPercentageAuto::length((min_lines as f64 * line_height + padding) as f32);
    if let Some(max_lines) = auto.max_lines {
        let max_lines = max_lines.max(min_lines);
        layout.max_size.height =
            taffy::LengthPercentageAuto::length((max_lines as f64 * line_height + padding) as f32);
    }
    layout
}

/// Cạnh chạm của handle kéo giãn — dùng chung hằng của recipe `resizable` (24×24, WCAG 2.5.8).
pub const RESIZE_HANDLE_HIT: f64 = RESIZE_POINTER_TARGET_SIZE;
const RESIZE_GRIP: f64 = 9.0;

// WCAG 2.5.8 Target Size (Minimum): vùng chạm không được nhỏ hơn 24×24 CSS px.
const _: () = assert!(RESIZE_HANDLE_HIT >= 24.0, "resize hit target too small");

/// Khoảng chiều cao (px) cho `Resizable`, suy từ policy [`AutoSize`] của field.
pub fn resize_bounds(tokens: &GeistTokens, auto: AutoSize) -> (f64, f64) {
    let line = f64::from(tokens.line_height);
    let pad = f64::from(tokens.pad_y) * 2.0;
    let min_lines = auto.min_lines.max(1);
    let max_lines = auto.max_lines.unwrap_or(min_lines + 8).max(min_lines);
    (min_lines as f64 * line + pad, max_lines as f64 * line + pad)
}

/// Handle kéo giãn chiều cao ở góc dưới-phải của textarea.
///
/// Hành vi (drag + `↑/↓` `Home/End`, clamp, semantics) nằm ở [`Resizable`], nên kéo bằng chuột
/// luôn có thay thế bàn phím (WCAG 2.5.7). Hit target là [`RESIZE_HANDLE_HIT`], grip vẽ nhỏ hơn.
pub fn resize_handle_part(handle: &Resizable, tokens: &GeistTokens) -> PartSpec {
    let color = if handle.is_focused() {
        tokens.accent
    } else {
        tokens.fg_muted
    };
    // Cạnh đáy kéo lên/xuống -> `ns-resize`; cạnh phải kéo trái/phải -> `ew-resize`
    // (đúng convention của browser cho `textarea`, không dùng `row-resize`/`col-resize`).
    let cursor = match handle.orientation() {
        Orientation::Vertical => CursorIcon::NsResize,
        Orientation::Horizontal => CursorIcon::EwResize,
    };
    PartSpec::new(handle.handle_id())
        .interactive(true)
        .cursor(cursor)
        .semantics(handle.semantics_node("Resize text area", Rect::default()))
        .render_slot(move |cx, rect, _| {
            let size = RESIZE_GRIP.min(rect.width).min(rect.height);
            cx.fill_rounded_rect(
                Rect {
                    x: rect.x + rect.width - size - 3.0,
                    y: rect.y + rect.height - size - 3.0,
                    width: size,
                    height: size,
                },
                2.0,
                color,
            );
        })
}

/// Bề rộng tối thiểu cho handle kéo ngang (CSS px).
pub const RESIZE_MIN_WIDTH: f64 = 160.0;

/// Khoảng bề rộng (px) cho handle kéo ngang.
pub fn resize_width_bounds(max_width: f64) -> (f64, f64) {
    (RESIZE_MIN_WIDTH, max_width.max(RESIZE_MIN_WIDTH))
}

/// Vùng kéo cả 2 trục ở góc dưới-phải: **không** có semantics riêng (trang trí), để
/// `aria` vẫn đúng chuẩn APG ở 2 handle cạnh (mỗi cạnh là một `Separator` 1 trục).
pub fn resize_corner_part(id: NodeId, tokens: &GeistTokens) -> PartSpec {
    let color = tokens.fg_muted;
    PartSpec::new(id)
        .interactive(true)
        .cursor(CursorIcon::NwseResize)
        .render_slot(move |cx, rect, _| {
            let size = RESIZE_GRIP.min(rect.width).min(rect.height);
            cx.fill_rounded_rect(
                Rect {
                    x: rect.x + rect.width - size - 3.0,
                    y: rect.y + rect.height - size - 3.0,
                    width: size,
                    height: size,
                },
                2.0,
                color,
            );
        })
}

/// Góc trên-trái của khối demo neo **cố định** ở góc trên-trái của `area`.
///
/// Neo cố định là điều kiện để resize bám con trỏ 1:1: nếu căn giữa, chiều cao tăng Δ sẽ
/// đẩy `top` lên Δ/2 và mép dưới chỉ chạy Δ/2 so với chuột. Mép trái ghim lại nên kéo ngang
/// mở sang phải đúng 1:1.
pub fn anchored_origin(area: Rect, margin: f64) -> (f64, f64) {
    (area.x + margin, area.y + margin)
}

/// Một grip duy nhất ở góc, nhận **1 hoặc 2** `Resizable`.
///
/// Người dùng chỉ cần chiều cao thì dùng [`ResizeHandles::height_only`]; cần cả 2 trục thì
/// [`ResizeHandles::both`]. Cursor theo đúng số trục: `ns-resize` (1 trục) / `nwse-resize` (2 trục)
/// — chính là cursor mà browser hiển thị ở gripper của `textarea`, không phải cursor cửa sổ.
#[derive(Clone, Copy)]
pub struct ResizeHandles<'a> {
    pub height: &'a Resizable,
    pub width: Option<&'a Resizable>,
}

impl<'a> ResizeHandles<'a> {
    pub const fn height_only(height: &'a Resizable) -> Self {
        Self {
            height,
            width: None,
        }
    }

    pub const fn both(height: &'a Resizable, width: &'a Resizable) -> Self {
        Self {
            height,
            width: Some(width),
        }
    }

    fn cursor(self) -> CursorIcon {
        resize_cursor(self.width.is_some())
    }

    /// Đang kéo hoặc vừa nhấn xuống.
    pub fn is_active(self) -> bool {
        self.height.is_dragging()
            || self.height.is_pending()
            || self
                .width
                .is_some_and(|width| width.is_dragging() || width.is_pending())
    }

    pub fn is_focused(self) -> bool {
        self.height.is_focused() || self.width.is_some_and(Resizable::is_focused)
    }

    /// Semantics của grip: 1 trục giữ nguyên `Splitter` 1D của `Resizable`;
    /// 2 trục thêm `aria-valuetext = "W × H px"` (ARIA không có splitter 2D).
    fn semantics(self, id: NodeId, label: &'static str) -> SemanticsNode {
        let mut node = self.height.semantics_node(label, Rect::default());
        node.id = id;
        if let Some(width) = self.width {
            node = node.with_value_text(format!(
                "{} × {} px",
                width.primary_size().round() as i64,
                self.height.primary_size().round() as i64
            ));
        }
        node
    }
}

/// Grip kéo giãn ở góc dưới-phải: **một part duy nhất** (1 Tab stop) cho 1 hoặc 2 trục.
///
/// Drag/kẹp/clamp nằm ở `Resizable`, nên luôn có thay thế bàn phím (WCAG 2.5.7);
/// hit target 24×24 (WCAG 2.5.8).
pub fn resize_grip_part(id: NodeId, handles: ResizeHandles<'_>, tokens: &GeistTokens) -> PartSpec {
    let cursor = handles.cursor();
    let semantics = handles.semantics(id, "Resize text area");
    let style = resize_grip_style(tokens);
    let slot_style = style.clone();
    let fallback = (
        tokens.border_strong.r,
        tokens.border_strong.g,
        tokens.border_strong.b,
    );
    // `paint()` chỉ tự bơm HOVER/FOCUSED/FOCUS_VISIBLE; PRESSED phải do part tự khai báo.
    let state = PartState::new()
        .with_flag(PartStateFlags::PRESSED, handles.is_active())
        .with_flag(PartStateFlags::FOCUSED, handles.is_focused());
    PartSpec::new(id)
        .interactive(true)
        .cursor(cursor)
        .semantics(semantics)
        .style(style)
        .state(state)
        .render_slot(move |cx, rect, part_state| {
            let resolved = slot_style.resolve(part_state);
            let (r, g, b) = resolved.text_color.unwrap_or(fallback);
            let color = Color::from_rgb8(r, g, b);
            // Glyph nằm giữa đúng vùng chạm 24×24 (nền do Style vẽ theo state).
            let size = RESIZE_GRIP.min(rect.width).min(rect.height);
            let grip = Rect {
                x: rect.x + (rect.width - size) * 0.5,
                y: rect.y + (rect.height - size) * 0.5,
                width: size,
                height: size,
            };
            cx.fill_rounded_rect(grip, 2.0, color);
            if let (Some(width), Some(color)) =
                (resolved.focus_ring_width, resolved.focus_ring_color)
            {
                cx.stroke_rounded_rect(
                    Rect {
                        x: rect.x + 1.0,
                        y: rect.y + 1.0,
                        width: (rect.width - 2.0).max(1.0),
                        height: (rect.height - 2.0).max(1.0),
                    },
                    5.0,
                    width,
                    color,
                );
            }
        })
}

/// Style của grip: `[parts.textarea_grip]` nếu theme có, ngược lại màu token theo state.
///
/// `Default → Hover → Pressed → FocusVisible` (giống `resizable_handle_style`), để
/// hover/kéo/focus đổi đúng token thay vì tính màu trong render slot.
pub fn resize_grip_style(tokens: &GeistTokens) -> Style {
    let ring = tokens.ring;
    let rgb = |color: Color| (color.r, color.g, color.b);
    let radius = 6.0_f32;
    let style = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(radius)
                .text_color(rgb(tokens.border_strong)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(radius)
                .text_color(rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new()
                .bg(tokens.accent)
                .radius(radius)
                .text_color(rgb(tokens.primary_fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 1.5, ring),
        );
    tokens.themed_only("textarea_grip", style)
}

/// Cursor của grip: 2 trục -> `nwse-resize`, 1 trục -> `ns-resize`.
///
/// Dùng chung cho part và cho app khi đang kéo (cursor phải giữ nguyên cả lúc con trỏ rời grip).
pub fn resize_cursor(two_axes: bool) -> CursorIcon {
    if two_axes {
        CursorIcon::NwseResize
    } else {
        CursorIcon::NsResize
    }
}

/// Event có thuộc grip resize hay không — tách khỏi app để test được.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeRoute {
    /// Để nguyên cho control bên dưới (textarea) xử lý.
    PassThrough,
    /// PointerDown trên grip hoặc đang kéo: route pointer (và key) cho các `Resizable`.
    Pointer,
    /// Chỉ bàn phím/semantic action khi grip đang focus.
    Keys,
}

/// Quyết định route cho grip.
///
/// Quan trọng: **không** dùng "grip đang focus" để nuốt pointer/key của textarea — nếu không
/// người dùng sẽ không gõ/chọn text được nữa và cả khung bị coi là vùng kéo.
pub fn resize_route(
    grip_targeted: bool,
    dragging: bool,
    grip_focused: bool,
    is_pointer_event: bool,
    is_key_or_action: bool,
) -> ResizeRoute {
    if is_key_or_action {
        return if grip_focused {
            ResizeRoute::Keys
        } else {
            ResizeRoute::PassThrough
        };
    }
    if is_pointer_event && (grip_targeted || dragging) {
        ResizeRoute::Pointer
    } else {
        ResizeRoute::PassThrough
    }
}

/// Pointer có nằm trong đúng rect của grip không — nguồn sự thật cho cả routing và cursor.
pub fn grip_hit(grip: Option<Rect>, point: Point) -> bool {
    // Nửa mở [x, x+w) × [y, y+h): biên phải/dưới **không** thuộc vùng chạm,
    // khớp với pixel cuối cùng thực sự được vẽ (và với test 8 hướng).
    grip.is_some_and(|rect| {
        point.x >= rect.x
            && point.x < rect.x + rect.width
            && point.y >= rect.y
            && point.y < rect.y + rect.height
    })
}

/// Cursor cho grip: đang kéo -> luôn giữ cursor resize; hover đúng rect -> cursor resize;
/// ngoài rect -> `None` để control bên dưới quyết định (textarea trả `Text`).
pub fn resize_cursor_for(
    grip: Option<Rect>,
    point: Point,
    dragging: bool,
    two_axes: bool,
) -> Option<CursorIcon> {
    if dragging || grip_hit(grip, point) {
        Some(resize_cursor(two_axes))
    } else {
        None
    }
}
