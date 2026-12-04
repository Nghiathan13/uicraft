//! Exact Pixel Damage Calculator (`DamageTracker`) — Pha 5.1 của Wave 5.
//!
//! Conservatively track physical regions that must be replayed for a partial
//! frame to match a full redraw.
//! - Track snapped borders, shadows, and glyphs that extend outside layout bounds.
//! - Không bao giờ bỏ sót `old_bounds` khi phần tử di chuyển/biến mất (chống ghosting 100%).
//! - Nhận diện đúng đổi thứ tự Z-order (`[A, B]` -> `[B, A]`) và vùng cắt (`PushClip`/`PopClip`).
//! - Tự động hợp nhất các rect chồng/kề nhau và chuyển sang [`DamageReport::Full`] khi diện tích
//!   thay đổi vượt ngưỡng (`>= 65%` màn hình), đổi nền hoặc mất backing buffer.

use crate::raster::{RasterClip, RasterRoundedRect, snap_text_clip};
use crate::scene::{Color, DrawCmd, Scene, TextAlign, intersect_clip};
use crate::text::{
    SubpixelMode, TextEngine, TextOverflow, TextStyle, text_extent_px, text_origin_px,
};
use uicraft_behaviors::Rect;

const MAX_DAMAGE_RECTS: usize = 16;
const MERGE_ADJACENT_PX: u32 = 4;
const FULL_REDRAW_AREA_RATIO: f64 = 0.65;

/// Hình chữ nhật vùng bẩn theo tọa độ **pixel vật lý** (`0..width`, `0..height`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DamageRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl DamageRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Chuyển bounds `[x0, y0, x1, y1]` (f32) thành `DamageRect` nguyên (mở rộng `floor`/`ceil`)
    /// và cắt gọn trong khung hình `(max_w, max_h)`. Trả `None` nếu rỗng.
    pub fn from_f32_bounds(bounds: [f32; 4], max_w: u32, max_h: u32) -> Option<Self> {
        if max_w == 0 || max_h == 0 {
            return None;
        }
        let x0 = bounds[0].floor().clamp(0.0, max_w as f32) as u32;
        let y0 = bounds[1].floor().clamp(0.0, max_h as f32) as u32;
        let x1 = bounds[2].ceil().clamp(0.0, max_w as f32) as u32;
        let y1 = bounds[3].ceil().clamp(0.0, max_h as f32) as u32;
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some(Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        })
    }

    #[inline]
    pub const fn right(self) -> u32 {
        self.x.saturating_add(self.width)
    }

    #[inline]
    pub const fn bottom(self) -> u32 {
        self.y.saturating_add(self.height)
    }

    #[inline]
    pub const fn area(self) -> u64 {
        self.width as u64 * self.height as u64
    }

    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    #[inline]
    pub fn intersects_or_near(self, other: Self, pad: u32) -> bool {
        self.x <= other.right().saturating_add(pad)
            && other.x <= self.right().saturating_add(pad)
            && self.y <= other.bottom().saturating_add(pad)
            && other.y <= self.bottom().saturating_add(pad)
    }

    #[inline]
    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self.right().max(other.right());
        let y1 = self.bottom().max(other.bottom());
        Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        }
    }

    fn intersection(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > x && bottom > y).then(|| Self::new(x, y, right - x, bottom - y))
    }

    fn append_difference(self, other: Self, out: &mut Vec<Self>) {
        let Some(shared) = self.intersection(other) else {
            out.push(self);
            return;
        };
        out.extend(
            [
                Self::new(self.x, self.y, self.width, shared.y - self.y),
                Self::new(
                    self.x,
                    shared.bottom(),
                    self.width,
                    self.bottom() - shared.bottom(),
                ),
                Self::new(self.x, shared.y, shared.x - self.x, shared.height),
                Self::new(
                    shared.right(),
                    shared.y,
                    self.right() - shared.right(),
                    shared.height,
                ),
            ]
            .into_iter()
            .filter(|rect| rect.area() != 0),
        );
    }

    #[inline]
    pub fn to_f32_clip(self) -> [f32; 4] {
        [
            self.x as f32,
            self.y as f32,
            self.right() as f32,
            self.bottom() as f32,
        ]
    }
}

/// Kết quả phân tích thay đổi giữa 2 khung hình liên tiếp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DamageReport {
    /// No rasterization is needed. A resized surface can still require a present.
    None,
    /// Physical regions that cover the changed pixels.
    Partial(Vec<DamageRect>),
    /// The frame needs a full repaint.
    Full,
}

impl DamageReport {
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    pub fn is_full(&self) -> bool {
        matches!(self, Self::Full)
    }

    pub fn partial_rects(&self) -> Option<&[DamageRect]> {
        match self {
            Self::Partial(rects) => Some(rects),
            _ => None,
        }
    }
}

/// Bản ghi gọn nhẹ của 1 lệnh vẽ đã đóng dấu bounds vật lý (sau clip) + hash nội dung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StampedCmd {
    hash: u64,
    bounds: DamageRect,
    opaque_fill: Option<(Color, DamageRect)>,
    stroke_interior: Option<DamageRect>,
}

impl StampedCmd {
    fn append_bounds(self, narrow: bool, out: &mut Vec<DamageRect>) {
        if narrow && let Some(interior) = self.stroke_interior {
            self.bounds.append_difference(interior, out);
        } else {
            out.push(self.bounds);
        }
    }

    fn append_change(self, next: Self, narrow: bool, out: &mut Vec<DamageRect>) {
        if narrow
            && let (Some((color, old)), Some((next_color, new))) =
                (self.opaque_fill, next.opaque_fill)
            && color == next_color
        {
            old.append_difference(new, out);
            new.append_difference(old, out);
        } else {
            self.append_bounds(narrow, out);
            if narrow || self.bounds != next.bounds {
                next.append_bounds(narrow, out);
            }
        }
    }
}

fn opaque_fill_bounds(
    cmd: &DrawCmd,
    scale: f32,
    clip: [f32; 4],
    clip_radius: f32,
    width: u32,
    height: u32,
) -> Option<(Color, DamageRect)> {
    let DrawCmd::FillRoundedRect {
        rect,
        radius,
        color,
    } = cmd
    else {
        return None;
    };
    if *radius != 0.0 || clip_radius != 0.0 || color.a != 255 {
        return None;
    }
    let x = rect.x as f32;
    let y = rect.y as f32;
    let w = rect.width as f32;
    let h = rect.height as f32;
    let rect_px = [x * scale, y * scale, (x + w) * scale, (y + h) * scale];
    // Require integer edges and the same edges in tiny-skia's transformed
    // path and the GPU's scaled origin + extent. Fractional edges can blend.
    if rect_px[2] != rect_px[0] + w * scale || rect_px[3] != rect_px[1] + h * scale {
        return None;
    }
    let visible = intersect_clip(rect_px, clip);
    if visible.iter().any(|edge| edge.fract() != 0.0) {
        return None;
    }
    DamageRect::from_f32_bounds(visible, width, height).map(|bounds| (*color, bounds))
}

fn stroke_interior(cmd: &DrawCmd, scale: f32, width: u32, height: u32) -> Option<DamageRect> {
    let DrawCmd::StrokeRoundedRect {
        rect,
        radius,
        width: stroke_width,
        ..
    } = cmd
    else {
        return None;
    };
    let border = RasterRoundedRect::stroke(*rect, *radius, *stroke_width, scale)?;
    let inner = border.inner()?;
    // Keep the inner curved corners and their antialiasing in the dirty bands.
    let inset = f64::from(border.inner_radius().ceil()) + 1.0;
    let inner_x = (inner.x + inset) as f32;
    let inner_y = (inner.y + inset) as f32;
    let inner_right = (inner.x + inner.width - inset) as f32;
    let inner_bottom = (inner.y + inner.height - inset) as f32;
    DamageRect::from_f32_bounds([inner_x, inner_y, inner_right, inner_bottom], width, height)
}

/// Tính bounds vật lý chính xác `[x0, y0, x1, y1]` (đã cộng lề AA / stroke / shadow và cắt theo clip).
/// Trả `None` nếu lệnh là `Clear`, `PushClip`, `PopClip` hoặc nằm hoàn toàn ngoài clip.
pub fn cmd_visual_bounds(cmd: &DrawCmd, scale: f32, active_clip: [f32; 4]) -> Option<[f32; 4]> {
    let raw = match cmd {
        DrawCmd::Clear { .. }
        | DrawCmd::PushClip { .. }
        | DrawCmd::PushRoundedClip { .. }
        | DrawCmd::PopClip => return None,
        DrawCmd::FillRoundedRect { rect, radius, .. }
            if let Some(circle) = RasterRoundedRect::filled_circle(*rect, *radius, scale) =>
        {
            circle.paint_bounds()
        }
        DrawCmd::FillRoundedRect { rect, .. }
        | DrawCmd::FillLinearGradient { rect, .. }
        | DrawCmd::FillRadialGradient { rect, .. }
        | DrawCmd::DrawImage { rect, .. }
        | DrawCmd::BackdropBlur { rect, .. }
        | DrawCmd::DrawSvg { rect, .. }
        | DrawCmd::CustomShader { rect, .. } => {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return None;
            }
            let x0 = rect.x as f32 * scale - 1.0;
            let y0 = rect.y as f32 * scale - 1.0;
            let x1 = (rect.x + rect.width) as f32 * scale + 1.0;
            let y1 = (rect.y + rect.height) as f32 * scale + 1.0;
            [x0, y0, x1, y1]
        }
        DrawCmd::StrokeRoundedRect {
            rect,
            radius,
            width,
            ..
        } => RasterRoundedRect::stroke(*rect, *radius, *width, scale)?.paint_bounds(),
        DrawCmd::BoxShadow {
            rect,
            blur,
            offset_x,
            offset_y,
            ..
        } => {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return None;
            }
            let pad = blur.max(1.0) * scale + 2.0;
            let x0 = (rect.x as f32 + *offset_x) * scale - pad;
            let y0 = (rect.y as f32 + *offset_y) * scale - pad;
            let x1 = (rect.x as f32 + rect.width as f32 + *offset_x) * scale + pad;
            let y1 = (rect.y as f32 + rect.height as f32 + *offset_y) * scale + pad;
            [x0, y0, x1, y1]
        }
        DrawCmd::DrawText {
            rect, style, align, ..
        } => {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return None;
            }
            // Cộng lề an toàn cho dấu tiếng Việt (ascender/descender), gạch chân và subpixel filter.
            let pad = (style.size * scale * 0.25).clamp(3.0, 10.0);
            let [x, y, w, h] = raster_text_box(*rect, *align, scale);
            [x - pad, y - pad, x + w + pad, y + h + pad]
        }
        DrawCmd::DrawRichText {
            rect, runs, align, ..
        } => {
            if rect.width <= 0.0 || rect.height <= 0.0 || runs.is_empty() {
                return None;
            }
            let max_size = runs.iter().map(|r| r.style.size).fold(14.0_f32, f32::max);
            let pad = (max_size * scale * 0.25).clamp(3.0, 12.0);
            let [x, y, w, h] = raster_text_box(*rect, *align, scale);
            [x - pad, y - pad, x + w + pad, y + h + pad]
        }
        DrawCmd::FillPath { path, .. } => {
            let b = path.bounds()?;
            let pad = 2.0;
            [
                b[0] * scale - pad,
                b[1] * scale - pad,
                b[2] * scale + pad,
                b[3] * scale + pad,
            ]
        }
        DrawCmd::StrokePath { path, stroke, .. } => {
            let b = path.bounds()?;
            let pad = (stroke.width * scale * 0.5 * stroke.miter_limit.min(4.0)).max(2.0) + 2.0;
            [
                b[0] * scale - pad,
                b[1] * scale - pad,
                b[2] * scale + pad,
                b[3] * scale + pad,
            ]
        }
    };

    let clip = if matches!(cmd, DrawCmd::DrawText { .. } | DrawCmd::DrawRichText { .. }) {
        snap_text_clip(active_clip)
    } else {
        active_clip
    };
    let clipped = intersect_clip(raw, clip);
    if clipped[2] <= clipped[0] || clipped[3] <= clipped[1] {
        None
    } else {
        Some(clipped)
    }
}

fn raster_text_box(rect: Rect, align: TextAlign, scale: f32) -> [f32; 4] {
    let [x, y] = text_origin_px(rect, align, scale);
    [
        x,
        y,
        text_extent_px(rect.width, scale),
        text_extent_px(rect.height, scale),
    ]
}

pub(crate) fn text_visual_bounds(
    cmd: &DrawCmd,
    scale: f32,
    clip: [f32; 4],
    text_engine: &mut TextEngine,
) -> Option<[f32; 4]> {
    let clip = snap_text_clip(clip);
    if clip[2] <= clip[0] || clip[3] <= clip[1] {
        return None;
    }
    let bounds = intersect_clip(text_engine.command_ink_bounds(cmd, scale)?, clip);
    (bounds[2] > bounds[0] && bounds[3] > bounds[1]).then_some(bounds)
}

/// Hash FNV-1a 64-bit siêu nhanh, hoàn toàn xác định (không phụ thuộc random seed).
struct FnvHasher(u64);

impl FnvHasher {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    #[inline]
    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    #[inline]
    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    #[inline]
    fn write_f32(&mut self, v: f32) {
        // Chuẩn hóa -0.0 -> +0.0 để hash nhất quán.
        let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
        self.write_bytes(&bits.to_le_bytes());
    }

    #[inline]
    fn write_f64(&mut self, v: f64) {
        let bits = if v == 0.0 { 0u64 } else { v.to_bits() };
        self.write_bytes(&bits.to_le_bytes());
    }

    #[inline]
    fn finish(self) -> u64 {
        self.0
    }
}

fn hash_cmd(cmd: &DrawCmd, clip: RasterClip, font_generation: u64, scale: f32) -> u64 {
    let mut h = FnvHasher::new();
    for c in clip.bounds {
        h.write_f32(c);
    }
    h.write_f32(clip.radius);
    if clip.radius > 0.0 {
        for c in clip.rounded_bounds {
            h.write_f32(c);
        }
    }
    match cmd {
        DrawCmd::Clear { r, g, b } => {
            h.write_u8(0);
            h.write_bytes(&[*r, *g, *b]);
        }
        DrawCmd::FillRoundedRect {
            rect,
            radius,
            color,
        } => {
            h.write_u8(1);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_bytes(&[color.r, color.g, color.b, color.a]);
        }
        DrawCmd::FillLinearGradient {
            rect,
            radius,
            angle_rad,
            start_color,
            end_color,
        } => {
            h.write_u8(6);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_f32(*angle_rad);
            h.write_bytes(&[
                start_color.r,
                start_color.g,
                start_color.b,
                start_color.a,
                end_color.r,
                end_color.g,
                end_color.b,
                end_color.a,
            ]);
        }
        DrawCmd::FillRadialGradient {
            rect,
            radius,
            center,
            start_color,
            end_color,
        } => {
            h.write_u8(7);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_f32(center[0]);
            h.write_f32(center[1]);
            h.write_bytes(&[
                start_color.r,
                start_color.g,
                start_color.b,
                start_color.a,
                end_color.r,
                end_color.g,
                end_color.b,
                end_color.a,
            ]);
        }
        DrawCmd::StrokeRoundedRect {
            rect,
            radius,
            width,
            color,
        } => {
            h.write_u8(2);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_f32(*width);
            h.write_bytes(&[color.r, color.g, color.b, color.a]);
        }
        DrawCmd::BoxShadow {
            rect,
            radius,
            blur,
            offset_x,
            offset_y,
            color,
        } => {
            h.write_u8(3);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_f32(*blur);
            h.write_f32(*offset_x);
            h.write_f32(*offset_y);
            h.write_bytes(&[color.r, color.g, color.b, color.a]);
        }
        DrawCmd::DrawText {
            rect,
            text,
            style,
            align,
        } => {
            h.write_u8(4);
            h.write_bytes(&font_generation.to_le_bytes());
            for value in raster_text_box(*rect, *align, scale) {
                h.write_f32(value);
            }
            hash_text_style(&mut h, *style);
            h.write_u8(align_tag(*align));
            h.write_bytes(text.as_bytes());
        }
        DrawCmd::DrawRichText {
            rect,
            runs,
            align,
            overflow,
        } => {
            h.write_u8(9);
            h.write_bytes(&font_generation.to_le_bytes());
            for value in raster_text_box(*rect, *align, scale) {
                h.write_f32(value);
            }
            h.write_u8(align_tag(*align));
            h.write_u8(match overflow {
                TextOverflow::Clip => 0,
                TextOverflow::Ellipsis => 1,
            });
            h.write_bytes(&(runs.len() as u32).to_le_bytes());
            for run in runs {
                hash_text_style(&mut h, run.style);
                match run.background {
                    Some(c) => h.write_bytes(&[1, c.r, c.g, c.b, c.a]),
                    None => h.write_u8(0),
                }
                h.write_bytes(run.text.as_bytes());
                h.write_u8(0xFF);
            }
        }
        DrawCmd::DrawImage {
            rect,
            image,
            radius,
            tint,
        } => {
            h.write_u8(8);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_bytes(&image.id().0.to_le_bytes());
            h.write_f32(*radius);
            h.write_bytes(&[tint.r, tint.g, tint.b, tint.a]);
        }
        DrawCmd::BackdropBlur {
            rect,
            radius,
            blur_radius,
            tint,
        } => {
            h.write_u8(10);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_f32(*blur_radius);
            h.write_bytes(&[tint.r, tint.g, tint.b, tint.a]);
        }
        DrawCmd::FillPath {
            path,
            fill_rule,
            color,
        } => {
            h.write_u8(11);
            h.write_bytes(&path.content_hash().to_le_bytes());
            h.write_u8(*fill_rule as u8);
            h.write_bytes(&[color.r, color.g, color.b, color.a]);
        }
        DrawCmd::StrokePath {
            path,
            stroke,
            color,
        } => {
            h.write_u8(12);
            h.write_bytes(&path.content_hash().to_le_bytes());
            h.write_bytes(&stroke.content_hash().to_le_bytes());
            h.write_bytes(&[color.r, color.g, color.b, color.a]);
        }
        DrawCmd::DrawSvg { rect, icon, color } => {
            h.write_u8(13);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_bytes(&icon.content_hash().to_le_bytes());
            h.write_bytes(&[color.r, color.g, color.b, color.a]);
        }
        DrawCmd::CustomShader {
            rect,
            radius,
            shader_id,
            uniforms,
            fallback_color,
            ..
        } => {
            h.write_u8(14);
            h.write_f64(rect.x);
            h.write_f64(rect.y);
            h.write_f64(rect.width);
            h.write_f64(rect.height);
            h.write_f32(*radius);
            h.write_bytes(&shader_id.to_le_bytes());
            h.write_bytes(&(uniforms.len() as u32).to_le_bytes());
            for v in uniforms {
                for &f in v {
                    h.write_f32(f);
                }
            }
            h.write_bytes(&[
                fallback_color.r,
                fallback_color.g,
                fallback_color.b,
                fallback_color.a,
            ]);
        }
        DrawCmd::PushClip { .. } | DrawCmd::PushRoundedClip { .. } | DrawCmd::PopClip => {
            h.write_u8(5);
        }
    }
    h.finish()
}

fn align_tag(align: TextAlign) -> u8 {
    match align {
        TextAlign::Left => 0,
        TextAlign::Center => 1,
        TextAlign::Right => 2,
        TextAlign::Justify => 3,
    }
}

fn hash_text_style(h: &mut FnvHasher, style: TextStyle) {
    h.write_f32(style.size);
    h.write_bytes(&style.effective_weight().to_le_bytes());
    h.write_bytes(&[style.rgb.0, style.rgb.1, style.rgb.2]);
    style.family.hash_into(&mut |b| h.write_bytes(b));
    h.write_u8(
        (style.italic as u8)
            | ((style.underline as u8) << 1)
            | ((style.strikethrough as u8) << 2)
            | ((match style.overflow {
                TextOverflow::Clip => 0,
                TextOverflow::Ellipsis => 1,
            }) << 3)
            | ((match style.subpixel {
                SubpixelMode::None => 0,
                SubpixelMode::Rgb => 1,
                SubpixelMode::Bgr => 2,
            }) << 4),
    );
    h.write_f32(style.letter_spacing);
    h.write_f32(style.line_height.unwrap_or(0.0));
}

/// Bộ theo dõi vùng bẩn giữa các frame liên tiếp (tái sử dụng buffer, không cấp phát thừa).
#[derive(Debug, Default)]
pub struct DamageTracker {
    has_prev: bool,
    prev_width: u32,
    prev_height: u32,
    prev_scale_bits: u64,
    prev_clear: Option<(u8, u8, u8)>,
    prev_resize_safe: bool,
    prev_items: Vec<StampedCmd>,
    scratch_items: Vec<StampedCmd>,
    scratch_raw_rects: Vec<DamageRect>,
}

impl DamageTracker {
    pub fn new() -> Self {
        Self {
            has_prev: false,
            prev_width: 0,
            prev_height: 0,
            prev_scale_bits: 0,
            prev_clear: None,
            prev_resize_safe: false,
            prev_items: Vec::with_capacity(256),
            scratch_items: Vec::with_capacity(256),
            scratch_raw_rects: Vec::with_capacity(32),
        }
    }

    /// Discard damage history when the backing content is invalidated.
    pub fn invalidate_all(&mut self) {
        self.has_prev = false;
        self.prev_items.clear();
    }

    /// So sánh `scene` hiện tại với frame trước, cập nhật lịch sử nội bộ và trả về [`DamageReport`].
    pub fn diff_and_commit(
        &mut self,
        scene: &Scene,
        physical_width: u32,
        physical_height: u32,
        scale: f64,
    ) -> DamageReport {
        self.diff(scene, physical_width, physical_height, scale, None)
    }

    /// Compute damage when the renderer preserves the top-left overlap on resize.
    /// Use the same text engine for this diff and for painting.
    /// A size change still requires presenting the new viewport with a `None` report.
    pub fn diff_and_commit_preserving_resize(
        &mut self,
        scene: &Scene,
        physical_width: u32,
        physical_height: u32,
        scale: f64,
        text_engine: &mut TextEngine,
    ) -> DamageReport {
        self.diff(
            scene,
            physical_width,
            physical_height,
            scale,
            Some(text_engine),
        )
    }

    fn diff(
        &mut self,
        scene: &Scene,
        physical_width: u32,
        physical_height: u32,
        scale: f64,
        text_engine: Option<&mut TextEngine>,
    ) -> DamageReport {
        let preserve_resize = text_engine.is_some();
        let (curr_clear, resize_safe) = stamp_scene(
            scene,
            physical_width,
            physical_height,
            scale,
            text_engine,
            &mut self.scratch_items,
        );

        let scale_bits = scale.to_bits();
        let resized = self.prev_width != physical_width || self.prev_height != physical_height;
        let previous_size = (self.prev_width, self.prev_height);
        let needs_full = !self.has_prev
            || (resized
                && !(preserve_resize
                    && self.prev_resize_safe
                    && resize_safe
                    && curr_clear.is_some()))
            || self.prev_scale_bits != scale_bits
            || self.prev_clear != curr_clear;

        if needs_full {
            self.commit_state(
                physical_width,
                physical_height,
                scale_bits,
                curr_clear,
                resize_safe,
            );
            return DamageReport::Full;
        }

        // Fast-path: khớp 100% từng lệnh -> 0 pixel thay đổi!
        if !resized && self.prev_items == self.scratch_items {
            return DamageReport::None;
        }

        self.scratch_raw_rects.clear();
        collect_diff_rects(
            &self.prev_items,
            &self.scratch_items,
            resized,
            &mut self.scratch_raw_rects,
        );

        if resized {
            let viewport = DamageRect::new(0, 0, physical_width, physical_height);
            self.scratch_raw_rects.retain_mut(|rect| {
                if let Some(visible) = rect.intersection(viewport) {
                    *rect = visible;
                    true
                } else {
                    false
                }
            });
            let shared_width = previous_size.0.min(physical_width);
            let shared_height = previous_size.1.min(physical_height);
            viewport.append_difference(
                DamageRect::new(0, 0, shared_width, shared_height),
                &mut self.scratch_raw_rects,
            );
        }

        // Nếu scene có BackdropBlur và vùng bẩn chạm vào phạm vi lấy mẫu blur của nó,
        // mở rộng damage ra toàn vùng kính mờ để đảm bảo nền mờ phía sau luôn khớp 100% pixel-exact!
        if !self.scratch_raw_rects.is_empty() {
            let scale_f = scale as f32;
            let full_clip = [0.0, 0.0, physical_width as f32, physical_height as f32];
            for cmd in scene.commands() {
                if let DrawCmd::BackdropBlur {
                    rect, blur_radius, ..
                } = cmd
                    && let Some(fb) = cmd_visual_bounds(cmd, scale_f, full_clip)
                    && let Some(blur_rect) =
                        DamageRect::from_f32_bounds(fb, physical_width, physical_height)
                {
                    let _ = rect;
                    let pad = (blur_radius.max(0.0) * scale_f).ceil() as u32 + 2;
                    let touched = self
                        .scratch_raw_rects
                        .iter()
                        .any(|d| d.intersects_or_near(blur_rect, pad));
                    if touched {
                        self.scratch_raw_rects.push(blur_rect);
                    }
                }
            }
        }

        self.commit_state(
            physical_width,
            physical_height,
            scale_bits,
            curr_clear,
            resize_safe,
        );

        if self.scratch_raw_rects.is_empty() {
            return DamageReport::None;
        }

        let screen_area = physical_width as u64 * physical_height as u64;
        // Each partial rectangle incurs clipping and display-list traversal.
        // Charge a small per-rectangle cost as well as the covered pixels.
        let region_cost = if resized {
            (screen_area / 128).max(1)
        } else {
            0
        };
        let merged = if resized {
            merge_damage_with_budget(&self.scratch_raw_rects, MAX_DAMAGE_RECTS, region_cost)
        } else {
            merge_damage_rects(&self.scratch_raw_rects, MAX_DAMAGE_RECTS)
        };
        if screen_area > 0 {
            let damaged_area: u64 = merged.iter().map(|r| r.area()).sum();
            let work =
                damaged_area.saturating_add(region_cost * merged.len().saturating_sub(1) as u64);
            if (work as f64 / screen_area as f64) >= FULL_REDRAW_AREA_RATIO {
                return DamageReport::Full;
            }
        }

        DamageReport::Partial(merged)
    }

    fn commit_state(
        &mut self,
        width: u32,
        height: u32,
        scale_bits: u64,
        clear: Option<(u8, u8, u8)>,
        resize_safe: bool,
    ) {
        self.has_prev = true;
        self.prev_width = width;
        self.prev_height = height;
        self.prev_scale_bits = scale_bits;
        self.prev_clear = clear;
        self.prev_resize_safe = resize_safe;
        std::mem::swap(&mut self.prev_items, &mut self.scratch_items);
    }
}

fn stamp_scene(
    scene: &Scene,
    physical_width: u32,
    physical_height: u32,
    scale: f64,
    mut text_engine: Option<&mut TextEngine>,
    out: &mut Vec<StampedCmd>,
) -> (Option<(u8, u8, u8)>, bool) {
    out.clear();
    let scale_f = scale as f32;
    // Apply the implicit viewport clip to bounds below. Leave it out of the
    // command hash so unchanged commands can survive a viewport resize.
    let root_clip = RasterClip::root([0.0, 0.0, f32::INFINITY, f32::INFINITY]);
    let mut clip_stack = vec![root_clip];
    let mut clear_color = None;
    let mut resize_safe = true;
    let track_resize = text_engine.is_some();
    let font_generation = text_engine
        .as_deref()
        .map_or(0, TextEngine::font_generation);

    for cmd in scene.commands() {
        match cmd {
            DrawCmd::Clear { r, g, b } => {
                clear_color = Some((*r, *g, *b));
            }
            DrawCmd::PushClip { rect } => {
                let parent = *clip_stack.last().unwrap_or(&root_clip);
                clip_stack.push(parent.push(*rect, 0.0, scale_f));
            }
            DrawCmd::PushRoundedClip { rect, radius } => {
                resize_safe = false;
                let parent = *clip_stack.last().unwrap_or(&root_clip);
                clip_stack.push(parent.push(*rect, *radius, scale_f));
            }
            DrawCmd::PopClip => {
                if clip_stack.len() > 1 {
                    clip_stack.pop();
                }
            }
            _ => {
                if matches!(
                    cmd,
                    DrawCmd::BackdropBlur { .. } | DrawCmd::CustomShader { .. }
                ) {
                    resize_safe = false;
                }
                let mut clip = *clip_stack.last().unwrap_or(&root_clip);
                if matches!(cmd, DrawCmd::DrawText { .. } | DrawCmd::DrawRichText { .. }) {
                    clip.bounds = snap_text_clip(clip.bounds);
                    clip.rounded_bounds = snap_text_clip(clip.rounded_bounds);
                }
                let active_clip = clip.bounds;
                let visual_bounds = match (cmd, text_engine.as_deref_mut()) {
                    (DrawCmd::DrawText { .. } | DrawCmd::DrawRichText { .. }, Some(_))
                        if active_clip[2].is_finite() && active_clip[3].is_finite() =>
                    {
                        // The clip is already a safe bound for all ink, including
                        // overflow. Cell text need only be shaped on the paint path.
                        (active_clip[2] > active_clip[0] && active_clip[3] > active_clip[1])
                            .then_some(active_clip)
                    }
                    (DrawCmd::DrawText { .. } | DrawCmd::DrawRichText { .. }, Some(engine)) => {
                        text_visual_bounds(cmd, scale_f, active_clip, engine)
                    }
                    _ => cmd_visual_bounds(cmd, scale_f, active_clip),
                };
                if let Some(fbounds) = visual_bounds
                    && let Some(bounds) =
                        DamageRect::from_f32_bounds(fbounds, physical_width, physical_height)
                {
                    out.push(StampedCmd {
                        hash: hash_cmd(cmd, clip, font_generation, scale_f),
                        bounds,
                        opaque_fill: track_resize
                            .then(|| {
                                opaque_fill_bounds(
                                    cmd,
                                    scale_f,
                                    active_clip,
                                    clip.radius,
                                    physical_width,
                                    physical_height,
                                )
                            })
                            .flatten(),
                        stroke_interior: track_resize
                            .then(|| stroke_interior(cmd, scale_f, physical_width, physical_height))
                            .flatten(),
                    });
                }
            }
        }
    }

    (clear_color, resize_safe)
}

/// So sánh 2 danh sách `StampedCmd` đảm bảo 100% đúng Z-order (không bao giờ sót old/new bounds).
fn collect_diff_rects(
    prev: &[StampedCmd],
    curr: &[StampedCmd],
    narrow: bool,
    out: &mut Vec<DamageRect>,
) {
    // 1. Bỏ qua đoạn đầu giống hệt nhau.
    let mut prefix = 0usize;
    let min_len = prev.len().min(curr.len());
    while prefix < min_len && prev[prefix] == curr[prefix] {
        prefix += 1;
    }

    // 2. Bỏ qua đoạn cuối giống hệt nhau.
    let mut suffix = 0usize;
    while suffix < (min_len - prefix)
        && prev[prev.len() - 1 - suffix] == curr[curr.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let prev_mid = &prev[prefix..prev.len() - suffix];
    let curr_mid = &curr[prefix..curr.len() - suffix];

    if prev_mid.len() == curr_mid.len() {
        // Trường hợp phổ biến nhất (95% tương tác UI: hover, focus, đổi chữ/giá trị 1 widget):
        // Chỉ thu thập đúng các chỉ số khác nhau, bỏ qua toàn bộ widget đứng im ở giữa!
        for (a, b) in prev_mid.iter().zip(curr_mid) {
            if a != b {
                a.append_change(*b, narrow, out);
            }
        }
    } else {
        // Khi có thêm/xóa phần tử (vd mở/đóng Tooltip, Dropdown, thêm Toast):
        // Dùng greedy in-order match để các mục còn giữ đúng thứ tự không bị đánh bẩn oan,
        // còn mọi mục thêm mới/bị xóa/đổi thứ tự đều đánh bẩn đầy đủ old & new bounds!
        let mut i = 0usize;
        let mut j = 0usize;
        while i < prev_mid.len() && j < curr_mid.len() {
            if prev_mid[i] == curr_mid[j] {
                i += 1;
                j += 1;
                continue;
            }
            // Nhìn trước tối đa 8 phần tử để khớp lại sau 1 chèn/xóa cục bộ.
            let look_curr = curr_mid[j + 1..]
                .iter()
                .take(8)
                .position(|c| *c == prev_mid[i]);
            let look_prev = prev_mid[i + 1..]
                .iter()
                .take(8)
                .position(|p| *p == curr_mid[j]);

            match (look_curr, look_prev) {
                (Some(dc), Some(dp)) if dc <= dp => {
                    for item in &curr_mid[j..=j + dc] {
                        item.append_bounds(narrow, out);
                    }
                    j += dc + 1;
                }
                (_, Some(dp)) => {
                    for item in &prev_mid[i..=i + dp] {
                        item.append_bounds(narrow, out);
                    }
                    i += dp + 1;
                }
                (Some(dc), None) => {
                    for item in &curr_mid[j..=j + dc] {
                        item.append_bounds(narrow, out);
                    }
                    j += dc + 1;
                }
                (None, None) => {
                    prev_mid[i].append_change(curr_mid[j], narrow, out);
                    i += 1;
                    j += 1;
                }
            }
        }
        for item in &prev_mid[i..] {
            item.append_bounds(narrow, out);
        }
        for item in &curr_mid[j..] {
            item.append_bounds(narrow, out);
        }
    }
}

/// Hợp nhất các vùng damage chồng lấn hoặc kề sát nhau (`MERGE_ADJACENT_PX`) và giới hạn <= `max_rects`.
pub fn merge_damage_rects(raw: &[DamageRect], max_rects: usize) -> Vec<DamageRect> {
    merge_damage_with_budget(raw, max_rects, u64::MAX)
}

fn merge_damage_with_budget(
    raw: &[DamageRect],
    max_rects: usize,
    max_extra_area: u64,
) -> Vec<DamageRect> {
    let mut rects: Vec<DamageRect> = Vec::with_capacity(raw.len().min(max_rects * 2));
    for &r in raw {
        if r.width == 0 || r.height == 0 {
            continue;
        }
        let mut merged = r;
        let mut changed = true;
        while changed {
            changed = false;
            let mut idx = 0;
            while idx < rects.len() {
                if merged.intersects(rects[idx])
                    || (merged.intersects_or_near(rects[idx], MERGE_ADJACENT_PX)
                        && (max_extra_area == u64::MAX
                            || merge_extra_area(merged, rects[idx]) <= max_extra_area))
                {
                    merged = merged.union(rects.swap_remove(idx));
                    changed = true;
                } else {
                    idx += 1;
                }
            }
        }
        rects.push(merged);
        // Bound the pairing work when a resize leaves many disjoint stroke bands.
        if max_extra_area != u64::MAX && max_rects > 0 && rects.len() > max_rects {
            merge_closest_pair(&mut rects);
        }
    }

    // Nếu số rect vượt quá `max_rects`, gộp cặp có phần diện tích phình thêm nhỏ nhất.
    while rects.len() > max_rects && max_rects > 0 {
        merge_closest_pair(&mut rects);
    }

    rects
}

fn merge_extra_area(a: DamageRect, b: DamageRect) -> u64 {
    let extra = a.intersection(b).map_or(0, DamageRect::area);
    a.union(b).area() - (a.area().saturating_add(b.area()) - extra)
}

fn merge_closest_pair(rects: &mut Vec<DamageRect>) {
    let mut best_pair = (0usize, 1usize);
    let mut best_waste = u64::MAX;
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let waste = merge_extra_area(rects[i], rects[j]);
            if waste < best_waste {
                best_waste = waste;
                best_pair = (i, j);
            }
        }
    }
    let (a, b) = best_pair;
    let mut combined = rects[a].union(rects[b]);
    rects.swap_remove(b);
    rects.swap_remove(a);
    let mut index = 0;
    while index < rects.len() {
        if combined.intersects(rects[index]) {
            combined = combined.union(rects.swap_remove(index));
            index = 0;
        } else {
            index += 1;
        }
    }
    rects.push(combined);
}
