//! Hình học văn bản (Shaping Metrics, Hit-Testing, Caret, Multi-Line Selection) và
//! **Per-Line Shaped Layout Cache (`LineLayoutCache`)** tương đương `LineLayoutCache` của GPUI — Wave 8 Pha 8.2.
//!
//! - [`TextMetrics`]: kích thước nội tại (logical px) phục vụ `taffy` layout.
//! - [`LineMetrics`]: thông số từng dòng trực quan (`line_index`, `logical_line`, `byte_range`, `top`, `baseline`, `height`, `width`, `rtl`, `is_wrapped`).
//! - [`GlyphCluster`]: cụm glyph UTF-8 đã định hình kèm hướng BiDi (`rtl`) dùng cho hit-test & bôi đen chính xác.
//! - `LineLayoutCache`: bộ nhớ đệm LRU theo từng dòng logic (độc lập với tọa độ `y` và `max_height`),
//!   giúp chỉnh sửa 1 dòng trong tài liệu trăm/nghìn dòng chỉ shape lại đúng **1 dòng** thay vì cả đoạn văn!

use std::collections::HashMap;
use std::ops::Range;

use uicraft_behaviors::{Point, Rect};

use crate::scene::{Color, PaintCx, TextAlign};
use crate::text::{
    DecorationRect, PositionedGlyph, RunKeyMeta, ShapedLayout, TextEngine, TextOverflow, TextRun,
    TextStyle, hash_style_into, mix_fnv, text_extent_px, text_origin_px,
};

pub(crate) const DEFAULT_MAX_CACHED_LINES: usize = 4096;

/// Kích thước nội tại của đoạn văn bản theo đơn vị **logical pixels** (dùng trực tiếp cho `taffy` layout).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TextMetrics {
    pub width: f32,
    pub height: f32,
    pub line_count: usize,
}

/// Thông số hình học của 1 dòng trực quan (theo đơn vị **logical pixels**, tương đối so với góc trên-trái `rect`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineMetrics {
    /// Chỉ số dòng trực quan (`0..line_count`, tăng cả khi soft-wrap).
    pub line_index: usize,
    /// Chỉ số đoạn/dòng logic gốc phân tách bởi `\n`.
    pub logical_line: usize,
    /// Dải byte UTF-8 trong chuỗi văn bản đầy đủ thuộc dòng trực quan này.
    pub byte_range: Range<usize>,
    /// Tọa độ đỉnh dòng (logical px, tương đối so với `rect.y`).
    pub top: f32,
    /// Tọa độ đường cơ sở chữ (logical px, tương đối so với `rect.y`).
    pub baseline: f32,
    /// Chiều cao dòng (logical px).
    pub height: f32,
    /// Bề rộng thực của chữ trên dòng (logical px).
    pub width: f32,
    /// `true` nếu dòng có hướng đọc chính phải-sang-trái (RTL).
    pub rtl: bool,
    /// `true` nếu dòng này là phần xuống dòng mềm (soft-wrap) của cùng `logical_line`.
    pub is_wrapped: bool,
}

/// Một cụm glyph đã định vị trên dòng trực quan (tọa độ physical px tương đối so với gốc `rect`),
/// giữ nguyên dải byte UTF-8 tuyệt đối trong tài liệu và cờ hướng đọc BiDi (`rtl`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphCluster {
    pub byte_start: usize,
    pub byte_end: usize,
    pub x: f32,
    pub w: f32,
    pub rtl: bool,
}

/// Thông tin 1 dòng trực quan lưu bên trong [`ShapedLayout`] theo tọa độ **physical pixels**.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VisualLineLayout {
    pub line_index: usize,
    pub logical_line: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub top: f32,
    pub baseline: f32,
    pub height: f32,
    pub width: f32,
    pub rtl: bool,
    pub is_wrapped: bool,
    pub cluster_range: Range<usize>,
}

/// Một đoạn/dòng logic sau khi tách chuỗi (single-style hoặc Rich Text) theo ký tự xuống dòng `\n`.
pub(crate) struct LogicalLineSlice<'a> {
    pub byte_start: usize,
    pub runs: Vec<(&'a str, TextStyle, Option<Color>)>,
}

/// Tách danh sách `runs` theo ký tự xuống dòng `\n` (tự xử lý `\r\n`), bảo toàn chính xác
/// `byte_start` UTF-8 tuyệt đối trong tài liệu gốc và giữ lại dòng trống cuối nếu kết thúc bằng `\n`.
pub(crate) fn split_runs_by_newline<'a>(
    runs: &[(&'a str, TextStyle, Option<Color>)],
) -> Vec<LogicalLineSlice<'a>> {
    if runs.is_empty() {
        return Vec::new();
    }
    let fallback_style = runs[0].1;
    let mut lines: Vec<LogicalLineSlice<'a>> = Vec::new();
    let mut cur_runs: Vec<(&'a str, TextStyle, Option<Color>)> = Vec::new();
    let mut cur_line_start = 0usize;
    let mut byte_cursor = 0usize;

    for &(text, style, bg) in runs {
        let mut pos = 0usize;
        let bytes = text.as_bytes();
        while pos < bytes.len() {
            if let Some(rel_nl) = bytes[pos..].iter().position(|&b| b == b'\n') {
                let end = pos + rel_nl;
                let seg_end = if end > pos && bytes[end - 1] == b'\r' {
                    end - 1
                } else {
                    end
                };
                if seg_end > pos {
                    cur_runs.push((&text[pos..seg_end], style, bg));
                }
                if cur_runs.is_empty() {
                    cur_runs.push(("", style, bg));
                }
                lines.push(LogicalLineSlice {
                    byte_start: cur_line_start,
                    runs: std::mem::take(&mut cur_runs),
                });
                byte_cursor += rel_nl + 1;
                cur_line_start = byte_cursor;
                pos = end + 1;
            } else {
                let seg = &text[pos..];
                if !seg.is_empty() {
                    cur_runs.push((seg, style, bg));
                }
                byte_cursor += seg.len();
                pos = bytes.len();
            }
        }
    }

    if cur_runs.is_empty() {
        cur_runs.push(("", fallback_style, None));
    }
    lines.push(LogicalLineSlice {
        byte_start: cur_line_start,
        runs: cur_runs,
    });

    lines
}

/// Khóa cache của 1 dòng logic trong [`LineLayoutCache`] (độc lập với tọa độ `y` và `max_h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineKeyMeta {
    pub max_width_px: Option<u32>,
    pub align: TextAlign,
    pub scale_bits: u32,
    pub base_line_height_bits: u32,
}

/// Dữ liệu đã shape của 1 dòng logic (các tọa độ `rel_y` / `top` / `baseline` tính từ `0.0`,
/// dải byte `byte_start` / `byte_end` tính từ `0` của dòng logic đó).
#[derive(Debug)]
pub(crate) struct CachedLine {
    pub visual_lines: Vec<VisualLineLayout>,
    pub glyphs: Vec<PositionedGlyph>,
    pub clusters: Vec<GlyphCluster>,
    pub backgrounds: Vec<DecorationRect>,
    pub decorations: Vec<DecorationRect>,
    pub max_width: f32,
    pub total_height: f32,
}

struct CachedLineEntry {
    runs: Vec<RunKeyMeta>,
    meta: LineKeyMeta,
    last_used: u64,
    line: CachedLine,
}

/// Bộ nhớ đệm LRU theo từng dòng logic (tương đương `LineLayoutCache` của GPUI).
/// Khi sửa 1 dòng trong đoạn nhiều dòng, mọi dòng không đổi hit 100% cache mà không gọi lại HarfBuzz!
pub(crate) struct LineLayoutCache {
    buckets: HashMap<u64, Vec<CachedLineEntry>>,
    len: usize,
    max_entries: usize,
    tick: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl LineLayoutCache {
    pub fn new(max_entries: usize) -> Self {
        let cap = max_entries.max(1);
        Self {
            buckets: HashMap::with_capacity(cap.min(512)),
            len: 0,
            max_entries: cap,
            tick: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    pub fn get_or_insert_with(
        &mut self,
        runs: &[(&str, TextStyle, Option<Color>)],
        meta: LineKeyMeta,
        shape: impl FnOnce() -> CachedLine,
    ) -> &CachedLine {
        let hash = hash_line_key(runs, meta);
        let tick = self.next_tick();
        if let Some(bucket) = self.buckets.get(&hash)
            && let Some(idx) = bucket.iter().position(|e| {
                e.meta == meta
                    && e.runs.len() == runs.len()
                    && e.runs
                        .iter()
                        .zip(runs)
                        .all(|(k, &(txt, st, bg))| k.matches_run(txt, st, bg))
            })
        {
            let entry = &mut self.buckets.get_mut(&hash).expect("cached bucket")[idx];
            entry.last_used = tick;
            self.hits += 1;
            return &entry.line;
        }
        self.misses += 1;
        if self.len >= self.max_entries {
            self.evict_coldest_quarter();
        }
        let key_runs = runs
            .iter()
            .map(|&(txt, st, bg)| RunKeyMeta::from_parts(txt, st, bg))
            .collect();
        let bucket = self.buckets.entry(hash).or_default();
        let idx = bucket.len();
        bucket.push(CachedLineEntry {
            runs: key_runs,
            meta,
            last_used: tick,
            line: shape(),
        });
        self.len += 1;
        &bucket[idx].line
    }

    fn evict_coldest_quarter(&mut self) {
        if self.len == 0 {
            return;
        }
        let to_evict = (self.max_entries / 4).max(1).min(self.len);
        let mut ages: Vec<u64> = Vec::with_capacity(self.len);
        for bucket in self.buckets.values() {
            for e in bucket {
                ages.push(e.last_used);
            }
        }
        if ages.is_empty() {
            return;
        }
        let nth = to_evict - 1;
        ages.select_nth_unstable(nth);
        let cutoff = ages[nth];

        let mut removed = 0usize;
        self.buckets.retain(|_, bucket| {
            bucket.retain(|e| {
                if removed < to_evict && e.last_used <= cutoff {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
            !bucket.is_empty()
        });
        self.len = self.len.saturating_sub(removed);
        self.evictions += removed as u64;
    }
}

fn hash_line_key(runs: &[(&str, TextStyle, Option<Color>)], meta: LineKeyMeta) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    mix_fnv(&mut h, &(runs.len() as u32).to_le_bytes());
    for &(txt, st, bg) in runs {
        mix_fnv(&mut h, txt.as_bytes());
        mix_fnv(&mut h, &[0xFF]);
        hash_style_into(&mut h, st, bg);
    }
    match meta.max_width_px {
        Some(w) => {
            mix_fnv(&mut h, &[1]);
            mix_fnv(&mut h, &w.to_le_bytes());
        }
        None => mix_fnv(&mut h, &[0]),
    }
    mix_fnv(
        &mut h,
        &[match meta.align {
            TextAlign::Left => 0,
            TextAlign::Center => 1,
            TextAlign::Right => 2,
            TextAlign::Justify => 3,
        }],
    );
    mix_fnv(&mut h, &meta.scale_bits.to_le_bytes());
    mix_fnv(&mut h, &meta.base_line_height_bits.to_le_bytes());
    h
}

/// Đảm bảo `idx` nằm trong `0..=text.len()` và luôn đứng trên biên ký tự UTF-8 hợp lệ.
#[inline]
pub(crate) fn clamp_char_boundary(text: &str, idx: usize) -> usize {
    let mut pos = idx.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

impl ShapedLayout {
    /// Kích thước nội tại của văn bản đã định hình (đơn vị **logical pixels**).
    pub fn text_metrics(&self, scale: f32) -> TextMetrics {
        let inv = 1.0 / scale.max(0.01);
        TextMetrics {
            width: self.width * inv,
            height: self.height * inv,
            line_count: self.lines.len(),
        }
    }

    /// Trả về thông số hình học của toàn bộ các dòng trực quan (đơn vị **logical pixels**).
    pub fn line_metrics(&self, scale: f32) -> Vec<LineMetrics> {
        let inv = 1.0 / scale.max(0.01);
        self.lines
            .iter()
            .map(|l| LineMetrics {
                line_index: l.line_index,
                logical_line: l.logical_line,
                byte_range: l.byte_start..l.byte_end,
                top: l.top * inv,
                baseline: l.baseline * inv,
                height: l.height * inv,
                width: l.width * inv,
                rtl: l.rtl,
                is_wrapped: l.is_wrapped,
            })
            .collect()
    }

    /// **Hit-Testing**: chuyển tọa độ chuột logical `point` trong khung `rect` thành chỉ số byte UTF-8
    /// chính xác từng cụm glyph & BiDi (LTR/RTL).
    pub fn index_for_point(&self, rect: Rect, point: Point, scale: f32) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let scale = scale.max(0.01);
        let [origin_x, origin_y] = text_origin_px(rect, self.align, scale);
        let rel_x = (point.x * f64::from(scale) - f64::from(origin_x)) as f32;
        let rel_y = (point.y * f64::from(scale) - f64::from(origin_y)) as f32;

        // 1. Tìm dòng trực quan chứa `rel_y` (hoặc dòng đầu/cuối nếu bấm ngoài trục dọc).
        let line = if rel_y < self.lines[0].top {
            &self.lines[0]
        } else if let Some(last) = self.lines.last()
            && rel_y >= last.top + last.height
        {
            last
        } else {
            self.lines
                .iter()
                .find(|l| rel_y >= l.top && rel_y < l.top + l.height)
                .unwrap_or_else(|| {
                    self.lines
                        .iter()
                        .min_by(|a, b| {
                            let da = (rel_y - (a.top + a.height * 0.5)).abs();
                            let db = (rel_y - (b.top + b.height * 0.5)).abs();
                            da.total_cmp(&db)
                        })
                        .unwrap_or(&self.lines[0])
                })
        };

        let clusters = &self.clusters[line.cluster_range.clone()];
        if clusters.is_empty() {
            return line.byte_start;
        }

        // 2. Xét các cụm glyph trên dòng theo thứ tự trực quan từ trái sang phải.
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut leftmost = &clusters[0];
        let mut rightmost = &clusters[0];

        for c in clusters {
            if c.x < min_x {
                min_x = c.x;
                leftmost = c;
            }
            if c.x + c.w > max_x {
                max_x = c.x + c.w;
                rightmost = c;
            }
        }

        if rel_x <= min_x {
            return if leftmost.rtl {
                leftmost.byte_end
            } else {
                leftmost.byte_start
            };
        }
        if rel_x >= max_x {
            return if rightmost.rtl {
                rightmost.byte_start
            } else {
                rightmost.byte_end
            };
        }

        // Tìm cụm chứa `rel_x`, hoặc cụm gần tâm nhất nếu rơi vào khoảng trắng kerning/justify.
        let mut best: Option<&GlyphCluster> = None;
        let mut best_dist = f32::INFINITY;
        for c in clusters {
            if rel_x >= c.x && rel_x <= c.x + c.w {
                best = Some(c);
                break;
            }
            let dist = if rel_x < c.x {
                c.x - rel_x
            } else {
                rel_x - (c.x + c.w)
            };
            if dist < best_dist {
                best_dist = dist;
                best = Some(c);
            }
        }

        if let Some(c) = best {
            let mid = c.x + c.w * 0.5;
            if c.rtl {
                if rel_x < mid {
                    c.byte_end
                } else {
                    c.byte_start
                }
            } else if rel_x < mid {
                c.byte_start
            } else {
                c.byte_end
            }
        } else {
            line.byte_start
        }
    }

    /// Tính hình chữ nhật con trỏ văn bản (`Rect` logical px, rộng `2.0 px`) tại chỉ số byte UTF-8 `byte_idx`.
    pub fn caret_rect_for_index(
        &self,
        text: &str,
        rect: Rect,
        byte_idx: usize,
        align: TextAlign,
        scale: f32,
    ) -> Rect {
        let scale = scale.max(0.01);
        let inv = 1.0 / scale;
        let [origin_x, origin_y] = text_origin_px(rect, self.align, scale)
            .map(|coord| f64::from(coord) / f64::from(scale));
        let width_px = text_extent_px(rect.width, scale);
        let idx = clamp_char_boundary(text, byte_idx);

        if self.lines.is_empty() {
            return Rect {
                x: origin_x + f64::from(empty_line_x_px(width_px, align) * inv),
                y: origin_y,
                width: 2.0,
                height: (self.default_line_height * inv).max(12.0) as f64,
            };
        }

        // Tìm dòng trực quan chứa `idx`: ưu tiên dòng có cluster bắt đầu đúng tại `idx` (downstream affinity khi soft-wrap).
        let line = self
            .lines
            .iter()
            .find(|l| {
                self.clusters[l.cluster_range.clone()]
                    .iter()
                    .any(|c| c.byte_start == idx)
            })
            .or_else(|| {
                self.lines
                    .iter()
                    .find(|l| idx >= l.byte_start && idx <= l.byte_end)
            })
            .or_else(|| {
                if idx <= self.lines[0].byte_start {
                    Some(&self.lines[0])
                } else {
                    self.lines.last()
                }
            })
            .unwrap_or(&self.lines[0]);

        let clusters = &self.clusters[line.cluster_range.clone()];
        let caret_x_px = if clusters.is_empty() {
            empty_line_x_px(width_px, align)
        } else {
            caret_x_in_clusters(clusters, idx, line.rtl)
        };

        Rect {
            x: origin_x + f64::from(caret_x_px * inv),
            y: origin_y + f64::from(line.top * inv),
            width: 2.0,
            height: (line.height * inv) as f64,
        }
    }

    /// Tính danh sách các hình chữ nhật bôi đen đa dòng (logical px, tự gộp liền mạch theo từng dòng
    /// và hỗ trợ chính xác BiDi/RTL cũng như dòng trống).
    pub fn selection_rects(
        &self,
        text: &str,
        rect: Rect,
        range: Range<usize>,
        align: TextAlign,
        scale: f32,
    ) -> Vec<Rect> {
        let start = clamp_char_boundary(text, range.start);
        let end = clamp_char_boundary(text, range.end);
        if start >= end || self.lines.is_empty() {
            return Vec::new();
        }

        let scale = scale.max(0.01);
        let inv = 1.0 / scale;
        let [origin_x, origin_y] = text_origin_px(rect, self.align, scale)
            .map(|coord| f64::from(coord) / f64::from(scale));
        let empty_sel_w = (self.default_line_height * 0.35).max(4.0);
        let mut out = Vec::new();
        let mut intervals: Vec<(f32, f32)> = Vec::new();

        for line in &self.lines {
            let clusters = &self.clusters[line.cluster_range.clone()];
            if clusters.is_empty() {
                // Dòng trống nằm trong vùng bôi đen (vd giữa "A\n\nB")
                if start <= line.byte_start && line.byte_start < end {
                    let x0 = empty_line_x_px(text_extent_px(rect.width, scale), align);
                    out.push(Rect {
                        x: origin_x + f64::from(x0 * inv),
                        y: origin_y + f64::from(line.top * inv),
                        width: (empty_sel_w * inv) as f64,
                        height: (line.height * inv) as f64,
                    });
                }
                continue;
            }

            if end <= line.byte_start || start >= line.byte_end {
                continue;
            }

            intervals.clear();
            for c in clusters {
                if c.byte_end <= start || c.byte_start >= end {
                    continue;
                }
                let span_len = (c.byte_end - c.byte_start).max(1) as f32;
                let t0 = (start.saturating_sub(c.byte_start) as f32 / span_len).clamp(0.0, 1.0);
                let t1 = (end.min(c.byte_end).saturating_sub(c.byte_start) as f32 / span_len)
                    .clamp(0.0, 1.0);
                let (x0, x1) = if c.rtl {
                    (c.x + c.w * (1.0 - t1), c.x + c.w * (1.0 - t0))
                } else {
                    (c.x + c.w * t0, c.x + c.w * t1)
                };
                if x1 > x0 {
                    intervals.push((x0, x1));
                }
            }

            if intervals.is_empty() {
                continue;
            }
            intervals.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut cur = intervals[0];
            for &(x0, x1) in &intervals[1..] {
                if x0 <= cur.1 + 1.5 {
                    cur.1 = cur.1.max(x1);
                } else {
                    out.push(Rect {
                        x: origin_x + f64::from(cur.0 * inv),
                        y: origin_y + f64::from(line.top * inv),
                        width: ((cur.1 - cur.0) * inv) as f64,
                        height: (line.height * inv) as f64,
                    });
                    cur = (x0, x1);
                }
            }
            out.push(Rect {
                x: origin_x + f64::from(cur.0 * inv),
                y: origin_y + f64::from(line.top * inv),
                width: ((cur.1 - cur.0) * inv) as f64,
                height: (line.height * inv) as f64,
            });
        }

        out
    }
}

fn empty_line_x_px(max_w_px: f32, align: TextAlign) -> f32 {
    match align {
        TextAlign::Left | TextAlign::Justify => 0.0,
        TextAlign::Center => (max_w_px * 0.5).max(0.0),
        TextAlign::Right => max_w_px.max(0.0),
    }
}

fn caret_x_in_clusters(clusters: &[GlyphCluster], idx: usize, line_rtl: bool) -> f32 {
    // 1. Khớp chính xác điểm bắt đầu hoặc rơi giữa 1 cụm glyph (vd ligature "fi").
    for c in clusters {
        if idx == c.byte_start {
            return if c.rtl { c.x + c.w } else { c.x };
        }
        if idx > c.byte_start && idx < c.byte_end {
            let t = (idx - c.byte_start) as f32 / (c.byte_end - c.byte_start).max(1) as f32;
            return if c.rtl {
                c.x + c.w * (1.0 - t)
            } else {
                c.x + c.w * t
            };
        }
    }
    // 2. Khớp điểm kết thúc của 1 cụm glyph (vd ngay cuối dòng hoặc cuối từ trước khoảng trắng).
    for c in clusters.iter().rev() {
        if idx == c.byte_end {
            return if c.rtl { c.x } else { c.x + c.w };
        }
    }
    // 3. Fallback an toàn theo hướng dòng.
    if line_rtl {
        clusters
            .iter()
            .map(|c| c.x)
            .fold(f32::INFINITY, f32::min)
            .max(0.0)
    } else {
        clusters.iter().map(|c| c.x + c.w).fold(0.0_f32, f32::max)
    }
}

/// Bộ tham số thị giác opt-in (0 màu cứng trong lõi) cho [`paint_text_editor`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextEditPaintStyle {
    pub text_style: TextStyle,
    pub selection_color: Color,
    pub caret_color: Color,
    pub preedit_color: Option<(u8, u8, u8)>,
    pub preedit_bg: Option<Color>,
    pub caret_width: f64,
}

impl TextEditPaintStyle {
    pub const fn new(text_style: TextStyle, selection_color: Color, caret_color: Color) -> Self {
        Self {
            text_style,
            selection_color,
            caret_color,
            preedit_color: None,
            preedit_bg: None,
            caret_width: 2.0,
        }
    }

    pub const fn with_preedit(mut self, rgb: (u8, u8, u8), bg: Option<Color>) -> Self {
        self.preedit_color = Some(rgb);
        self.preedit_bg = bg;
        self
    }

    pub const fn with_caret_width(mut self, width: f64) -> Self {
        self.caret_width = width;
        self
    }
}

pub(crate) struct EditorComposition {
    pub(crate) replaced: Range<usize>,
    pub(crate) text: String,
    pub(crate) runs: Vec<TextRun>,
    pub(crate) caret: usize,
}

impl EditorComposition {
    pub(crate) fn new(
        text: &str,
        cursor: usize,
        selection: Option<(usize, usize)>,
        preedit: Option<&str>,
        style: TextEditPaintStyle,
    ) -> Option<Self> {
        let preedit = preedit.filter(|text| !text.is_empty())?;
        let caret = clamp_char_boundary(text, cursor);
        let replaced = selection
            .map(|(start, end)| clamp_char_boundary(text, start)..clamp_char_boundary(text, end))
            .filter(|range| !range.is_empty())
            .unwrap_or(caret..caret);
        let prefix = &text[..replaced.start];
        let suffix = &text[replaced.end..];
        let mut displayed = String::with_capacity(prefix.len() + preedit.len() + suffix.len());
        displayed.push_str(prefix);
        displayed.push_str(preedit);
        displayed.push_str(suffix);

        let mut preedit_style = style.text_style.underline(true);
        if let Some(rgb) = style.preedit_color {
            preedit_style.rgb = rgb;
        }
        let mut run = TextRun::new(preedit.to_owned(), preedit_style);
        if let Some(bg) = style.preedit_bg {
            run = run.with_bg(bg);
        }
        let mut runs = Vec::with_capacity(3);
        if !prefix.is_empty() {
            runs.push(TextRun::new(prefix.to_owned(), style.text_style));
        }
        runs.push(run);
        if !suffix.is_empty() {
            runs.push(TextRun::new(suffix.to_owned(), style.text_style));
        }

        Some(Self {
            caret: replaced.start + preedit.len(),
            replaced,
            text: displayed,
            runs,
        })
    }
}

/// Vẽ hoàn chỉnh một vùng nhập liệu (`TextInput` / `TextArea` / `Editable`) gồm:
/// 1. Nền **Selection Highlight** đa dòng / BiDi (phía dưới chữ).
/// 2. Văn bản + **IME Preedit Underline** thay đoạn được chọn hoặc chèn tại con trỏ khi soạn IME.
/// 3. **Caret nhấp nháy** (chỉ 1 lệnh `FillRoundedRect` rộng `caret_width` → khi nhấp nháy,
///    `DamageTracker` chỉ vẽ lại đúng dải 2px của con trỏ!).
///
/// Trả về tọa độ `Rect` của con trỏ trên màn hình (logical px) để phát thẳng vào `Effect::SetImeCursorArea`!
#[allow(clippy::too_many_arguments)]
pub fn paint_text_editor(
    cx: &mut PaintCx,
    engine: &mut TextEngine,
    viewport_rect: Rect,
    text: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
    preedit: Option<&str>,
    caret_visible: bool,
    scroll_offset: Point,
    align: TextAlign,
    style: TextEditPaintStyle,
    scale: f32,
) -> Rect {
    let content_rect = Rect {
        x: viewport_rect.x - scroll_offset.x,
        y: viewport_rect.y - scroll_offset.y,
        width: viewport_rect.width + scroll_offset.x,
        height: viewport_rect.height + scroll_offset.y,
    };
    let composition = EditorComposition::new(text, cursor, selection, preedit, style);
    let shape = if let Some(composition) = &composition {
        engine.layout_rich(
            content_rect,
            &composition.runs,
            align,
            TextOverflow::Clip,
            scale,
        )
    } else {
        engine.layout_single(content_rect, text, style.text_style, align, scale)
    };

    cx.push_clip(viewport_rect);
    let caret = paint_editor_content(
        cx,
        shape,
        content_rect,
        text,
        cursor,
        selection,
        composition,
        caret_visible,
        align,
        style,
        scale,
    );
    cx.pop_clip();
    caret
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_editor_content(
    cx: &mut PaintCx<'_>,
    shape: &ShapedLayout,
    content_rect: Rect,
    text: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
    composition: Option<EditorComposition>,
    caret_visible: bool,
    align: TextAlign,
    style: TextEditPaintStyle,
    scale: f32,
) -> Rect {
    let caret_rect = if let Some(composition) = composition {
        cx.draw_rich_text(content_rect, composition.runs, align, TextOverflow::Clip);
        shape.caret_rect_for_index(
            &composition.text,
            content_rect,
            composition.caret,
            align,
            scale,
        )
    } else {
        if let Some((start, end)) = selection {
            for rect in shape.selection_rects(text, content_rect, start..end, align, scale) {
                cx.fill_rounded_rect(rect, 2.0, style.selection_color);
            }
        }
        cx.draw_text_aligned(content_rect, text.to_string(), style.text_style, align);
        shape.caret_rect_for_index(text, content_rect, cursor, align, scale)
    };

    // 3. Con trỏ văn bản (Exact Pixel Damage chỉ đánh bẩn đúng dải caret_width × line_height khi nhấp nháy!)
    let caret_draw = Rect {
        x: caret_rect.x,
        y: caret_rect.y,
        width: style.caret_width.max(1.0),
        height: caret_rect.height,
    };
    if caret_visible {
        cx.fill_rounded_rect(caret_draw, 1.0, style.caret_color);
    }

    caret_draw
}

/// Một dòng hiển thị truyền vào [`paint_virtual_code_lines`] (tách rời hoàn toàn khỏi `uicraft-primitives`!).
#[derive(Debug, Clone)]
pub struct VirtualCodeLine {
    pub line_index: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub text: String,
    pub runs: Vec<TextRun>,
}

/// Tham số thị giác opt-in (0 màu cứng trong lõi) cho [`paint_virtual_code_lines`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualCodePaintStyle {
    pub font_style: TextStyle,
    pub line_height: f64,
    pub show_line_numbers: bool,
    pub gutter_width: f64,
    pub gutter_bg: Color,
    pub line_number_rgb: (u8, u8, u8),
    pub active_line_bg: Color,
    pub selection_color: Color,
    pub caret_color: Color,
    pub caret_width: f64,
}

impl VirtualCodePaintStyle {
    fn line_number_width(self) -> f64 {
        if self.show_line_numbers {
            self.gutter_width.max(36.0)
        } else {
            0.0
        }
    }

    /// Logical bounds used to shape a code row. Unwrapped lines are clipped at paint time.
    pub fn code_text_rect(self, viewport: Rect, soft_wrap: bool) -> Rect {
        let gutter = self.line_number_width();
        Rect {
            x: viewport.x + gutter + 8.0,
            width: if soft_wrap {
                (viewport.width - gutter - 12.0).max(20.0)
            } else {
                1_000_000.0
            },
            ..viewport
        }
    }

    pub fn row_text_style(self) -> TextStyle {
        if self.font_style.line_height.is_some() {
            self.font_style
        } else {
            self.font_style
                .line_height((self.line_height as f32 / self.font_style.size.max(1.0)).max(1.0))
        }
    }
}

/// Thông số hình học của một dòng code sau khi layout/wrap (đơn vị **logical pixels**).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrappedCodeLineMetrics {
    pub line_index: usize,
    pub top_y: f64,
    pub height: f64,
    pub visual_lines: usize,
}

/// Đo số dòng trực quan và chiều cao thực tế (logical px) của một [`VirtualCodeLine`] khi bật
/// `soft_wrap` với bề rộng khung mã `code_width`. Tận dụng chung `LineLayoutCache` với bước vẽ
/// nên khung hình vẽ ngay sau đó hit **100% cache** (0 lần shape lặp lại).
pub fn measure_wrapped_code_line_height(
    engine: &mut TextEngine,
    line: &VirtualCodeLine,
    code_width: f64,
    font_style: TextStyle,
    base_line_height: f64,
    scale: f32,
) -> (f64, usize) {
    let lh_mult = (base_line_height as f32 / font_style.size.max(1.0)).max(1.0);
    let wrapped_style = font_style.line_height(lh_mult);
    let max_w = Some(code_width.max(20.0) as f32);

    let metrics = if !line.runs.is_empty() {
        let runs: Vec<TextRun> = line
            .runs
            .iter()
            .map(|r| {
                let mut s = r.style;
                if s.line_height.is_none() {
                    s = s.line_height(lh_mult);
                }
                TextRun {
                    text: r.text.clone(),
                    style: s,
                    background: r.background,
                }
            })
            .collect();
        engine.measure_rich_text(&runs, TextOverflow::Clip, max_w, scale)
    } else if !line.text.is_empty() {
        engine.measure_text(&line.text, wrapped_style, max_w, scale)
    } else {
        TextMetrics {
            width: 0.0,
            height: base_line_height as f32,
            line_count: 1,
        }
    };

    let visual_lines = metrics.line_count.max(1);
    let height = (visual_lines as f64 * base_line_height).max(metrics.height as f64);
    (height, visual_lines)
}

/// Vẽ trình soạn thảo mã nguồn ảo hóa $O(1)$ (chỉ nhận đúng ~30 dòng hiển thị trong tổng số 100k+ dòng):
/// - Cột số dòng (Line Numbers Gutter) tùy chọn.
/// - Nền dòng đang chọn & vùng chọn **Multi-Cursor**.
/// - Cú pháp Rich Text (`DrawRichText` từng dòng — tận dụng 100% `LineLayoutCache`!).
/// - **Multi-Cursor Carets** (mỗi caret là 1 `FillRoundedRect` rộng `caret_width` → Caret Blink chỉ đánh bẩn đúng dải 2px!).
/// - Khi không wrap (`soft_wrap = false`), giữ dòng trên 1 hàng ngang và cắt gọn ở mép viewport
///   để kéo resize bề rộng cửa sổ **hit 100% `LineLayoutCache`** (0 re-shape!).
#[allow(clippy::too_many_arguments)]
pub fn paint_virtual_code_lines(
    cx: &mut PaintCx,
    engine: &mut TextEngine,
    viewport_rect: Rect,
    lines: &[VirtualCodeLine],
    scroll_y: f64,
    cursors: &[(usize, usize)], // (anchor, head) cho mọi con trỏ Multi-Cursor
    caret_visible: bool,
    style: VirtualCodePaintStyle,
    scale: f32,
) {
    let _ = paint_virtual_code_lines_wrapped(
        cx,
        engine,
        viewport_rect,
        lines,
        scroll_y,
        cursors,
        caret_visible,
        style,
        false,
        scale,
    );
}

/// Phiên bản hỗ trợ **Soft Wrap mượt khi resize** của [`paint_virtual_code_lines`]:
/// - Khi `soft_wrap == false`: mỗi dòng logic cao đúng `style.line_height`, không tự gãy dòng ngang
///   (cắt gọn ở mép `viewport_rect` và giữ nguyên `LineLayoutCache` khi kéo resize bề rộng!).
/// - Khi `soft_wrap == true`: tự động đo số dòng trực quan của từng dòng theo `viewport_rect.width`,
///   cộng dồn tọa độ Y theo chiều cao thực tế để các dòng dưới + số dòng gutter tự trượt theo mượt mà,
///   **không bao giờ đè nhau**, và đặt caret + vùng chọn chính xác trên đúng dòng phụ bị wrap!
///
/// Trả về danh sách [`WrappedCodeLineMetrics`] theo thứ tự các dòng đã xét để ứng dụng có thể đồng bộ
/// chiều cao scroll / hit-test (ví dụ với `VariableHeightVirtualizer`).
#[allow(clippy::too_many_arguments)]
pub fn paint_virtual_code_lines_wrapped(
    cx: &mut PaintCx,
    engine: &mut TextEngine,
    viewport_rect: Rect,
    lines: &[VirtualCodeLine],
    scroll_y: f64,
    cursors: &[(usize, usize)], // (anchor, head) cho mọi con trỏ Multi-Cursor
    caret_visible: bool,
    style: VirtualCodePaintStyle,
    soft_wrap: bool,
    scale: f32,
) -> Vec<WrappedCodeLineMetrics> {
    cx.push_clip(viewport_rect);

    let gutter_w = style.line_number_width();
    if gutter_w > 0.0 {
        cx.fill_rounded_rect(
            Rect {
                x: viewport_rect.x,
                y: viewport_rect.y,
                width: gutter_w,
                height: viewport_rect.height,
            },
            0.0,
            style.gutter_bg,
        );
    }

    let code_rect = style.code_text_rect(viewport_rect, soft_wrap);
    let code_w = code_rect.width;
    let lh_mult = (style.line_height as f32 / style.font_style.size.max(1.0)).max(1.0);
    let line_font_style = style.row_text_style();
    let num_style = TextStyle::new(
        (style.font_style.size - 1.0).max(10.0),
        style.line_number_rgb,
    )
    .family(style.font_style.family);

    let mut laid_out = Vec::with_capacity(lines.len());
    let mut wrapped_y = if let Some(first) = lines.first() {
        viewport_rect.y + (first.line_index as f64 * style.line_height) - scroll_y
    } else {
        viewport_rect.y - scroll_y
    };

    for line in lines {
        let (row_y, block_h, visual_lines) = if soft_wrap {
            let (h, vlines) = measure_wrapped_code_line_height(
                engine,
                line,
                code_w,
                line_font_style,
                style.line_height,
                scale,
            );
            let y = wrapped_y;
            wrapped_y += h;
            (y, h, vlines)
        } else {
            let y = viewport_rect.y + (line.line_index as f64 * style.line_height) - scroll_y;
            (y, style.line_height, 1)
        };

        laid_out.push(WrappedCodeLineMetrics {
            line_index: line.line_index,
            top_y: row_y,
            height: block_h,
            visual_lines,
        });

        if row_y + block_h < viewport_rect.y || row_y > viewport_rect.y + viewport_rect.height {
            continue;
        }

        let line_rect = Rect {
            y: row_y,
            height: block_h,
            ..code_rect
        };

        // 1. Nền dòng active phủ trọn toàn bộ khối (kể cả các dòng phụ khi wrap)
        let has_cursor = cursors
            .iter()
            .any(|&(_, head)| head >= line.byte_start && head <= line.byte_end);
        if has_cursor {
            cx.fill_rounded_rect(
                Rect {
                    x: viewport_rect.x + gutter_w,
                    y: row_y,
                    width: (viewport_rect.width - gutter_w).max(0.0),
                    height: block_h,
                },
                0.0,
                style.active_line_bg,
            );
        }

        // 2. Số dòng ở cột gutter (căn thẳng hàng với dòng trực quan đầu tiên của khối)
        if gutter_w > 0.0 {
            cx.draw_text_aligned(
                Rect {
                    x: viewport_rect.x + 2.0,
                    y: row_y,
                    width: gutter_w - 8.0,
                    height: style.line_height,
                },
                format!("{}", line.line_index + 1),
                num_style,
                TextAlign::Right,
            );
        }

        // 3. Nền vùng chọn (Multi-Cursor Selection) trên dòng này (hỗ trợ đa dòng phụ khi wrap)
        for &(anchor, head) in cursors {
            let (s, e) = if anchor <= head {
                (anchor, head)
            } else {
                (head, anchor)
            };
            if s < e && e > line.byte_start && s < line.byte_end {
                let rel_s = s.saturating_sub(line.byte_start).min(line.text.len());
                let rel_e = e.saturating_sub(line.byte_start).min(line.text.len());
                for sr in engine.selection_rects(
                    line_rect,
                    &line.text,
                    line_font_style,
                    TextAlign::Left,
                    rel_s..rel_e,
                    scale,
                ) {
                    cx.fill_rounded_rect(sr, 2.0, style.selection_color);
                }
            }
        }

        // 4. Văn bản cú pháp Rich Text (hoặc plain text nếu 0 run)
        if !line.runs.is_empty() {
            let runs = if soft_wrap {
                line.runs
                    .iter()
                    .map(|r| {
                        let mut s = r.style;
                        if s.line_height.is_none() {
                            s = s.line_height(lh_mult);
                        }
                        TextRun {
                            text: r.text.clone(),
                            style: s,
                            background: r.background,
                        }
                    })
                    .collect()
            } else {
                line.runs.clone()
            };
            cx.draw_rich_text(line_rect, runs, TextAlign::Left, TextOverflow::Clip);
        } else if !line.text.is_empty() {
            cx.draw_text_left_cow(line_rect, line.text.clone(), line_font_style);
        }

        // 5. Multi-Cursor Carets trên đúng dòng phụ (dùng `caret.y` thực tế khi soft_wrap!)
        if caret_visible {
            for &(_, head) in cursors {
                if head >= line.byte_start && head <= line.byte_end {
                    let rel = (head - line.byte_start).min(line.text.len());
                    let caret = engine.caret_rect_for_index(
                        line_rect,
                        &line.text,
                        line_font_style,
                        TextAlign::Left,
                        rel,
                        scale,
                    );
                    cx.fill_rounded_rect(
                        Rect {
                            x: caret.x,
                            y: caret.y + 1.0,
                            width: style.caret_width.max(1.0),
                            height: (style.line_height - 2.0).max(8.0),
                        },
                        1.0,
                        style.caret_color,
                    );
                }
            }
        }
    }

    cx.pop_clip();
    laid_out
}
