//! State-Driven Unstyled Styling (chuẩn **Reka UI** `data-*` attributes) + **WCAG 2.2 Contrast Helper**.
//!
//! Nguyên tắc: Thư viện **KHÔNG chứa màu sắc hay theme cứng**.
//! User toàn quyền tự định nghĩa [`BoxStyle`] và gắn các nhánh trạng thái qua [`Style::when`]
//! (hoặc dùng Escape Hatch tự vẽ trực tiếp bằng `PaintCx`). Mọi thuộc tính đều biên dịch thẳng
//! xuống `PaintCx` (GPU 1-draw-call SDF Shader + CPU fallback + Exact Pixel Damage 100%).

use std::borrow::Cow;
use std::ops::{BitAnd, BitOr, BitOrAssign};

use uicraft_behaviors::{Orientation, PopupSide, Rect};

use crate::scene::{Color, PaintCx, TextAlign};
use crate::text::{FontFamily, SubpixelMode, TextOverflow, TextStyle};

/// Bộ cờ trạng thái nhẹ (16-bit `Copy`), tương đương trực tiếp các thuộc tính `data-*` của Reka UI:
/// `data-hover`, `data-pressed`, `data-focused`, `data-focus-visible`, `data-state="open|checked"`,
/// `data-highlighted`, `data-selected`, `data-disabled`, `data-invalid`, `data-readonly`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PartStateFlags(u16);

impl PartStateFlags {
    pub const NONE: Self = Self(0);
    pub const HOVER: Self = Self(1 << 0);
    pub const PRESSED: Self = Self(1 << 1);
    pub const FOCUSED: Self = Self(1 << 2);
    pub const FOCUS_VISIBLE: Self = Self(1 << 3);
    pub const OPEN: Self = Self(1 << 4);
    pub const CHECKED: Self = Self(1 << 5);
    pub const INDETERMINATE: Self = Self(1 << 6);
    pub const SELECTED: Self = Self(1 << 7);
    pub const HIGHLIGHTED: Self = Self(1 << 8);
    pub const DISABLED: Self = Self(1 << 9);
    pub const INVALID: Self = Self(1 << 10);
    pub const READ_ONLY: Self = Self(1 << 11);

    #[inline]
    pub const fn bits(self) -> u16 {
        self.0
    }

    #[inline]
    pub const fn from_bits_truncate(bits: u16) -> Self {
        Self(bits & 0x0FFF)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn with(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }
}

impl BitOr for PartStateFlags {
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for PartStateFlags {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for PartStateFlags {
    type Output = Self;

    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Ngữ cảnh trạng thái hoàn chỉnh của 1 Unstyled Part tại khung hình hiện tại.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PartState {
    pub flags: PartStateFlags,
    pub orientation: Option<Orientation>,
    pub side: Option<PopupSide>,
    /// Tiến độ hoạt ảnh (`0.0..=1.0`) từ `Tween`/`Spring` (vd cho `Sheet`, `Accordion`, `Switch`).
    pub progress: f32,
}

impl PartState {
    pub const fn new() -> Self {
        Self {
            flags: PartStateFlags::NONE,
            orientation: None,
            side: None,
            progress: 0.0,
        }
    }

    pub const fn with_flag(mut self, flag: PartStateFlags, enabled: bool) -> Self {
        self.flags = self.flags.with(flag, enabled);
        self
    }

    pub const fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = Some(orientation);
        self
    }

    pub const fn with_side(mut self, side: PopupSide) -> Self {
        self.side = Some(side);
        self
    }

    pub const fn with_progress(mut self, progress: f32) -> Self {
        self.progress = progress;
        self
    }

    #[inline]
    pub const fn matches(&self, required: PartStateFlags) -> bool {
        self.flags.contains(required)
    }

    #[inline]
    pub const fn is_hovered(&self) -> bool {
        self.flags.contains(PartStateFlags::HOVER)
    }

    #[inline]
    pub const fn is_pressed(&self) -> bool {
        self.flags.contains(PartStateFlags::PRESSED)
    }

    #[inline]
    pub const fn is_focused(&self) -> bool {
        self.flags.contains(PartStateFlags::FOCUSED)
    }

    #[inline]
    pub const fn is_focus_visible(&self) -> bool {
        self.flags.contains(PartStateFlags::FOCUS_VISIBLE)
    }

    #[inline]
    pub const fn is_open(&self) -> bool {
        self.flags.contains(PartStateFlags::OPEN)
    }

    #[inline]
    pub const fn is_checked(&self) -> bool {
        self.flags.contains(PartStateFlags::CHECKED)
    }

    #[inline]
    pub const fn is_selected(&self) -> bool {
        self.flags.contains(PartStateFlags::SELECTED)
    }

    #[inline]
    pub const fn is_highlighted(&self) -> bool {
        self.flags.contains(PartStateFlags::HIGHLIGHTED)
    }

    #[inline]
    pub const fn is_disabled(&self) -> bool {
        self.flags.contains(PartStateFlags::DISABLED)
    }
}

/// Kiểu nền thuần dữ liệu (Solid, Linear Gradient hoặc Radial Gradient) biên dịch thẳng xuống SDF Shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Background {
    Solid(Color),
    LinearGradient {
        angle_rad: f32,
        start: Color,
        end: Color,
    },
    RadialGradient {
        center: [f32; 2],
        start: Color,
        end: Color,
    },
}

/// Mô tả bóng đổ mềm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxShadowSpec {
    pub blur: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub color: Color,
}

/// Mô tả hiệu ứng kính mờ nền phía sau (`BackdropBlur` / Glassmorphism).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackdropBlurSpec {
    pub blur_radius: f32,
    pub tint: Color,
}

/// Mô tả thị giác thuần dữ liệu (opt-in, không áp đặt giá trị mặc định thẩm mỹ).
/// Các trường đều là `Option` để hợp nhất nhiều tầng trạng thái gọn sạch.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BoxStyle {
    pub background: Option<Background>,
    pub backdrop_blur: Option<BackdropBlurSpec>,
    pub border_color: Option<Color>,
    pub border_width: Option<f32>,
    pub radius: Option<f32>,
    pub shadow: Option<BoxShadowSpec>,
    pub focus_ring_color: Option<Color>,
    pub focus_ring_width: Option<f32>,
    pub focus_ring_offset: Option<f32>,
    pub text_color: Option<(u8, u8, u8)>,
    pub font_size: Option<f32>,
    pub font_bold: Option<bool>,
    pub font_family: Option<FontFamily>,
    pub font_weight: Option<u16>,
    pub font_italic: Option<bool>,
    pub text_underline: Option<bool>,
    pub text_strikethrough: Option<bool>,
    pub text_overflow: Option<TextOverflow>,
    pub subpixel: Option<SubpixelMode>,
    pub text_align: Option<TextAlign>,
    pub clip_rounded: Option<bool>,
}

impl BoxStyle {
    pub const fn new() -> Self {
        Self {
            background: None,
            backdrop_blur: None,
            border_color: None,
            border_width: None,
            radius: None,
            shadow: None,
            focus_ring_color: None,
            focus_ring_width: None,
            focus_ring_offset: None,
            text_color: None,
            font_size: None,
            font_bold: None,
            font_family: None,
            font_weight: None,
            font_italic: None,
            text_underline: None,
            text_strikethrough: None,
            text_overflow: None,
            subpixel: None,
            text_align: None,
            clip_rounded: None,
        }
    }

    pub const fn bg(mut self, color: Color) -> Self {
        self.background = Some(Background::Solid(color));
        self
    }

    pub const fn linear_gradient(mut self, angle_rad: f32, start: Color, end: Color) -> Self {
        self.background = Some(Background::LinearGradient {
            angle_rad,
            start,
            end,
        });
        self
    }

    pub const fn radial_gradient(mut self, center: [f32; 2], start: Color, end: Color) -> Self {
        self.background = Some(Background::RadialGradient { center, start, end });
        self
    }

    pub const fn border(mut self, width: f32, color: Color) -> Self {
        self.border_width = Some(width);
        self.border_color = Some(color);
        self
    }

    pub const fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub const fn shadow(mut self, blur: f32, offset_x: f32, offset_y: f32, color: Color) -> Self {
        self.shadow = Some(BoxShadowSpec {
            blur,
            offset_x,
            offset_y,
            color,
        });
        self
    }

    pub const fn backdrop_blur(mut self, blur_radius: f32, tint: Color) -> Self {
        self.backdrop_blur = Some(BackdropBlurSpec { blur_radius, tint });
        self
    }

    pub const fn focus_ring(mut self, width: f32, offset: f32, color: Color) -> Self {
        self.focus_ring_width = Some(width);
        self.focus_ring_offset = Some(offset);
        self.focus_ring_color = Some(color);
        self
    }

    pub const fn text(mut self, size: f32, bold: bool, rgb: (u8, u8, u8)) -> Self {
        self.font_size = Some(size);
        self.font_bold = Some(bold);
        self.text_color = Some(rgb);
        self
    }

    pub const fn text_color(mut self, rgb: (u8, u8, u8)) -> Self {
        self.text_color = Some(rgb);
        self
    }

    pub const fn text_align(mut self, align: TextAlign) -> Self {
        self.text_align = Some(align);
        self
    }

    pub const fn font_family(mut self, family: FontFamily) -> Self {
        self.font_family = Some(family);
        self
    }

    pub const fn font_weight(mut self, weight: u16) -> Self {
        self.font_weight = Some(weight);
        self
    }

    pub const fn font_italic(mut self, italic: bool) -> Self {
        self.font_italic = Some(italic);
        self
    }

    pub const fn text_underline(mut self, underline: bool) -> Self {
        self.text_underline = Some(underline);
        self
    }

    pub const fn text_strikethrough(mut self, strikethrough: bool) -> Self {
        self.text_strikethrough = Some(strikethrough);
        self
    }

    pub const fn text_overflow(mut self, overflow: TextOverflow) -> Self {
        self.text_overflow = Some(overflow);
        self
    }

    pub const fn subpixel(mut self, subpixel: SubpixelMode) -> Self {
        self.subpixel = Some(subpixel);
        self
    }

    pub const fn clip_rounded(mut self, clip: bool) -> Self {
        self.clip_rounded = Some(clip);
        self
    }

    /// Ghi đè các trường có giá trị (`Some`) từ `overlay` lên `self`.
    pub const fn merge(self, overlay: &Self) -> Self {
        Self {
            background: if overlay.background.is_some() {
                overlay.background
            } else {
                self.background
            },
            backdrop_blur: if overlay.backdrop_blur.is_some() {
                overlay.backdrop_blur
            } else {
                self.backdrop_blur
            },
            border_color: if overlay.border_color.is_some() {
                overlay.border_color
            } else {
                self.border_color
            },
            border_width: if overlay.border_width.is_some() {
                overlay.border_width
            } else {
                self.border_width
            },
            radius: if overlay.radius.is_some() {
                overlay.radius
            } else {
                self.radius
            },
            shadow: if overlay.shadow.is_some() {
                overlay.shadow
            } else {
                self.shadow
            },
            focus_ring_color: if overlay.focus_ring_color.is_some() {
                overlay.focus_ring_color
            } else {
                self.focus_ring_color
            },
            focus_ring_width: if overlay.focus_ring_width.is_some() {
                overlay.focus_ring_width
            } else {
                self.focus_ring_width
            },
            focus_ring_offset: if overlay.focus_ring_offset.is_some() {
                overlay.focus_ring_offset
            } else {
                self.focus_ring_offset
            },
            text_color: if overlay.text_color.is_some() {
                overlay.text_color
            } else {
                self.text_color
            },
            font_size: if overlay.font_size.is_some() {
                overlay.font_size
            } else {
                self.font_size
            },
            font_bold: if overlay.font_bold.is_some() {
                overlay.font_bold
            } else {
                self.font_bold
            },
            font_family: if overlay.font_family.is_some() {
                overlay.font_family
            } else {
                self.font_family
            },
            font_weight: if overlay.font_weight.is_some() {
                overlay.font_weight
            } else {
                self.font_weight
            },
            font_italic: if overlay.font_italic.is_some() {
                overlay.font_italic
            } else {
                self.font_italic
            },
            text_underline: if overlay.text_underline.is_some() {
                overlay.text_underline
            } else {
                self.text_underline
            },
            text_strikethrough: if overlay.text_strikethrough.is_some() {
                overlay.text_strikethrough
            } else {
                self.text_strikethrough
            },
            text_overflow: if overlay.text_overflow.is_some() {
                overlay.text_overflow
            } else {
                self.text_overflow
            },
            subpixel: if overlay.subpixel.is_some() {
                overlay.subpixel
            } else {
                self.subpixel
            },
            text_align: if overlay.text_align.is_some() {
                overlay.text_align
            } else {
                self.text_align
            },
            clip_rounded: if overlay.clip_rounded.is_some() {
                overlay.clip_rounded
            } else {
                self.clip_rounded
            },
        }
    }

    /// Biên dịch [`BoxStyle`] trực tiếp thành lệnh Display List trên [`PaintCx`].
    pub fn paint(&self, cx: &mut PaintCx, rect: Rect, text: Option<Cow<'static, str>>) {
        let radius = self.radius.unwrap_or(0.0);

        if let Some(sh) = self.shadow {
            cx.draw_shadow(rect, radius, sh.blur, sh.offset_x, sh.offset_y, sh.color);
        }

        if let Some(bb) = self.backdrop_blur {
            cx.backdrop_blur(rect, radius, bb.blur_radius, bb.tint);
        }

        if let Some(bg) = self.background {
            match bg {
                Background::Solid(color) => cx.fill_rounded_rect(rect, radius, color),
                Background::LinearGradient {
                    angle_rad,
                    start,
                    end,
                } => cx.fill_linear_gradient(rect, radius, angle_rad, start, end),
                Background::RadialGradient { center, start, end } => {
                    cx.fill_radial_gradient(rect, radius, center, start, end)
                }
            }
        }

        if let (Some(width), Some(color)) = (self.border_width, self.border_color)
            && width > 0.0
        {
            cx.stroke_rounded_rect(rect, radius, width, color);
        }

        if let (Some(ring_w), Some(ring_color)) = (self.focus_ring_width, self.focus_ring_color)
            && ring_w > 0.0
        {
            let off = self.focus_ring_offset.unwrap_or(2.0) as f64;
            let ring_rect = Rect {
                x: rect.x - off,
                y: rect.y - off,
                width: rect.width + off * 2.0,
                height: rect.height + off * 2.0,
            };
            cx.stroke_rounded_rect(
                ring_rect,
                (radius + off as f32).max(0.0),
                ring_w,
                ring_color,
            );
        }

        if let Some(label) = text
            && !label.is_empty()
        {
            let clipped = self.clip_rounded == Some(true);
            if clipped {
                if radius > 0.0 {
                    cx.push_rounded_clip(rect, radius);
                } else {
                    cx.push_clip(rect);
                }
            }
            let align = self.text_align.unwrap_or(TextAlign::Center);
            cx.draw_text_aligned(rect, label, self.resolved_text_style(), align);
            if clipped {
                cx.pop_clip();
            }
        }
    }

    pub(crate) fn resolved_text_style(&self) -> TextStyle {
        TextStyle {
            size: self.font_size.unwrap_or(14.0),
            bold: self.font_bold.unwrap_or(false),
            rgb: self.text_color.unwrap_or((255, 255, 255)),
            family: self.font_family.unwrap_or(FontFamily::SansSerif),
            weight: self.font_weight,
            italic: self.font_italic.unwrap_or(false),
            underline: self.text_underline.unwrap_or(false),
            strikethrough: self.text_strikethrough.unwrap_or(false),
            overflow: self.text_overflow.unwrap_or(TextOverflow::Clip),
            subpixel: self.subpixel.unwrap_or(SubpixelMode::None),
            ..TextStyle::default()
        }
    }
}

/// Bộ quy tắc style theo trạng thái (`Style::new().base(...).when(PartStateFlags::HOVER, ...)`),
/// tương đương selector `[data-state=open]`, `[data-hover]`, `[data-focus-visible]` của Reka UI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Style {
    base: BoxStyle,
    variants: Vec<(PartStateFlags, BoxStyle)>,
}

impl Style {
    pub const fn new() -> Self {
        Self {
            base: BoxStyle::new(),
            variants: Vec::new(),
        }
    }

    pub fn base(mut self, style: BoxStyle) -> Self {
        self.base = style;
        self
    }

    /// Đăng ký một biến thể style chỉ áp dụng khi [`PartState`] thỏa toàn bộ cờ `when`.
    /// Các biến thể đăng ký sau có độ ưu tiên cao hơn nếu cùng khớp.
    pub fn when(mut self, when: PartStateFlags, style: BoxStyle) -> Self {
        self.variants.push((when, style));
        self
    }

    /// Transform state overlays while preserving the base style and rule order.
    pub fn map_variants(
        mut self,
        mut map: impl FnMut(PartStateFlags, BoxStyle) -> BoxStyle,
    ) -> Self {
        for (flags, overlay) in &mut self.variants {
            *overlay = map(*flags, *overlay);
        }
        self
    }

    /// Giải ra [`BoxStyle`] cuối cùng cho `state` hiện tại (không cấp phát bộ nhớ!).
    pub fn resolve(&self, state: &PartState) -> BoxStyle {
        let mut resolved = self.base;
        for (req, overlay) in &self.variants {
            if state.matches(*req) {
                resolved = resolved.merge(overlay);
            }
        }
        resolved
    }
}

// ============================================================================
// Tiện ích Kiểm tra Độ Tương Phản WCAG 2.2 (Opt-in cho Design System của User)
// ============================================================================

/// Mức độ tương phản theo chuẩn **W3C WCAG 2.2**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WcagLevel {
    /// Văn bản thường mức AA (`>= 4.5:1` — WCAG 1.4.3).
    AaNormal,
    /// Văn bản lớn (>= 18pt hoặc >= 14pt đậm) mức AA (`>= 3.0:1` — WCAG 1.4.3).
    AaLarge,
    /// Văn bản thường mức AAA (`>= 7.0:1` — WCAG 1.4.6).
    AaaNormal,
    /// Văn bản lớn mức AAA (`>= 4.5:1` — WCAG 1.4.6).
    AaaLarge,
    /// Thành phần đồ họa & viền/focus ring UI (`>= 3.0:1` — WCAG 1.4.11 Non-text Contrast).
    UiComponent,
}

impl WcagLevel {
    pub const fn min_ratio(self) -> f64 {
        match self {
            Self::AaNormal | Self::AaaLarge => 4.5,
            Self::AaLarge | Self::UiComponent => 3.0,
            Self::AaaNormal => 7.0,
        }
    }
}

#[inline]
fn srgb_channel_to_linear(c8: u8) -> f64 {
    let c = c8 as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Tính độ sáng tương đối (Relative Luminance `0.0..=1.0`) đúng công thức W3C WCAG 2.2.
pub fn relative_luminance(color: Color) -> f64 {
    0.2126 * srgb_channel_to_linear(color.r)
        + 0.7152 * srgb_channel_to_linear(color.g)
        + 0.0722 * srgb_channel_to_linear(color.b)
}

/// Tính tỷ số tương phản **WCAG 2.2** trong khoảng `[1.0, 21.0]` giữa màu chữ/icon (`fg`) và nền (`bg`).
/// Nếu `fg` có độ mờ alpha (`a < 255`), tự động trộn alpha `fg` trên nền `bg` trước khi đo!
pub fn contrast_ratio(fg: Color, bg: Color) -> f64 {
    let eff_fg = if fg.a < 255 {
        let a = fg.a as f64 / 255.0;
        let inv = 1.0 - a;
        Color::from_rgb8(
            (fg.r as f64 * a + bg.r as f64 * inv).round() as u8,
            (fg.g as f64 * a + bg.g as f64 * inv).round() as u8,
            (fg.b as f64 * a + bg.b as f64 * inv).round() as u8,
        )
    } else {
        fg
    };

    let l1 = relative_luminance(eff_fg);
    let l2 = relative_luminance(bg);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Kiểm tra cặp màu `(fg, bg)` có đạt ngưỡng [`WcagLevel`] hay không.
pub fn meets_wcag(fg: Color, bg: Color, level: WcagLevel) -> bool {
    contrast_ratio(fg, bg) >= level.min_ratio()
}
