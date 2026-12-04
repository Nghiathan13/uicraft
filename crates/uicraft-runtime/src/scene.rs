//! Display List (`Scene`) trung lập — tách hoàn toàn lời gọi vẽ của ứng dụng (`App::paint`)
//! khỏi backend thực thi (`SoftwareRenderer` CPU hoặc `GpuBackend` wgpu).
//!
//! Dùng `Cow<'static, str>` cho `DrawCmd::DrawText` để nhãn tĩnh **0 cấp phát bộ nhớ** mỗi frame.

use std::borrow::Cow;

use uicraft_behaviors::{Rect, Size};

use crate::image::ImageData;
use crate::path::{PathFillRule, StrokeStyle, VectorPath};
use crate::svg::SvgIcon;
use crate::text::{TextOverflow, TextRun, TextStyle};

/// Màu RGBA 8-bit trung lập (không phụ thuộc `tiny-skia` hay `wgpu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::from_rgba8(0, 0, 0, 0);

    pub const fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Chuyển sang `[r, g, b, a]` chuẩn hóa `0.0..=1.0` dùng cho GPU shader.
    #[inline]
    pub fn to_f32_rgba(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    #[cfg(feature = "software")]
    #[inline]
    pub(crate) fn to_tiny_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

/// Căn lề văn bản trong `DrawCmd::DrawText` và `DrawCmd::DrawRichText`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Một lệnh vẽ nguyên tử trong Display List.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCmd {
    Clear {
        r: u8,
        g: u8,
        b: u8,
    },
    FillRoundedRect {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    /// Tô hình chữ nhật bo góc bằng dải màu tuyến tính (`angle_rad`: 0 = trái→phải, π/2 = trên→dưới).
    FillLinearGradient {
        rect: Rect,
        radius: f32,
        angle_rad: f32,
        start_color: Color,
        end_color: Color,
    },
    /// Tô hình chữ nhật bo góc bằng dải màu hướng tâm (`center` chuẩn hóa `[0..1, 0..1]`).
    FillRadialGradient {
        rect: Rect,
        radius: f32,
        center: [f32; 2],
        start_color: Color,
        end_color: Color,
    },
    StrokeRoundedRect {
        rect: Rect,
        radius: f32,
        width: f32,
        color: Color,
    },
    BoxShadow {
        rect: Rect,
        radius: f32,
        blur: f32,
        offset_x: f32,
        offset_y: f32,
        color: Color,
    },
    PushClip {
        rect: Rect,
    },
    /// Đẩy vùng cắt bo góc (anti-aliased SDF trên GPU & Mask trên CPU). Gỡ bằng [`PaintCx::pop_clip`].
    PushRoundedClip {
        rect: Rect,
        radius: f32,
    },
    PopClip,
    DrawText {
        rect: Rect,
        text: Cow<'static, str>,
        style: TextStyle,
        align: TextAlign,
    },
    /// Vẽ văn bản Rich Text nhiều `TextRun` (trộn màu, font, đậm/nghiêng, gạch chân, nền highlight & Color Emoji).
    DrawRichText {
        rect: Rect,
        runs: Vec<TextRun>,
        align: TextAlign,
        overflow: TextOverflow,
    },
    /// Vẽ ảnh RGBA8 hoặc icon (hỗ trợ bo góc SDF + tint màu) từ Texture Atlas trên GPU & CPU fallback.
    DrawImage {
        rect: Rect,
        image: ImageData,
        radius: f32,
        tint: Color,
    },
    /// Hiệu ứng kính mờ (Glassmorphism): làm mờ nội dung nền phía sau `rect` theo `blur_radius`
    /// kèm bo góc SDF `radius` và phủ lớp màu bán trong suốt `tint` (hỗ trợ cả GPU & CPU).
    BackdropBlur {
        rect: Rect,
        radius: f32,
        blur_radius: f32,
        tint: Color,
    },
    /// Tô đường dẫn vector 2D (Bézier / SVG path) với `PathFillRule::NonZero | EvenOdd`.
    FillPath {
        path: VectorPath,
        fill_rule: PathFillRule,
        color: Color,
    },
    /// Vẽ nét viền đường dẫn vector 2D (`StrokeStyle`: độ dày, đầu mút, nối góc, nét đứt).
    StrokePath {
        path: VectorPath,
        stroke: StrokeStyle,
        color: Color,
    },
    /// Vẽ biểu tượng SVG nhẹ (`SvgIcon`, 0 external deps) sắc nét ở mọi mật độ DPI.
    DrawSvg {
        rect: Rect,
        icon: SvgIcon,
        color: Color,
    },
    /// Escape hatch Custom GPU WGSL Fragment Shader (`fn fs_custom(in: CustomIn) -> vec4<f32>`),
    /// tự động tôn trọng bo góc SDF, `clip_stack`, Z-order và `DamageTracker`, kèm `fallback_color` cho CPU.
    CustomShader {
        rect: Rect,
        radius: f32,
        shader_id: u64,
        wgsl_body: Cow<'static, str>,
        uniforms: Vec<[f32; 4]>,
        fallback_color: Color,
    },
}

/// Toàn bộ danh sách lệnh vẽ của 1 khung hình (tái sử dụng bộ nhớ giữa các frame).
#[derive(Debug, Default, Clone)]
pub struct Scene {
    commands: Vec<DrawCmd>,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            commands: Vec::with_capacity(256),
        }
    }

    pub fn clear_commands(&mut self) {
        self.commands.clear();
    }

    pub fn push(&mut self, cmd: DrawCmd) {
        self.commands.push(cmd);
    }

    pub fn commands(&self) -> &[DrawCmd] {
        &self.commands
    }
}

/// Ngữ cảnh vẽ 2D + Text truyền vào [`crate::App::paint`].
/// Ghi lệnh siêu nhanh vào [`Scene`] (Display List) để chạy đồng nhất trên cả GPU (`wgpu`),
/// CPU (`tiny-skia`) lẫn headless test!
pub struct PaintCx<'a> {
    viewport: Size,
    scale_factor: f64,
    scene: &'a mut Scene,
}

impl<'a> PaintCx<'a> {
    pub fn new(viewport: Size, scene: &'a mut Scene) -> Self {
        Self::new_with_scale(viewport, scene, 1.0)
    }

    /// Create a paint context for a surface with the given device-pixel scale.
    pub fn new_with_scale(viewport: Size, scene: &'a mut Scene, scale_factor: f64) -> Self {
        Self {
            viewport,
            scale_factor: f64::from((scale_factor as f32).max(0.01)),
            scene,
        }
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }

    pub fn scale_factor(&self) -> f64 {
        self.scale_factor
    }

    /// Nối toàn bộ draw command của một [`Scene`] đã dựng sẵn vào scene hiện tại.
    ///
    /// Dùng cho các escape hatch cần `TextEngine` (vd syntax-highlighted code panel) mà
    /// `App::paint` không có engine: dựng scene trong `layout_window_with_text` rồi replay.
    pub fn append_scene(&mut self, scene: &Scene) {
        self.scene.commands.extend(scene.commands.iter().cloned());
    }

    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        self.scene.push(DrawCmd::Clear { r, g, b });
    }

    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        self.scene.push(DrawCmd::FillRoundedRect {
            rect,
            radius,
            color,
        });
    }

    /// Tô hình chữ nhật bo góc bằng Linear Gradient (1 draw call trên GPU SDF shader + hỗ trợ CPU fallback).
    pub fn fill_linear_gradient(
        &mut self,
        rect: Rect,
        radius: f32,
        angle_rad: f32,
        start_color: Color,
        end_color: Color,
    ) {
        self.scene.push(DrawCmd::FillLinearGradient {
            rect,
            radius,
            angle_rad,
            start_color,
            end_color,
        });
    }

    /// Tô hình chữ nhật bo góc bằng Radial Gradient từ `center` (chuẩn hóa `[0.0..1.0]`).
    pub fn fill_radial_gradient(
        &mut self,
        rect: Rect,
        radius: f32,
        center: [f32; 2],
        start_color: Color,
        end_color: Color,
    ) {
        self.scene.push(DrawCmd::FillRadialGradient {
            rect,
            radius,
            center,
            start_color,
            end_color,
        });
    }

    /// Draw an inside border with edges and thickness snapped to physical pixels.
    /// Rounded corners are antialiased.
    pub fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.scene.push(DrawCmd::StrokeRoundedRect {
            rect,
            radius,
            width,
            color,
        });
    }

    /// Vẽ đổ bóng mềm cho thẻ, popup, dropdown hoặc modal dialog.
    pub fn draw_shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        blur: f32,
        offset_x: f32,
        offset_y: f32,
        color: Color,
    ) {
        self.scene.push(DrawCmd::BoxShadow {
            rect,
            radius,
            blur,
            offset_x,
            offset_y,
            color,
        });
    }

    /// Đẩy vùng cắt (clipping rect) — mọi lệnh vẽ sau đó sẽ bị cắt gọn trong vùng giao của stack clip.
    pub fn push_clip(&mut self, rect: Rect) {
        self.scene.push(DrawCmd::PushClip { rect });
    }

    /// Đẩy vùng cắt bo góc (anti-aliased SDF mask) — gỡ ra bằng [`Self::pop_clip`].
    pub fn push_rounded_clip(&mut self, rect: Rect, radius: f32) {
        self.scene.push(DrawCmd::PushRoundedClip { rect, radius });
    }

    /// Gỡ vùng cắt trên cùng khỏi stack clip.
    pub fn pop_clip(&mut self) {
        self.scene.push(DrawCmd::PopClip);
    }

    pub fn draw_text_centered(&mut self, rect: Rect, text: &str, style: TextStyle) {
        self.scene.push(DrawCmd::DrawText {
            rect,
            text: Cow::Owned(text.to_string()),
            style,
            align: TextAlign::Center,
        });
    }

    pub fn draw_text_left(&mut self, rect: Rect, text: &str, style: TextStyle) {
        self.scene.push(DrawCmd::DrawText {
            rect,
            text: Cow::Owned(text.to_string()),
            style,
            align: TextAlign::Left,
        });
    }

    /// Zero-alloc cho nhãn tĩnh (`&'static str`) hoặc chuyển quyền `String` không copy thừa!
    pub fn draw_text_centered_cow(
        &mut self,
        rect: Rect,
        text: impl Into<Cow<'static, str>>,
        style: TextStyle,
    ) {
        self.scene.push(DrawCmd::DrawText {
            rect,
            text: text.into(),
            style,
            align: TextAlign::Center,
        });
    }

    /// Zero-alloc cho nhãn tĩnh (`&'static str`) hoặc chuyển quyền `String` không copy thừa!
    pub fn draw_text_left_cow(
        &mut self,
        rect: Rect,
        text: impl Into<Cow<'static, str>>,
        style: TextStyle,
    ) {
        self.scene.push(DrawCmd::DrawText {
            rect,
            text: text.into(),
            style,
            align: TextAlign::Left,
        });
    }

    /// Vẽ văn bản căn phải.
    pub fn draw_text_right(&mut self, rect: Rect, text: &str, style: TextStyle) {
        self.scene.push(DrawCmd::DrawText {
            rect,
            text: Cow::Owned(text.to_string()),
            style,
            align: TextAlign::Right,
        });
    }

    /// Vẽ văn bản với căn lề bất kỳ (`Left`, `Center`, `Right`, `Justify`) — zero-alloc với `&'static str`.
    pub fn draw_text_aligned(
        &mut self,
        rect: Rect,
        text: impl Into<Cow<'static, str>>,
        style: TextStyle,
        align: TextAlign,
    ) {
        self.scene.push(DrawCmd::DrawText {
            rect,
            text: text.into(),
            style,
            align,
        });
    }

    /// Place a single line of text at the vertical center of its bounds.
    /// `align` controls horizontal alignment within the available width.
    pub fn draw_text_line(
        &mut self,
        bounds: Rect,
        text: impl Into<Cow<'static, str>>,
        style: TextStyle,
        align: TextAlign,
    ) {
        let line_height = (style.size * style.line_height_multiplier(align)).max(1.0);
        let height = f64::from(line_height).min(bounds.height);
        if bounds.width > 0.0 && height > 0.0 {
            self.draw_text_aligned(
                Rect {
                    y: bounds.y + (bounds.height - height) * 0.5,
                    height,
                    ..bounds
                },
                text,
                style,
                align,
            );
        }
    }

    /// Vẽ đoạn văn **Rich Text** gồm nhiều [`TextRun`] (trộn màu, font, đậm/nghiêng, gạch chân,
    /// nền highlight, Color Emoji và tùy chọn cắt dấu `…`).
    pub fn draw_rich_text(
        &mut self,
        rect: Rect,
        runs: Vec<TextRun>,
        align: TextAlign,
        overflow: TextOverflow,
    ) {
        self.scene.push(DrawCmd::DrawRichText {
            rect,
            runs,
            align,
            overflow,
        });
    }

    /// Vẽ ảnh RGBA8 hoặc avatar bo góc (tự động tải vào GPU `ImageAtlas` hoặc vẽ trực tiếp trên CPU).
    /// Truyền `tint = Color::from_rgb8(255, 255, 255)` để giữ nguyên màu gốc.
    pub fn draw_image(&mut self, rect: Rect, image: ImageData, radius: f32, tint: Color) {
        self.scene.push(DrawCmd::DrawImage {
            rect,
            image,
            radius,
            tint,
        });
    }

    /// Tiện ích vẽ icon đơn sắc (tạo từ `ImageData::from_alpha_mask`) nhuộm theo màu `color`.
    pub fn draw_icon(&mut self, rect: Rect, icon: ImageData, color: Color) {
        self.draw_image(rect, icon, 0.0, color);
    }

    /// Hiệu ứng kính mờ Glassmorphism: làm mờ nền phía sau `rect` theo `blur_radius` (logical px)
    /// kèm bo góc `radius` và lớp phủ màu `tint` (hoạt động đồng nhất trên GPU & CPU + Partial Damage).
    pub fn backdrop_blur(&mut self, rect: Rect, radius: f32, blur_radius: f32, tint: Color) {
        self.scene.push(DrawCmd::BackdropBlur {
            rect,
            radius,
            blur_radius,
            tint,
        });
    }

    /// Tô vùng kín của đường dẫn vector 2D [`VectorPath`] trên cả CPU & GPU.
    pub fn fill_path(&mut self, path: VectorPath, fill_rule: PathFillRule, color: Color) {
        self.scene.push(DrawCmd::FillPath {
            path,
            fill_rule,
            color,
        });
    }

    /// Vẽ nét viền cho đường dẫn vector 2D [`VectorPath`] trên cả CPU & GPU.
    pub fn stroke_path(&mut self, path: VectorPath, stroke: StrokeStyle, color: Color) {
        self.scene.push(DrawCmd::StrokePath {
            path,
            stroke,
            color,
        });
    }

    /// Vẽ biểu tượng SVG nhẹ [`SvgIcon`] tự scale theo `rect` & DPI (nhuộm `currentColor` theo `color`).
    pub fn draw_svg(&mut self, rect: Rect, icon: SvgIcon, color: Color) {
        self.scene.push(DrawCmd::DrawSvg { rect, icon, color });
    }

    /// Vẽ một Custom WGSL Fragment Shader tùy biến (`fn fs_custom(in: CustomIn) -> vec4<f32>`)
    /// với tối đa 16 `vec4<f32>` uniforms (`sys.user_data[0..16]`) và màu dự phòng cho CPU backend.
    pub fn draw_custom_shader(
        &mut self,
        rect: Rect,
        radius: f32,
        wgsl_body: impl Into<Cow<'static, str>>,
        uniforms: Vec<[f32; 4]>,
        fallback_color: Color,
    ) {
        let body = wgsl_body.into();
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for &b in body.as_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.scene.push(DrawCmd::CustomShader {
            rect,
            radius,
            shader_id: h,
            wgsl_body: body,
            uniforms,
            fallback_color,
        });
    }
}

/// Giao 2 hình chữ nhật (tọa độ vật lý `f32`: `[x0, y0, x1, y1]`).
#[inline]
pub(crate) fn intersect_clip(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = a[2].min(b[2]).max(x0);
    let y1 = a[3].min(b[3]).max(y0);
    [x0, y0, x1, y1]
}
