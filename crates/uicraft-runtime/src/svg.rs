//! Bộ xử lý SVG 2 chế độ cho `uicraft-runtime`:
//! 1. **[`SvgIcon`] (Mặc định — 0 external deps)**: Parser SVG gọn nhẹ hỗ trợ 99% bộ icon UI
//!    (Lucide, Heroicons, Tabler, Feather, Geist: `<svg viewBox>`, `<path>`, `<circle>`, `<ellipse>`,
//!    `<rect>`, `<line>`, `<polyline>`, `<polygon>`, `<g>`, `fill`/`stroke`/`currentColor`).
//! 2. **`SvgDocument` (Opt-in `feature = "svg-full"` — `usvg 0.49` + `resvg 0.49`)**:
//!    Render chuẩn 100% mọi file SVG minh họa phức tạp từ Figma/Illustrator (gradients, `<defs>`,
//!    `<clipPath>`, `<mask>`, `<filter>`, CSS `<style>`, `<use>`).

use std::sync::Arc;

use uicraft_behaviors::Rect;
#[cfg(feature = "svg-full")]
use uicraft_behaviors::Size;

use crate::image::ImageData;
use crate::path::{
    LineCap, LineJoin, PathFillRule, StrokeStyle, VectorPath, VectorPathBuilder,
    rasterize_fill_path_image, rasterize_stroke_path_image,
};
use crate::scene::Color;
use crate::stylesheet::parse_color_str;

/// Màu tô/nét trong một phần tử SVG icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgPaint {
    None,
    CurrentColor,
    Fixed(Color),
}

impl SvgPaint {
    #[inline]
    pub fn resolve(self, current_color: Color) -> Option<Color> {
        match self {
            Self::None => None,
            Self::CurrentColor => Some(current_color),
            Self::Fixed(c) => Some(c),
        }
    }
}

/// Một hình học vector đã phân tích trong [`SvgIcon`].
#[derive(Debug, Clone, PartialEq)]
pub struct SvgShape {
    pub path: VectorPath,
    pub fill: SvgPaint,
    pub fill_rule: PathFillRule,
    pub stroke: SvgPaint,
    pub stroke_style: StrokeStyle,
}

#[derive(Debug)]
struct SvgIconInner {
    view_box: [f32; 4], // min_x, min_y, width, height
    shapes: Vec<SvgShape>,
    hash: u64,
}

/// Biểu tượng SVG nhẹ (0 external dependencies, `Clone` trong $O(1)$) dùng cho `PaintCx::draw_svg`.
#[derive(Debug, Clone)]
pub struct SvgIcon {
    inner: Arc<SvgIconInner>,
}

impl PartialEq for SvgIcon {
    fn eq(&self, other: &Self) -> bool {
        self.inner.hash == other.inner.hash && self.inner.view_box == other.inner.view_box
    }
}

impl SvgIcon {
    /// Phân tích chuỗi XML SVG chuẩn UI icon (Lucide, Geist, Heroicons, Tabler...).
    pub fn parse(svg: &str) -> Result<Self, String> {
        let mut view_box = [0.0f32, 0.0f32, 24.0f32, 24.0f32];
        let mut root_fill = SvgPaint::None;
        let mut root_stroke = SvgPaint::None;
        let mut root_stroke_w = 2.0f32;
        let mut root_cap = LineCap::Butt;
        let mut root_join = LineJoin::Miter;

        let mut shapes = Vec::new();
        let mut idx = 0usize;
        let bytes = svg.as_bytes();

        while let Some(lt) = svg[idx..].find('<') {
            let start = idx + lt;
            let Some(gt_rel) = svg[start..].find('>') else {
                break;
            };
            let end = start + gt_rel;
            idx = end + 1;

            let inner = svg[start + 1..end].trim();
            if inner.is_empty()
                || inner.starts_with('/')
                || inner.starts_with('!')
                || inner.starts_with('?')
            {
                continue;
            }
            let inner = inner.trim_end_matches('/').trim();
            let mut parts = inner.splitn(2, |c: char| c.is_ascii_whitespace());
            let tag = parts.next().unwrap_or("").to_ascii_lowercase();
            let attrs_str = parts.next().unwrap_or("");
            let attrs = parse_xml_attrs(attrs_str);

            if tag == "svg" {
                if let Some(vb) = attrs.get("viewbox") {
                    let nums = parse_f32_list(vb);
                    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                        view_box = [nums[0], nums[1], nums[2], nums[3]];
                    }
                } else {
                    let w = attrs
                        .get("width")
                        .and_then(|s| parse_len_px(s))
                        .unwrap_or(24.0);
                    let h = attrs
                        .get("height")
                        .and_then(|s| parse_len_px(s))
                        .unwrap_or(24.0);
                    if w > 0.0 && h > 0.0 {
                        view_box = [0.0, 0.0, w, h];
                    }
                }
                if let Some(f) = attrs.get("fill") {
                    root_fill = parse_svg_paint(f);
                } else {
                    // Theo mặc định SVG, fill là black (hoặc currentColor cho UI icon nếu không có stroke).
                    root_fill = SvgPaint::CurrentColor;
                }
                if let Some(s) = attrs.get("stroke") {
                    root_stroke = parse_svg_paint(s);
                }
                if let Some(sw) = attrs.get("stroke-width").and_then(|s| parse_len_px(s)) {
                    root_stroke_w = sw;
                }
                if let Some(lc) = attrs.get("stroke-linecap") {
                    root_cap = parse_line_cap(lc);
                }
                if let Some(lj) = attrs.get("stroke-linejoin") {
                    root_join = parse_line_join(lj);
                }
                continue;
            }

            let fill = attrs.get("fill").map_or(root_fill, |v| parse_svg_paint(v));
            let stroke = attrs
                .get("stroke")
                .map_or(root_stroke, |v| parse_svg_paint(v));
            let stroke_w = attrs
                .get("stroke-width")
                .and_then(|s| parse_len_px(s))
                .unwrap_or(root_stroke_w);
            let cap = attrs
                .get("stroke-linecap")
                .map_or(root_cap, |v| parse_line_cap(v));
            let join = attrs
                .get("stroke-linejoin")
                .map_or(root_join, |v| parse_line_join(v));
            let fill_rule = match attrs.get("fill-rule").map(String::as_str) {
                Some("evenodd") => PathFillRule::EvenOdd,
                _ => PathFillRule::NonZero,
            };
            let stroke_style = StrokeStyle::new(stroke_w).with_cap(cap).with_join(join);

            let maybe_path = match tag.as_str() {
                "path" => attrs
                    .get("d")
                    .map(|d| VectorPath::from_svg_d(d))
                    .transpose()?,
                "circle" => {
                    let cx = attr_f32(&attrs, "cx", 0.0);
                    let cy = attr_f32(&attrs, "cy", 0.0);
                    let r = attr_f32(&attrs, "r", 0.0);
                    if r > 0.0 {
                        let mut b = VectorPathBuilder::new();
                        b.circle(cx, cy, r);
                        Some(b.build())
                    } else {
                        None
                    }
                }
                "ellipse" => {
                    let cx = attr_f32(&attrs, "cx", 0.0);
                    let cy = attr_f32(&attrs, "cy", 0.0);
                    let rx = attr_f32(&attrs, "rx", 0.0);
                    let ry = attr_f32(&attrs, "ry", 0.0);
                    if rx > 0.0 && ry > 0.0 {
                        let mut b = VectorPathBuilder::new();
                        b.ellipse(cx, cy, rx, ry);
                        Some(b.build())
                    } else {
                        None
                    }
                }
                "rect" => {
                    let x = attr_f32(&attrs, "x", 0.0);
                    let y = attr_f32(&attrs, "y", 0.0);
                    let w = attr_f32(&attrs, "width", 0.0);
                    let h = attr_f32(&attrs, "height", 0.0);
                    let rx = attr_f32(&attrs, "rx", attr_f32(&attrs, "ry", 0.0));
                    if w > 0.0 && h > 0.0 {
                        let mut b = VectorPathBuilder::new();
                        b.rounded_rect(
                            Rect {
                                x: x as f64,
                                y: y as f64,
                                width: w as f64,
                                height: h as f64,
                            },
                            rx,
                        );
                        Some(b.build())
                    } else {
                        None
                    }
                }
                "line" => {
                    let x1 = attr_f32(&attrs, "x1", 0.0);
                    let y1 = attr_f32(&attrs, "y1", 0.0);
                    let x2 = attr_f32(&attrs, "x2", 0.0);
                    let y2 = attr_f32(&attrs, "y2", 0.0);
                    let mut b = VectorPathBuilder::new();
                    b.move_to(x1, y1).line_to(x2, y2);
                    Some(b.build())
                }
                "polyline" | "polygon" => attrs.get("points").and_then(|pts| {
                    let nums = parse_f32_list(pts);
                    if nums.len() < 4 {
                        return None;
                    }
                    let mut b = VectorPathBuilder::new();
                    b.move_to(nums[0], nums[1]);
                    for &[px, py] in nums[2..].as_chunks::<2>().0 {
                        b.line_to(px, py);
                    }
                    if tag == "polygon" {
                        b.close();
                    }
                    Some(b.build())
                }),
                _ => None,
            };

            if let Some(path) = maybe_path {
                shapes.push(SvgShape {
                    path,
                    fill,
                    fill_rule,
                    stroke,
                    stroke_style,
                });
            }
        }

        let _ = bytes;
        if shapes.is_empty() {
            return Err("SVG không chứa hình học vector nào hợp lệ".to_string());
        }

        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for &b in svg.as_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }

        Ok(Self {
            inner: Arc::new(SvgIconInner {
                view_box,
                shapes,
                hash: h,
            }),
        })
    }

    pub fn view_box(&self) -> [f32; 4] {
        self.inner.view_box
    }

    pub fn shapes(&self) -> &[SvgShape] {
        &self.inner.shapes
    }

    pub fn content_hash(&self) -> u64 {
        self.inner.hash
    }

    /// Rasterize [`SvgIcon`] sang [`ImageData`] RGBA8 với đúng kích thước vật lý `(width, height)`
    /// (giữ nguyên tỷ lệ `viewBox`, căn giữa, nhuộm `currentColor`).
    pub fn rasterize(&self, width: u32, height: u32, current_color: Color) -> Option<ImageData> {
        let w = width.max(1);
        let h = height.max(1);
        let [vx, vy, vw, vh] = self.inner.view_box;
        let sx = w as f32 / vw.max(1e-4);
        let sy = h as f32 / vh.max(1e-4);
        let scale = sx.min(sy);
        let ox = (w as f32 - vw * scale) * 0.5 - vx * scale;
        let oy = (h as f32 - vh * scale) * 0.5 - vy * scale;

        let mut canvas = vec![0u8; (w as usize) * (h as usize) * 4];
        for shape in &self.inner.shapes {
            let mapped = shape.path.transformed(ox, oy, scale, scale);
            if let Some(c) = shape.fill.resolve(current_color)
                && let Some((fx, fy, img)) =
                    rasterize_fill_path_image(&mapped, shape.fill_rule, c, 1.0)
            {
                blit_over_rgba(
                    &mut canvas,
                    w,
                    h,
                    &img,
                    fx.round() as i32,
                    fy.round() as i32,
                );
            }
            if let Some(c) = shape.stroke.resolve(current_color) {
                let mut st = shape.stroke_style.clone();
                st.width *= scale;
                if let Some((fx, fy, img)) = rasterize_stroke_path_image(&mapped, &st, c, 1.0) {
                    blit_over_rgba(
                        &mut canvas,
                        w,
                        h,
                        &img,
                        fx.round() as i32,
                        fy.round() as i32,
                    );
                }
            }
        }
        ImageData::from_rgba8(w, h, canvas)
    }
}

fn blit_over_rgba(dst: &mut [u8], dw: u32, dh: u32, src: &ImageData, ox: i32, oy: i32) {
    let sw = src.width() as i32;
    let sh = src.height() as i32;
    let dw_i = dw as i32;
    let dh_i = dh as i32;
    let sdata = src.rgba();

    for sy in 0..sh {
        let dy = oy + sy;
        if dy < 0 || dy >= dh_i {
            continue;
        }
        for sx in 0..sw {
            let dx = ox + sx;
            if dx < 0 || dx >= dw_i {
                continue;
            }
            let si = ((sy * sw + sx) * 4) as usize;
            let sa = sdata[si + 3] as f32 / 255.0;
            if sa <= 0.001 {
                continue;
            }
            let di = ((dy * dw_i + dx) * 4) as usize;
            let da = dst[di + 3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 0.001 {
                continue;
            }
            for ch in 0..3 {
                let sc = sdata[si + ch] as f32;
                let dc = dst[di + ch] as f32;
                dst[di + ch] = ((sc * sa + dc * da * (1.0 - sa)) / out_a)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            dst[di + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn parse_xml_attrs(s: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        if key_start == i {
            break;
        }
        let key = s[key_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote == b'"' || quote == b'\'' {
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            map.insert(key, s[val_start..i].to_string());
            if i < bytes.len() {
                i += 1;
            }
        }
    }
    map
}

fn parse_f32_list(s: &str) -> Vec<f32> {
    s.split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|tok| !tok.is_empty())
        .filter_map(|tok| tok.parse::<f32>().ok())
        .collect()
}

fn parse_len_px(s: &str) -> Option<f32> {
    s.trim().trim_end_matches("px").parse::<f32>().ok()
}

fn attr_f32(map: &std::collections::HashMap<String, String>, key: &str, default: f32) -> f32 {
    map.get(key)
        .and_then(|s| parse_len_px(s))
        .unwrap_or(default)
}

fn parse_svg_paint(val: &str) -> SvgPaint {
    let v = val.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
        SvgPaint::None
    } else if v.eq_ignore_ascii_case("currentcolor") {
        SvgPaint::CurrentColor
    } else if let Some(c) = parse_color_str(v) {
        SvgPaint::Fixed(c)
    } else if v.eq_ignore_ascii_case("white") {
        SvgPaint::Fixed(Color::from_rgb8(255, 255, 255))
    } else if v.eq_ignore_ascii_case("black") {
        SvgPaint::Fixed(Color::from_rgb8(0, 0, 0))
    } else {
        SvgPaint::CurrentColor
    }
}

fn parse_line_cap(val: &str) -> LineCap {
    match val.trim().to_ascii_lowercase().as_str() {
        "round" => LineCap::Round,
        "square" => LineCap::Square,
        _ => LineCap::Butt,
    }
}

fn parse_line_join(val: &str) -> LineJoin {
    match val.trim().to_ascii_lowercase().as_str() {
        "round" => LineJoin::Round,
        "bevel" => LineJoin::Bevel,
        _ => LineJoin::Miter,
    }
}

// ============================================================================
// Opt-in Full W3C SVG Document (`feature = "svg-full"` -> `usvg 0.49` + `resvg 0.49`)
// ============================================================================

/// Tài liệu SVG đầy đủ chuẩn W3C (gradients, `<defs>`, `<clipPath>`, `<mask>`, `<filter>`, `<style>`)
/// dùng `usvg` + `resvg`, kích hoạt khi bật feature `svg-full`.
#[cfg(feature = "svg-full")]
pub struct SvgDocument {
    tree: usvg::Tree,
}

#[cfg(feature = "svg-full")]
impl SvgDocument {
    pub fn parse(svg: &str) -> Result<Self, String> {
        let opt = usvg::Options::default();
        let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| format!("usvg parse: {e}"))?;
        Ok(Self { tree })
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        let opt = usvg::Options::default();
        let tree = usvg::Tree::from_data(data, &opt).map_err(|e| format!("usvg parse: {e}"))?;
        Ok(Self { tree })
    }

    /// Kích thước nội tại của SVG (logical pixels).
    pub fn size(&self) -> Size {
        let s = self.tree.size();
        Size {
            width: s.width() as f64,
            height: s.height() as f64,
        }
    }

    /// Render toàn bộ tài liệu SVG sang [`ImageData`] RGBA8 với kích thước `(width, height)`
    /// (tự động scale giữ nguyên tỷ lệ căn giữa, sẵn sàng đẩy vào `PaintCx::draw_image` trên CPU & GPU!).
    pub fn rasterize(&self, width: u32, height: u32) -> Result<ImageData, String> {
        let w = width.max(1);
        let h = height.max(1);
        let mut pixmap =
            tiny_skia::Pixmap::new(w, h).ok_or_else(|| "Không thể cấp phát Pixmap".to_string())?;
        let s = self.tree.size();
        let sx = w as f32 / s.width().max(1e-4);
        let sy = h as f32 / s.height().max(1e-4);
        let scale = sx.min(sy);
        let ox = (w as f32 - s.width() * scale) * 0.5;
        let oy = (h as f32 - s.height() * scale) * 0.5;
        let tf = tiny_skia::Transform::from_scale(scale, scale).post_translate(ox, oy);

        resvg::render(&self.tree, tf, &mut pixmap.as_mut());
        let rgba = crate::path::unpremultiply_rgba(pixmap.data());
        ImageData::from_rgba8(w, h, rgba)
            .ok_or_else(|| "Lỗi chuyển đổi Pixmap sang ImageData".to_string())
    }
}
