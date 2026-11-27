//! 2D Vector `Path` (Bézier Fill/Stroke + parser SVG path `d="..."`) — 0 external dependencies.
//!
//! Dùng chung cho cả CPU (`tiny-skia` native) lẫn GPU (`gpu_path.rs` LRU rasterized alpha/RGBA atlas)
//! kèm bộ rasterize thuần Rust dự phòng khi biên dịch `--no-default-features --features gpu`.

use std::sync::Arc;

use uicraft_behaviors::Rect;

use crate::image::ImageData;
use crate::scene::Color;

/// Lệnh nguyên tử của đường dẫn vector 2D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathVerb {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

/// Quy tắc tô vùng kín cho `FillPath`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PathFillRule {
    #[default]
    NonZero,
    EvenOdd,
}

/// Kiểu đầu mút nét vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// Kiểu nối góc nét vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// Thông số nét viền cho `StrokePath`.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeStyle {
    pub width: f32,
    pub line_cap: LineCap,
    pub line_join: LineJoin,
    pub miter_limit: f32,
    pub dash_array: Vec<f32>,
    pub dash_offset: f32,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self::new(1.5)
    }
}

impl StrokeStyle {
    pub fn new(width: f32) -> Self {
        Self {
            width: width.max(0.1),
            line_cap: LineCap::Butt,
            line_join: LineJoin::Miter,
            miter_limit: 4.0,
            dash_array: Vec::new(),
            dash_offset: 0.0,
        }
    }

    pub fn with_cap(mut self, cap: LineCap) -> Self {
        self.line_cap = cap;
        self
    }

    pub fn with_join(mut self, join: LineJoin) -> Self {
        self.line_join = join;
        self
    }

    pub fn with_dash(mut self, pattern: impl Into<Vec<f32>>, offset: f32) -> Self {
        self.dash_array = pattern.into();
        self.dash_offset = offset;
        self
    }

    pub(crate) fn content_hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= b as u64;
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, &self.width.to_bits().to_le_bytes());
        mix(&mut h, &[self.line_cap as u8, self.line_join as u8]);
        mix(&mut h, &self.miter_limit.to_bits().to_le_bytes());
        mix(&mut h, &self.dash_offset.to_bits().to_le_bytes());
        for &d in &self.dash_array {
            mix(&mut h, &d.to_bits().to_le_bytes());
        }
        h
    }
}

#[derive(Debug)]
struct VectorPathInner {
    verbs: Vec<PathVerb>,
    bounds: Option<[f32; 4]>,
    hash: u64,
}

/// Đường dẫn vector 2D bất biến dùng chung (`Arc`-backed, `Clone` trong $O(1)$ và hash $O(1)$).
#[derive(Debug, Clone)]
pub struct VectorPath {
    inner: Arc<VectorPathInner>,
}

impl PartialEq for VectorPath {
    fn eq(&self, other: &Self) -> bool {
        self.inner.hash == other.inner.hash && self.inner.verbs == other.inner.verbs
    }
}

impl VectorPath {
    pub fn builder() -> VectorPathBuilder {
        VectorPathBuilder::new()
    }

    /// Parse chuỗi thuộc tính SVG `d="..."` chuẩn W3C (hỗ trợ `M/m/L/l/H/h/V/v/C/c/S/s/Q/q/T/t/A/a/Z/z`).
    pub fn from_svg_d(d: &str) -> Result<Self, String> {
        let mut b = VectorPathBuilder::new();
        parse_svg_d_into(d, &mut b)?;
        Ok(b.build())
    }

    #[inline]
    pub fn verbs(&self) -> &[PathVerb] {
        &self.inner.verbs
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.verbs.is_empty()
    }

    /// Bounding box cục bộ `[min_x, min_y, max_x, max_y]` (logical px).
    #[inline]
    pub fn bounds(&self) -> Option<[f32; 4]> {
        self.inner.bounds
    }

    #[inline]
    pub fn content_hash(&self) -> u64 {
        self.inner.hash
    }

    /// Tạo bản sao đã biến đổi affine `(tx, ty, sx, sy)`.
    pub fn transformed(&self, tx: f32, ty: f32, sx: f32, sy: f32) -> Self {
        let mut b = VectorPathBuilder::with_capacity(self.inner.verbs.len());
        for &v in &self.inner.verbs {
            match v {
                PathVerb::MoveTo(x, y) => b.move_to(x * sx + tx, y * sy + ty),
                PathVerb::LineTo(x, y) => b.line_to(x * sx + tx, y * sy + ty),
                PathVerb::QuadTo(cx, cy, x, y) => {
                    b.quad_to(cx * sx + tx, cy * sy + ty, x * sx + tx, y * sy + ty)
                }
                PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => b.cubic_to(
                    c1x * sx + tx,
                    c1y * sy + ty,
                    c2x * sx + tx,
                    c2y * sy + ty,
                    x * sx + tx,
                    y * sy + ty,
                ),
                PathVerb::Close => b.close(),
            };
        }
        b.build()
    }

    /// Phẳng hóa đường cong thành các chuỗi đa giác (polyline) để rasterize 0-dep hoặc hit-test.
    pub fn flatten(&self, tolerance: f32) -> Vec<(Vec<[f32; 2]>, bool)> {
        let tol = tolerance.max(0.1);
        let mut subpaths: Vec<(Vec<[f32; 2]>, bool)> = Vec::new();
        let mut cur: Vec<[f32; 2]> = Vec::new();
        let mut pen = [0.0f32, 0.0f32];
        let mut start = [0.0f32, 0.0f32];

        for &verb in &self.inner.verbs {
            match verb {
                PathVerb::MoveTo(x, y) => {
                    if !cur.is_empty() {
                        subpaths.push((std::mem::take(&mut cur), false));
                    }
                    pen = [x, y];
                    start = pen;
                    cur.push(pen);
                }
                PathVerb::LineTo(x, y) => {
                    pen = [x, y];
                    cur.push(pen);
                }
                PathVerb::QuadTo(cx, cy, x, y) => {
                    let p0 = pen;
                    let p1 = [cx, cy];
                    let p2 = [x, y];
                    let steps = estimate_quad_steps(p0, p1, p2, tol);
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let mt = 1.0 - t;
                        let px = mt * mt * p0[0] + 2.0 * mt * t * p1[0] + t * t * p2[0];
                        let py = mt * mt * p0[1] + 2.0 * mt * t * p1[1] + t * t * p2[1];
                        cur.push([px, py]);
                    }
                    pen = p2;
                }
                PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    let p0 = pen;
                    let p1 = [c1x, c1y];
                    let p2 = [c2x, c2y];
                    let p3 = [x, y];
                    let steps = estimate_cubic_steps(p0, p1, p2, p3, tol);
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let mt = 1.0 - t;
                        let mt2 = mt * mt;
                        let t2 = t * t;
                        let px = mt2 * mt * p0[0]
                            + 3.0 * mt2 * t * p1[0]
                            + 3.0 * mt * t2 * p2[0]
                            + t2 * t * p3[0];
                        let py = mt2 * mt * p0[1]
                            + 3.0 * mt2 * t * p1[1]
                            + 3.0 * mt * t2 * p2[1]
                            + t2 * t * p3[1];
                        cur.push([px, py]);
                    }
                    pen = p3;
                }
                PathVerb::Close => {
                    if !cur.is_empty() {
                        if cur.last().copied() != Some(start) {
                            cur.push(start);
                        }
                        subpaths.push((std::mem::take(&mut cur), true));
                    }
                    pen = start;
                }
            }
        }
        if !cur.is_empty() {
            subpaths.push((cur, false));
        }
        subpaths
    }
}

/// Bộ dựng [`VectorPath`] kiểu fluent builder.
#[derive(Debug, Default, Clone)]
pub struct VectorPathBuilder {
    verbs: Vec<PathVerb>,
}

impl VectorPathBuilder {
    pub fn new() -> Self {
        Self { verbs: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            verbs: Vec::with_capacity(cap),
        }
    }

    pub fn move_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.verbs.push(PathVerb::MoveTo(x, y));
        self
    }

    pub fn line_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.verbs.push(PathVerb::LineTo(x, y));
        self
    }

    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) -> &mut Self {
        self.verbs.push(PathVerb::QuadTo(cx, cy, x, y));
        self
    }

    pub fn cubic_to(
        &mut self,
        c1x: f32,
        c1y: f32,
        c2x: f32,
        c2y: f32,
        x: f32,
        y: f32,
    ) -> &mut Self {
        self.verbs.push(PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y));
        self
    }

    pub fn close(&mut self) -> &mut Self {
        self.verbs.push(PathVerb::Close);
        self
    }

    pub fn rect(&mut self, r: Rect) -> &mut Self {
        let (x, y, w, h) = (r.x as f32, r.y as f32, r.width as f32, r.height as f32);
        if w <= 0.0 || h <= 0.0 {
            return self;
        }
        self.move_to(x, y)
            .line_to(x + w, y)
            .line_to(x + w, y + h)
            .line_to(x, y + h)
            .close()
    }

    pub fn rounded_rect(&mut self, r: Rect, radius: f32) -> &mut Self {
        let (x, y, w, h) = (r.x as f32, r.y as f32, r.width as f32, r.height as f32);
        if w <= 0.0 || h <= 0.0 {
            return self;
        }
        let rad = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        if rad <= 0.0 {
            return self.rect(r);
        }
        self.move_to(x + rad, y)
            .line_to(x + w - rad, y)
            .quad_to(x + w, y, x + w, y + rad)
            .line_to(x + w, y + h - rad)
            .quad_to(x + w, y + h, x + w - rad, y + h)
            .line_to(x + rad, y + h)
            .quad_to(x, y + h, x, y + h - rad)
            .line_to(x, y + rad)
            .quad_to(x, y, x + rad, y)
            .close()
    }

    pub fn circle(&mut self, cx: f32, cy: f32, radius: f32) -> &mut Self {
        self.ellipse(cx, cy, radius, radius)
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) -> &mut Self {
        if rx <= 0.0 || ry <= 0.0 {
            return self;
        }
        const K: f32 = 0.552_284_8; // 4/3 * (sqrt(2) - 1)
        let kx = rx * K;
        let ky = ry * K;
        self.move_to(cx + rx, cy)
            .cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry)
            .cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy)
            .cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry)
            .cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy)
            .close()
    }

    pub fn build(self) -> VectorPath {
        let bounds = compute_verbs_bounds(&self.verbs);
        let hash = hash_verbs(&self.verbs);
        VectorPath {
            inner: Arc::new(VectorPathInner {
                verbs: self.verbs,
                bounds,
                hash,
            }),
        }
    }
}

fn compute_verbs_bounds(verbs: &[PathVerb]) -> Option<[f32; 4]> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut include = |x: f32, y: f32| {
        if x.is_finite() && y.is_finite() {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    };
    for &v in verbs {
        match v {
            PathVerb::MoveTo(x, y) | PathVerb::LineTo(x, y) => include(x, y),
            PathVerb::QuadTo(cx, cy, x, y) => {
                include(cx, cy);
                include(x, y);
            }
            PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                include(c1x, c1y);
                include(c2x, c2y);
                include(x, y);
            }
            PathVerb::Close => {}
        }
    }
    if min_x.is_finite() {
        Some([min_x, min_y, max_x, max_y])
    } else {
        None
    }
}

fn hash_verbs(verbs: &[PathVerb]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let mix = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= b as u64;
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    let wf = |h: &mut u64, v: f32| {
        let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
        mix(h, &bits.to_le_bytes());
    };
    for &v in verbs {
        match v {
            PathVerb::MoveTo(x, y) => {
                mix(&mut h, &[1]);
                wf(&mut h, x);
                wf(&mut h, y);
            }
            PathVerb::LineTo(x, y) => {
                mix(&mut h, &[2]);
                wf(&mut h, x);
                wf(&mut h, y);
            }
            PathVerb::QuadTo(cx, cy, x, y) => {
                mix(&mut h, &[3]);
                wf(&mut h, cx);
                wf(&mut h, cy);
                wf(&mut h, x);
                wf(&mut h, y);
            }
            PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                mix(&mut h, &[4]);
                wf(&mut h, c1x);
                wf(&mut h, c1y);
                wf(&mut h, c2x);
                wf(&mut h, c2y);
                wf(&mut h, x);
                wf(&mut h, y);
            }
            PathVerb::Close => mix(&mut h, &[5]),
        }
    }
    h
}

fn estimate_quad_steps(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], tol: f32) -> usize {
    let dx = p0[0] - 2.0 * p1[0] + p2[0];
    let dy = p0[1] - 2.0 * p1[1] + p2[1];
    let d = (dx * dx + dy * dy).sqrt();
    ((d / (4.0 * tol)).sqrt().ceil() as usize).clamp(2, 64)
}

fn estimate_cubic_steps(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], tol: f32) -> usize {
    let d1 = ((p0[0] - 2.0 * p1[0] + p2[0]).powi(2) + (p0[1] - 2.0 * p1[1] + p2[1]).powi(2)).sqrt();
    let d2 = ((p1[0] - 2.0 * p2[0] + p3[0]).powi(2) + (p1[1] - 2.0 * p2[1] + p3[1]).powi(2)).sqrt();
    let d = d1.max(d2);
    ((d / (4.0 * tol)).sqrt().ceil() as usize).clamp(3, 96)
}

// ============================================================================
// Pure-Rust 0-dep Anti-Aliased Path Rasterizer (dùng cho GPU standalone & CPU)
// ============================================================================

/// Chuyển đổi sang `tiny_skia::Path` khi bật feature `software` hoặc `svg-full`.
#[cfg(any(feature = "software", feature = "svg-full"))]
pub(crate) fn to_tiny_skia_path(path: &VectorPath) -> Option<tiny_skia::Path> {
    let mut pb = tiny_skia::PathBuilder::new();
    for &v in path.verbs() {
        match v {
            PathVerb::MoveTo(x, y) => pb.move_to(x, y),
            PathVerb::LineTo(x, y) => pb.line_to(x, y),
            PathVerb::QuadTo(cx, cy, x, y) => pb.quad_to(cx, cy, x, y),
            PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                pb.cubic_to(c1x, c1y, c2x, c2y, x, y);
            }
            PathVerb::Close => pb.close(),
        }
    }
    pb.finish()
}

#[cfg(any(feature = "software", feature = "svg-full"))]
pub(crate) fn to_tiny_skia_stroke(stroke: &StrokeStyle) -> tiny_skia::Stroke {
    let mut s = tiny_skia::Stroke {
        width: stroke.width.max(0.1),
        miter_limit: stroke.miter_limit.max(1.0),
        line_cap: match stroke.line_cap {
            LineCap::Butt => tiny_skia::LineCap::Butt,
            LineCap::Round => tiny_skia::LineCap::Round,
            LineCap::Square => tiny_skia::LineCap::Square,
        },
        line_join: match stroke.line_join {
            LineJoin::Miter => tiny_skia::LineJoin::Miter,
            LineJoin::Round => tiny_skia::LineJoin::Round,
            LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
        },
        dash: None,
    };
    if !stroke.dash_array.is_empty() {
        s.dash = tiny_skia::StrokeDash::new(stroke.dash_array.clone(), stroke.dash_offset);
    }
    s
}

/// Rasterize `FillPath` vào ảnh RGBA8 thẳng có kích thước tối giản (trả về `(offset_x_px, offset_y_px, ImageData)`).
pub(crate) fn rasterize_fill_path_image(
    path: &VectorPath,
    fill_rule: PathFillRule,
    color: Color,
    scale: f32,
) -> Option<(f32, f32, ImageData)> {
    let bounds = path.bounds()?;
    let pad = 2.0f32;
    let x0 = (bounds[0] * scale - pad).floor();
    let y0 = (bounds[1] * scale - pad).floor();
    let x1 = (bounds[2] * scale + pad).ceil();
    let y1 = (bounds[3] * scale + pad).ceil();
    let w = (x1 - x0).max(0.0) as u32;
    let h = (y1 - y0).max(0.0) as u32;
    if w == 0 || h == 0 || w > 1800 || h > 1800 {
        return None;
    }

    #[cfg(any(feature = "software", feature = "svg-full"))]
    {
        let sk_path = to_tiny_skia_path(path)?;
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(tiny_skia::Color::from_rgba8(
            color.r, color.g, color.b, color.a,
        ));
        paint.anti_alias = true;
        let rule = match fill_rule {
            PathFillRule::NonZero => tiny_skia::FillRule::Winding,
            PathFillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
        };
        let tf = tiny_skia::Transform::from_scale(scale, scale).post_translate(-x0, -y0);
        pixmap.fill_path(&sk_path, &paint, rule, tf, None);
        let rgba = unpremultiply_rgba(pixmap.data());
        Some((x0, y0, ImageData::from_rgba8(w, h, rgba)?))
    }

    #[cfg(not(any(feature = "software", feature = "svg-full")))]
    {
        let rgba = rasterize_fill_pure_rust(path, fill_rule, color, scale, x0, y0, w, h);
        Some((x0, y0, ImageData::from_rgba8(w, h, rgba)?))
    }
}

/// Rasterize `StrokePath` vào ảnh RGBA8 thẳng có kích thước tối giản (trả về `(offset_x_px, offset_y_px, ImageData)`).
pub(crate) fn rasterize_stroke_path_image(
    path: &VectorPath,
    stroke: &StrokeStyle,
    color: Color,
    scale: f32,
) -> Option<(f32, f32, ImageData)> {
    let bounds = path.bounds()?;
    let pad = (stroke.width * scale * 0.5 * stroke.miter_limit.min(4.0)).max(2.0) + 2.0;
    let x0 = (bounds[0] * scale - pad).floor();
    let y0 = (bounds[1] * scale - pad).floor();
    let x1 = (bounds[2] * scale + pad).ceil();
    let y1 = (bounds[3] * scale + pad).ceil();
    let w = (x1 - x0).max(0.0) as u32;
    let h = (y1 - y0).max(0.0) as u32;
    if w == 0 || h == 0 || w > 1800 || h > 1800 {
        return None;
    }

    #[cfg(any(feature = "software", feature = "svg-full"))]
    {
        let sk_path = to_tiny_skia_path(path)?;
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(tiny_skia::Color::from_rgba8(
            color.r, color.g, color.b, color.a,
        ));
        paint.anti_alias = true;
        let sk_stroke = to_tiny_skia_stroke(stroke);
        let tf = tiny_skia::Transform::from_scale(scale, scale).post_translate(-x0, -y0);
        pixmap.stroke_path(&sk_path, &paint, &sk_stroke, tf, None);
        let rgba = unpremultiply_rgba(pixmap.data());
        Some((x0, y0, ImageData::from_rgba8(w, h, rgba)?))
    }

    #[cfg(not(any(feature = "software", feature = "svg-full")))]
    {
        let rgba = rasterize_stroke_pure_rust(path, stroke, color, scale, x0, y0, w, h);
        Some((x0, y0, ImageData::from_rgba8(w, h, rgba)?))
    }
}

#[cfg(any(feature = "software", feature = "svg-full"))]
pub(crate) fn unpremultiply_rgba(premul: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; premul.len()];
    let (dst_chunks, _) = out.as_chunks_mut::<4>();
    let (src_chunks, _) = premul.as_chunks::<4>();
    for (dst, src) in dst_chunks.iter_mut().zip(src_chunks.iter()) {
        let a = src[3];
        if a == 0 {
            continue;
        }
        if a == 255 {
            dst.copy_from_slice(src);
        } else {
            let af = a as f32;
            dst[0] = ((src[0] as f32 * 255.0) / af).round().min(255.0) as u8;
            dst[1] = ((src[1] as f32 * 255.0) / af).round().min(255.0) as u8;
            dst[2] = ((src[2] as f32 * 255.0) / af).round().min(255.0) as u8;
            dst[3] = a;
        }
    }
    out
}

#[cfg(not(any(feature = "software", feature = "svg-full")))]
#[allow(clippy::too_many_arguments)]
fn rasterize_fill_pure_rust(
    path: &VectorPath,
    fill_rule: PathFillRule,
    color: Color,
    scale: f32,
    x0: f32,
    y0: f32,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let subpaths = path.flatten(0.25 / scale.max(0.5));
    let mut edges: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for (pts, _) in subpaths {
        if pts.len() < 2 {
            continue;
        }
        for seg in pts.windows(2) {
            edges.push((
                [seg[0][0] * scale - x0, seg[0][1] * scale - y0],
                [seg[1][0] * scale - x0, seg[1][1] * scale - y0],
            ));
        }
        if pts.last() != pts.first() {
            let a = *pts.last().unwrap();
            let b = pts[0];
            edges.push((
                [a[0] * scale - x0, a[1] * scale - y0],
                [b[0] * scale - x0, b[1] * scale - y0],
            ));
        }
    }

    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    const SUB: usize = 4;
    let mut xs: Vec<(f32, i32)> = Vec::new();
    for py in 0..h {
        for px in 0..w {
            let mut hits = 0u32;
            for sy in 0..SUB {
                let fy = py as f32 + (sy as f32 + 0.5) / SUB as f32;
                xs.clear();
                for &(a, b) in &edges {
                    if (a[1] <= fy && b[1] > fy) || (b[1] <= fy && a[1] > fy) {
                        let t = (fy - a[1]) / (b[1] - a[1]);
                        let x_hit = a[0] + t * (b[0] - a[0]);
                        let dir = if b[1] > a[1] { 1 } else { -1 };
                        xs.push((x_hit, dir));
                    }
                }
                if xs.is_empty() {
                    continue;
                }
                xs.sort_by(|a, b| a.0.total_cmp(&b.0));
                for sx in 0..SUB {
                    let fx = px as f32 + (sx as f32 + 0.5) / SUB as f32;
                    let mut winding = 0i32;
                    for &(xh, dir) in &xs {
                        if xh < fx {
                            winding += dir;
                        } else {
                            break;
                        }
                    }
                    let inside = match fill_rule {
                        PathFillRule::NonZero => winding != 0,
                        PathFillRule::EvenOdd => (winding & 1) != 0,
                    };
                    if inside {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let a = ((color.a as u32 * hits) / (SUB * SUB) as u32).min(255) as u8;
                let idx = ((py * w + px) * 4) as usize;
                out[idx] = color.r;
                out[idx + 1] = color.g;
                out[idx + 2] = color.b;
                out[idx + 3] = a;
            }
        }
    }
    out
}

#[cfg(not(any(feature = "software", feature = "svg-full")))]
#[allow(clippy::too_many_arguments)]
fn rasterize_stroke_pure_rust(
    path: &VectorPath,
    stroke: &StrokeStyle,
    color: Color,
    scale: f32,
    x0: f32,
    y0: f32,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let half_w = (stroke.width * scale * 0.5).max(0.5);
    let subpaths = path.flatten(0.25 / scale.max(0.5));
    let mut segs: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for (pts, _) in subpaths {
        for s in pts.windows(2) {
            segs.push((
                [s[0][0] * scale - x0, s[0][1] * scale - y0],
                [s[1][0] * scale - x0, s[1][1] * scale - y0],
            ));
        }
    }
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    for py in 0..h {
        let fy = py as f32 + 0.5;
        for px in 0..w {
            let fx = px as f32 + 0.5;
            let mut min_d = f32::INFINITY;
            for &(a, b) in &segs {
                let vx = b[0] - a[0];
                let vy = b[1] - a[1];
                let l2 = vx * vx + vy * vy;
                let t = if l2 > 1e-6 {
                    (((fx - a[0]) * vx + (fy - a[1]) * vy) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = a[0] + t * vx;
                let cy = a[1] + t * vy;
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                if d < min_d {
                    min_d = d;
                }
            }
            let cov = (half_w + 0.5 - min_d).clamp(0.0, 1.0);
            if cov > 0.001 {
                let idx = ((py * w + px) * 4) as usize;
                out[idx] = color.r;
                out[idx + 1] = color.g;
                out[idx + 2] = color.b;
                out[idx + 3] = (color.a as f32 * cov).round().min(255.0) as u8;
            }
        }
    }
    out
}

// ============================================================================
// SVG Path `d="..."` Parser (0 dependencies, chuẩn W3C SVG 1.1/2)
// ============================================================================

struct SvgPathCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> SvgPathCursor<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws_comma(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() || b == b',' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws_comma();
        self.bytes.get(self.pos).copied()
    }

    fn next_number(&mut self) -> Option<f32> {
        self.skip_ws_comma();
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        if matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut has_digits = false;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
            has_digits = true;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                has_digits = true;
            }
        }
        if !has_digits {
            self.pos = start;
            return None;
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            let exp_start = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                exp_digits = true;
            }
            if !exp_digits {
                self.pos = exp_start;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        s.parse::<f32>().ok()
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_ws_comma();
        let b = *self.bytes.get(self.pos)?;
        if b == b'0' || b == b'1' {
            self.pos += 1;
            Some(b == b'1')
        } else {
            None
        }
    }
}

fn parse_svg_d_into(d: &str, pb: &mut VectorPathBuilder) -> Result<(), String> {
    let mut cur = SvgPathCursor::new(d);
    let mut cmd = 0u8;
    let mut pen = [0.0f32, 0.0f32];
    let mut start = [0.0f32, 0.0f32];
    let mut last_cubic_ctrl: Option<[f32; 2]> = None;
    let mut last_quad_ctrl: Option<[f32; 2]> = None;

    while let Some(ch) = cur.peek() {
        if ch.is_ascii_alphabetic() {
            cmd = ch;
            cur.pos += 1;
        } else if cmd == 0 {
            return Err(format!(
                "Ký tự đầu không phải lệnh SVG path: '{}'",
                ch as char
            ));
        }

        match cmd {
            b'M' | b'm' => {
                let rel = cmd == b'm';
                let x = cur.next_number().ok_or("Thiếu tọa độ X cho M")?;
                let y = cur.next_number().ok_or("Thiếu tọa độ Y cho M")?;
                pen = if rel {
                    [pen[0] + x, pen[1] + y]
                } else {
                    [x, y]
                };
                start = pen;
                pb.move_to(pen[0], pen[1]);
                cmd = if rel { b'l' } else { b'L' };
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'L' | b'l' => {
                let rel = cmd == b'l';
                let x = cur.next_number().ok_or("Thiếu tọa độ X cho L")?;
                let y = cur.next_number().ok_or("Thiếu tọa độ Y cho L")?;
                pen = if rel {
                    [pen[0] + x, pen[1] + y]
                } else {
                    [x, y]
                };
                pb.line_to(pen[0], pen[1]);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'H' | b'h' => {
                let rel = cmd == b'h';
                let x = cur.next_number().ok_or("Thiếu X cho H")?;
                pen[0] = if rel { pen[0] + x } else { x };
                pb.line_to(pen[0], pen[1]);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'V' | b'v' => {
                let rel = cmd == b'v';
                let y = cur.next_number().ok_or("Thiếu Y cho V")?;
                pen[1] = if rel { pen[1] + y } else { y };
                pb.line_to(pen[0], pen[1]);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'C' | b'c' => {
                let rel = cmd == b'c';
                let x1 = cur.next_number().ok_or("Thiếu x1 cho C")?;
                let y1 = cur.next_number().ok_or("Thiếu y1 cho C")?;
                let x2 = cur.next_number().ok_or("Thiếu x2 cho C")?;
                let y2 = cur.next_number().ok_or("Thiếu y2 cho C")?;
                let x = cur.next_number().ok_or("Thiếu x cho C")?;
                let y = cur.next_number().ok_or("Thiếu y cho C")?;
                let (c1, c2, end) = if rel {
                    (
                        [pen[0] + x1, pen[1] + y1],
                        [pen[0] + x2, pen[1] + y2],
                        [pen[0] + x, pen[1] + y],
                    )
                } else {
                    ([x1, y1], [x2, y2], [x, y])
                };
                pb.cubic_to(c1[0], c1[1], c2[0], c2[1], end[0], end[1]);
                last_cubic_ctrl = Some(c2);
                last_quad_ctrl = None;
                pen = end;
            }
            b'S' | b's' => {
                let rel = cmd == b's';
                let x2 = cur.next_number().ok_or("Thiếu x2 cho S")?;
                let y2 = cur.next_number().ok_or("Thiếu y2 cho S")?;
                let x = cur.next_number().ok_or("Thiếu x cho S")?;
                let y = cur.next_number().ok_or("Thiếu y cho S")?;
                let c1 = match last_cubic_ctrl {
                    Some(prev) => [2.0 * pen[0] - prev[0], 2.0 * pen[1] - prev[1]],
                    None => pen,
                };
                let (c2, end) = if rel {
                    ([pen[0] + x2, pen[1] + y2], [pen[0] + x, pen[1] + y])
                } else {
                    ([x2, y2], [x, y])
                };
                pb.cubic_to(c1[0], c1[1], c2[0], c2[1], end[0], end[1]);
                last_cubic_ctrl = Some(c2);
                last_quad_ctrl = None;
                pen = end;
            }
            b'Q' | b'q' => {
                let rel = cmd == b'q';
                let cx = cur.next_number().ok_or("Thiếu cx cho Q")?;
                let cy = cur.next_number().ok_or("Thiếu cy cho Q")?;
                let x = cur.next_number().ok_or("Thiếu x cho Q")?;
                let y = cur.next_number().ok_or("Thiếu y cho Q")?;
                let (c, end) = if rel {
                    ([pen[0] + cx, pen[1] + cy], [pen[0] + x, pen[1] + y])
                } else {
                    ([cx, cy], [x, y])
                };
                pb.quad_to(c[0], c[1], end[0], end[1]);
                last_quad_ctrl = Some(c);
                last_cubic_ctrl = None;
                pen = end;
            }
            b'T' | b't' => {
                let rel = cmd == b't';
                let x = cur.next_number().ok_or("Thiếu x cho T")?;
                let y = cur.next_number().ok_or("Thiếu y cho T")?;
                let c = match last_quad_ctrl {
                    Some(prev) => [2.0 * pen[0] - prev[0], 2.0 * pen[1] - prev[1]],
                    None => pen,
                };
                let end = if rel {
                    [pen[0] + x, pen[1] + y]
                } else {
                    [x, y]
                };
                pb.quad_to(c[0], c[1], end[0], end[1]);
                last_quad_ctrl = Some(c);
                last_cubic_ctrl = None;
                pen = end;
            }
            b'A' | b'a' => {
                let rel = cmd == b'a';
                let rx = cur.next_number().ok_or("Thiếu rx cho A")?.abs();
                let ry = cur.next_number().ok_or("Thiếu ry cho A")?.abs();
                let x_rot = cur.next_number().ok_or("Thiếu rot cho A")?;
                let large_arc = cur.next_flag().ok_or("Thiếu large-arc flag cho A")?;
                let sweep = cur.next_flag().ok_or("Thiếu sweep flag cho A")?;
                let x = cur.next_number().ok_or("Thiếu x cho A")?;
                let y = cur.next_number().ok_or("Thiếu y cho A")?;
                let end = if rel {
                    [pen[0] + x, pen[1] + y]
                } else {
                    [x, y]
                };
                emit_svg_arc(pb, pen, end, rx, ry, x_rot, large_arc, sweep);
                pen = end;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'Z' | b'z' => {
                pb.close();
                pen = start;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            other => {
                return Err(format!("Lệnh SVG path không hỗ trợ: '{}'", other as char));
            }
        }
    }
    Ok(())
}

/// Chuyển cung elip SVG (`A`/`a`) sang các đoạn Cubic Bézier theo thuật toán chuẩn W3C SVG F.6.5–F.6.6.
#[allow(clippy::too_many_arguments)]
fn emit_svg_arc(
    pb: &mut VectorPathBuilder,
    p1: [f32; 2],
    p2: [f32; 2],
    mut rx: f32,
    mut ry: f32,
    x_rot_deg: f32,
    large_arc: bool,
    sweep: bool,
) {
    if (p1[0] - p2[0]).abs() < 1e-5 && (p1[1] - p2[1]).abs() < 1e-5 {
        return;
    }
    if rx < 1e-5 || ry < 1e-5 {
        pb.line_to(p2[0], p2[1]);
        return;
    }

    let phi = x_rot_deg.to_radians();
    let (sin_p, cos_p) = phi.sin_cos();
    let dx2 = (p1[0] - p2[0]) * 0.5;
    let dy2 = (p1[1] - p2[1]) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-8);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_p * cxp - sin_p * cyp + (p1[0] + p2[0]) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (p1[1] + p2[1]) * 0.5;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-8);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut dtheta = angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }

    let segs = (dtheta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = dtheta / segs as f32;
    let alpha = (step * 0.25).tan() * (4.0 / 3.0);

    for i in 0..segs {
        let t0 = theta1 + i as f32 * step;
        let t1 = t0 + step;
        let (s0, c0) = t0.sin_cos();
        let (s1, c1) = t1.sin_cos();

        let map_pt = |ex: f32, ey: f32| -> [f32; 2] {
            let x = rx * ex;
            let y = ry * ey;
            [cos_p * x - sin_p * y + cx, sin_p * x + cos_p * y + cy]
        };

        let c1_pt = map_pt(c0 - alpha * s0, s0 + alpha * c0);
        let c2_pt = map_pt(c1 + alpha * s1, s1 - alpha * c1);
        let e_pt = map_pt(c1, s1);
        pb.cubic_to(c1_pt[0], c1_pt[1], c2_pt[0], c2_pt[1], e_pt[0], e_pt[1]);
    }
}
