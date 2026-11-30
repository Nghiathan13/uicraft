//! Bộ định hình chữ nâng cao (`TextEngine`) dùng `cosmic-text 0.19` — Wave 8 Pha 8.1:
//! - **Rich Typography**: `FontFamily` (Sans/Serif/Monospace/Named), `weight` (`100..=900`), `italic`,
//!   `underline`, `strikethrough`, `letter_spacing`, `line_height`, `TextAlign` (`Left`/`Center`/`Right`/`Justify`),
//!   và `TextOverflow::Ellipsis` (`...`).
//! - **Rich Text (`TextRun`)**: trộn nhiều màu, font, đậm/nghiêng, gạch chân và nền highlight trên cùng đoạn văn.
//! - **Color Emoji RGBA8 thật**: giữ nguyên màu gốc của `SwashContent::Color` (đẩy qua GPU `ImageAtlas` & CPU RGBA blend).
//! - **Subpixel LCD Anti-Aliasing (`SubpixelMode::Rgb | Bgr`)**: lọc 5-tap LCD chống viền màu `[1,4,6,4,1]/16`
//!   kèm đường cong gamma bảo toàn độ nét thân chữ trên màn hình 1x DPI (0 dependency mới!).
//! - **Lazy `FontSystem` + Zero-Alloc Bounded LRU Eviction**: 0 MB font RAM nếu chưa vẽ chữ, Peak RAM phẳng tuyệt đối.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use cosmic_text::{
    Align as CosmicAlign, Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Family,
    FontSystem, Metrics, Shaping, Style as CosmicStyle, SubpixelBin, SwashCache, SwashContent,
    Weight, Wrap, fontdb,
};
use uicraft_behaviors::{Point, Rect};

use crate::scene::{Color, TextAlign};
use crate::text_metrics::{
    CachedLine, DEFAULT_MAX_CACHED_LINES, GlyphCluster, LineKeyMeta, LineLayoutCache, LineMetrics,
    TextMetrics, VisualLineLayout, split_runs_by_newline,
};

const DEFAULT_MAX_CACHED_LAYOUTS: usize = 1024;
const MAX_SUBPIXEL_CACHE_ENTRIES: usize = 2048;

/// Họ phông chữ (nhẹ, `Copy`, không cấp phát heap).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontFamily {
    #[default]
    SansSerif,
    Serif,
    Monospace,
    Named(&'static str),
}

impl FontFamily {
    fn to_cosmic(self) -> Family<'static> {
        match self {
            Self::SansSerif => Family::SansSerif,
            Self::Serif => Family::Serif,
            Self::Monospace => Family::Monospace,
            Self::Named(name) => Family::Name(name),
        }
    }

    pub(crate) fn hash_into(self, mix: &mut impl FnMut(&[u8])) {
        match self {
            Self::SansSerif => mix(&[0]),
            Self::Serif => mix(&[1]),
            Self::Monospace => mix(&[2]),
            Self::Named(name) => {
                mix(&[3]);
                mix(name.as_bytes());
            }
        }
    }
}

/// Xử lý tràn văn bản khi vượt kích thước vùng vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextOverflow {
    /// Cắt gọn trong vùng clip (mặc định).
    #[default]
    Clip,
    /// Tự động chèn dấu ba chấm `…` ở cuối dòng cuối vừa khung nhìn.
    Ellipsis,
}

/// Chế độ khử răng cưa Subpixel LCD cho màn hình mật độ điểm ảnh thường (1x DPI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SubpixelMode {
    /// Khử răng cưa xám truyền thống (nhanh nhất, 1 draw call GPU duy nhất — mặc định).
    #[default]
    None,
    /// Thứ tự điểm ảnh phụ ngang `R - G - B` (phổ biến trên 95%+ màn hình desktop).
    Rgb,
    /// Thứ tự điểm ảnh phụ ngang `B - G - R`.
    Bgr,
}

/// Kiểu chữ đầy đủ (nhẹ, `Copy`, hỗ trợ builder `const fn` và giữ tương thích trường `size`/`bold`/`rgb`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub bold: bool,
    pub rgb: (u8, u8, u8),
    pub family: FontFamily,
    /// Độ đậm chuẩn CSS `100..=900`. Nếu `Some`, ưu tiên thay cho `bold`.
    pub weight: Option<u16>,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Giãn cách ký tự theo đơn vị `em` (0.0 = mặc định của font).
    pub letter_spacing: f32,
    /// Hệ số chiều cao dòng (vd `1.4`). `None` dùng mặc định gọn (`1.25` cho Center, `1.45` cho Left/Right/Justify).
    pub line_height: Option<f32>,
    pub overflow: TextOverflow,
    pub subpixel: SubpixelMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(14.0, (255, 255, 255))
    }
}

impl TextStyle {
    pub const fn new(size: f32, rgb: (u8, u8, u8)) -> Self {
        Self {
            size,
            bold: false,
            rgb,
            family: FontFamily::SansSerif,
            weight: None,
            italic: false,
            underline: false,
            strikethrough: false,
            letter_spacing: 0.0,
            line_height: None,
            overflow: TextOverflow::Clip,
            subpixel: SubpixelMode::None,
        }
    }

    pub const fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    pub const fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight);
        self
    }

    pub const fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }

    pub const fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    pub const fn underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    pub const fn strikethrough(mut self, strikethrough: bool) -> Self {
        self.strikethrough = strikethrough;
        self
    }

    pub const fn letter_spacing(mut self, em: f32) -> Self {
        self.letter_spacing = em;
        self
    }

    pub const fn line_height(mut self, multiplier: f32) -> Self {
        self.line_height = Some(multiplier);
        self
    }

    pub const fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    pub const fn subpixel(mut self, subpixel: SubpixelMode) -> Self {
        self.subpixel = subpixel;
        self
    }

    #[inline]
    pub const fn effective_weight(self) -> u16 {
        match self.weight {
            Some(w) => {
                if w < 100 {
                    100
                } else if w > 900 {
                    900
                } else {
                    w
                }
            }
            None => {
                if self.bold {
                    600
                } else {
                    400
                }
            }
        }
    }

    fn to_cosmic_attrs(self, metadata: usize) -> Attrs<'static> {
        let mut attrs = Attrs::new()
            .family(self.family.to_cosmic())
            .weight(Weight(self.effective_weight()))
            .style(if self.italic {
                CosmicStyle::Italic
            } else {
                CosmicStyle::Normal
            })
            .metadata(metadata);
        if self.letter_spacing != 0.0 {
            attrs = attrs.letter_spacing(self.letter_spacing);
        }
        attrs
    }
}

/// Một đoạn chữ trong Rich Text (`PaintCx::draw_rich_text`) có kiểu chữ và nền highlight riêng.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub text: Cow<'static, str>,
    pub style: TextStyle,
    pub background: Option<Color>,
}

impl TextRun {
    pub fn new(text: impl Into<Cow<'static, str>>, style: TextStyle) -> Self {
        Self {
            text: text.into(),
            style,
            background: None,
        }
    }

    pub const fn with_bg(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }
}

/// Hình chữ nhật trang trí (nền highlight span, đường gạch chân, gạch ngang) theo tọa độ tương đối (physical px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecorationRect {
    pub rel_x: f32,
    pub rel_y: f32,
    pub width: f32,
    pub height: f32,
    pub color: Color,
}

/// Một glyph đã được định vị sẵn tọa độ tương đối (physical pixels) so với góc trên-trái `rect`.
#[derive(Debug, Clone, Copy)]
pub struct PositionedGlyph {
    pub cache_key: CacheKey,
    pub rel_x: i32,
    pub rel_y: i32,
    pub rgb: (u8, u8, u8),
    pub subpixel: SubpixelMode,
}

/// Kết quả định hình trọn vẹn của 1 đoạn văn (Single-style hoặc Rich Text), lưu trong LRU Cache.
/// Chứa cả dữ liệu vẽ (`backgrounds`, `glyphs`, `decorations`) lẫn hình học chính xác cho
/// `measure_text`, `line_metrics`, `index_for_point`, `caret_rect_for_index` và `selection_rects`.
#[derive(Debug, Clone, Default)]
pub struct ShapedLayout {
    pub backgrounds: Vec<DecorationRect>,
    pub glyphs: Vec<PositionedGlyph>,
    pub decorations: Vec<DecorationRect>,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) default_line_height: f32,
    pub(crate) lines: Vec<VisualLineLayout>,
    pub(crate) clusters: Vec<GlyphCluster>,
    ink_bounds: std::sync::OnceLock<Option<[f32; 4]>>,
}

/// Phân loại nội dung bitmap của 1 glyph đã rasterize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlyphContent {
    /// Mặt nạ alpha đơn kênh (`1 byte / pixel`, tải vào GPU `R8Unorm` GlyphAtlas).
    AlphaMask,
    /// Color Emoji RGBA8 nguyên màu (`4 bytes / pixel`, tải vào GPU `Rgba8Unorm` ImageAtlas).
    ColorRgba,
    /// Mặt nạ độ phủ Subpixel LCD (`[cov_r, cov_g, cov_b, max_cov]`, `4 bytes / pixel`).
    SubpixelRgb,
}

/// Bitmap của 1 glyph dùng chung cho CPU blend và GPU Atlas upload.
#[derive(Debug, Clone)]
pub struct GlyphBitmap {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub content: GlyphContent,
    /// `width * height` bytes nếu `AlphaMask`; `width * height * 4` bytes nếu `ColorRgba` / `SubpixelRgb`.
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunKeyMeta {
    text: String,
    size_tenths: u32,
    weight: u16,
    rgb: (u8, u8, u8),
    family: FontFamily,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    letter_spacing_thousandths: i32,
    line_height_hundredths: u32,
    subpixel: SubpixelMode,
    background: Option<Color>,
}

impl RunKeyMeta {
    pub(crate) fn from_parts(text: &str, style: TextStyle, background: Option<Color>) -> Self {
        Self {
            text: text.to_string(),
            size_tenths: (style.size * 10.0).round().max(1.0) as u32,
            weight: style.effective_weight(),
            rgb: style.rgb,
            family: style.family,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
            letter_spacing_thousandths: (style.letter_spacing * 1000.0).round() as i32,
            line_height_hundredths: style
                .line_height
                .map_or(0, |lh| (lh * 100.0).round().max(1.0) as u32),
            subpixel: style.subpixel,
            background,
        }
    }

    pub(crate) fn matches_run(
        &self,
        text: &str,
        style: TextStyle,
        background: Option<Color>,
    ) -> bool {
        self.size_tenths == (style.size * 10.0).round().max(1.0) as u32
            && self.weight == style.effective_weight()
            && self.rgb == style.rgb
            && self.family == style.family
            && self.italic == style.italic
            && self.underline == style.underline
            && self.strikethrough == style.strikethrough
            && self.letter_spacing_thousandths == (style.letter_spacing * 1000.0).round() as i32
            && self.line_height_hundredths
                == style
                    .line_height
                    .map_or(0, |lh| (lh * 100.0).round().max(1.0) as u32)
            && self.subpixel == style.subpixel
            && self.background == background
            && self.text == text
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LayoutKeyMeta {
    width_px: u32,
    height_px: u32,
    align: TextAlign,
    overflow: TextOverflow,
    scale_hundredths: u32,
}

struct LayoutEntry {
    runs: Vec<RunKeyMeta>,
    meta: LayoutKeyMeta,
    last_used: u64,
    layout: ShapedLayout,
}

pub(crate) fn mix_fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

pub(crate) fn hash_style_into(h: &mut u64, style: TextStyle, bg: Option<Color>) {
    let size_tenths = (style.size * 10.0).round().max(1.0) as u32;
    mix_fnv(h, &size_tenths.to_le_bytes());
    mix_fnv(h, &style.effective_weight().to_le_bytes());
    mix_fnv(h, &[style.rgb.0, style.rgb.1, style.rgb.2]);
    style.family.hash_into(&mut |b| mix_fnv(h, b));
    let flags = (style.italic as u8)
        | ((style.underline as u8) << 1)
        | ((style.strikethrough as u8) << 2)
        | ((match style.subpixel {
            SubpixelMode::None => 0,
            SubpixelMode::Rgb => 1,
            SubpixelMode::Bgr => 2,
        }) << 3);
    mix_fnv(h, &[flags]);
    let ls = (style.letter_spacing * 1000.0).round() as i32;
    mix_fnv(h, &ls.to_le_bytes());
    let lh = style
        .line_height
        .map_or(0u32, |v| (v * 100.0).round().max(1.0) as u32);
    mix_fnv(h, &lh.to_le_bytes());
    match bg {
        Some(c) => mix_fnv(h, &[1, c.r, c.g, c.b, c.a]),
        None => mix_fnv(h, &[0]),
    }
}

fn hash_layout_meta(h: &mut u64, meta: LayoutKeyMeta) {
    mix_fnv(h, &meta.width_px.to_le_bytes());
    mix_fnv(h, &meta.height_px.to_le_bytes());
    mix_fnv(
        h,
        &[match meta.align {
            TextAlign::Left => 0,
            TextAlign::Center => 1,
            TextAlign::Right => 2,
            TextAlign::Justify => 3,
        }],
    );
    mix_fnv(
        h,
        &[match meta.overflow {
            TextOverflow::Clip => 0,
            TextOverflow::Ellipsis => 1,
        }],
    );
    mix_fnv(h, &meta.scale_hundredths.to_le_bytes());
}

fn hash_single_key(text: &str, style: TextStyle, meta: LayoutKeyMeta) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    mix_fnv(&mut h, &[1]); // 1 run
    mix_fnv(&mut h, text.as_bytes());
    hash_style_into(&mut h, style, None);
    hash_layout_meta(&mut h, meta);
    h
}

fn hash_rich_key(runs: &[TextRun], meta: LayoutKeyMeta) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    mix_fnv(&mut h, &(runs.len() as u32).to_le_bytes());
    for run in runs {
        mix_fnv(&mut h, run.text.as_bytes());
        mix_fnv(&mut h, &[0xFF]);
        hash_style_into(&mut h, run.style, run.background);
    }
    hash_layout_meta(&mut h, meta);
    h
}

/// Bộ nhớ đệm LRU có trần cứng, tách riêng khỏi `FontSystem`/`SwashCache` để
/// Rust borrow checker cho phép đọc `&ShapedLayout` **zero-copy** trong lúc rasterize!
struct LayoutLruCache {
    buckets: HashMap<u64, Vec<LayoutEntry>>,
    len: usize,
    max_entries: usize,
    tick: u64,
    evictions: u64,
}

impl LayoutLruCache {
    fn new(max_entries: usize) -> Self {
        let cap = max_entries.max(1);
        Self {
            buckets: HashMap::with_capacity(cap.min(256)),
            len: 0,
            max_entries: cap,
            tick: 0,
            evictions: 0,
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    /// Tìm kiếm single-style không cấp phát bộ nhớ; trả về `(hash, index_trong_bucket)` nếu cache hit.
    fn lookup_single(
        &mut self,
        text: &str,
        style: TextStyle,
        meta: LayoutKeyMeta,
    ) -> Option<(u64, usize)> {
        let hash = hash_single_key(text, style, meta);
        let tick = self.next_tick();
        if let Some(bucket) = self.buckets.get_mut(&hash)
            && let Some((idx, entry)) = bucket.iter_mut().enumerate().find(|(_, e)| {
                e.meta == meta && e.runs.len() == 1 && e.runs[0].matches_run(text, style, None)
            })
        {
            entry.last_used = tick;
            return Some((hash, idx));
        }
        None
    }

    /// Tìm kiếm rich-text không cấp phát bộ nhớ trên 100% cache hit.
    fn lookup_rich(&mut self, runs: &[TextRun], meta: LayoutKeyMeta) -> Option<(u64, usize)> {
        let hash = hash_rich_key(runs, meta);
        let tick = self.next_tick();
        if let Some(bucket) = self.buckets.get_mut(&hash)
            && let Some((idx, entry)) = bucket.iter_mut().enumerate().find(|(_, e)| {
                e.meta == meta
                    && e.runs.len() == runs.len()
                    && e.runs
                        .iter()
                        .zip(runs)
                        .all(|(k, r)| k.matches_run(&r.text, r.style, r.background))
            })
        {
            entry.last_used = tick;
            return Some((hash, idx));
        }
        None
    }

    fn insert(
        &mut self,
        hash: u64,
        runs: Vec<RunKeyMeta>,
        meta: LayoutKeyMeta,
        layout: ShapedLayout,
    ) -> (u64, usize) {
        if self.len >= self.max_entries {
            self.evict_coldest_quarter();
        }
        let tick = self.next_tick();
        let bucket = self.buckets.entry(hash).or_default();
        let idx = bucket.len();
        bucket.push(LayoutEntry {
            runs,
            meta,
            last_used: tick,
            layout,
        });
        self.len += 1;
        (hash, idx)
    }

    /// Loại bỏ ~25% mục ít được truy cập nhất (tối thiểu 1 mục) để giữ nguyên các nhãn nóng.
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

    #[inline]
    fn get_layout(&self, hash: u64, idx: usize) -> &ShapedLayout {
        &self.buckets[&hash][idx].layout
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FastFontKey {
    family: FontFamily,
    weight: u16,
    italic: bool,
    px_size_tenths: u32,
    line_height_tenths: u32,
}

const MAX_FAST_GLYPH_PARTS: usize = 4;

#[derive(Debug, Clone, Copy)]
struct FastGlyphPart {
    cache_key: CacheKey,
    x_offset: i32,
    y_offset: i32,
}

#[derive(Debug, Clone, Copy)]
struct FastGlyphMetric {
    /// 0 phần cho khoảng trắng, 1 phần cho ASCII/Latin dựng sẵn, 2–4 phần cho chữ có dấu
    /// ghép động (vd tiếng Việt `'ế'`/`'ệ'` trên macOS Menlo/SF Mono).
    parts: [Option<FastGlyphPart>; MAX_FAST_GLYPH_PARTS],
    part_count: u8,
    advance: f32,
}

#[derive(Debug, Clone, Copy)]
enum FastGlyphProbe {
    Supported(FastGlyphMetric),
    Complex,
}

struct FastFontEntry {
    baseline: f32,
    ascii: [Option<FastGlyphProbe>; 96],
    latin_extra: HashMap<char, FastGlyphProbe>,
}

impl FastFontEntry {
    fn new(default_baseline: f32) -> Self {
        Self {
            baseline: default_baseline,
            ascii: [None; 96],
            latin_extra: HashMap::new(),
        }
    }
}

/// Bảng cache glyph O(1) cho chuỗi ASCII & tiếng Việt/Latin dựng sẵn (không ligature/BiDi):
/// giúp định hình 1 dòng mới trong ~1–3 µs thay vì gọi HarfBuzz + `Buffer::new` (~67 µs).
#[derive(Default)]
struct FastGlyphTable {
    entries: HashMap<FastFontKey, FastFontEntry>,
    fast_path_hits: u64,
}

impl FastGlyphTable {
    fn clear(&mut self) {
        self.entries.clear();
    }
}

#[inline]
fn is_fast_glyph_char(ch: char) -> bool {
    let cp = ch as u32;
    (0x20..=0x7E).contains(&cp)
        || (0x00A0..=0x024F).contains(&cp)
        || (0x1E00..=0x1EFF).contains(&cp)
        || matches!(ch, '·' | '–' | '—' | '…' | '‘' | '’' | '“' | '”')
}

fn ensure_scratch_buffer<'a>(
    scratch_buffer: &'a mut Option<Buffer>,
    font_system: &mut FontSystem,
    metrics: Metrics,
) -> &'a mut Buffer {
    match scratch_buffer {
        Some(buf) => {
            buf.set_metrics(metrics);
            buf
        }
        None => scratch_buffer.insert(Buffer::new(font_system, metrics)),
    }
}

fn probe_fast_glyph(
    font_system: &mut FontSystem,
    scratch_buffer: &mut Option<Buffer>,
    style: TextStyle,
    ch: char,
    px_size: f32,
    line_height: f32,
) -> (FastGlyphProbe, Option<f32>) {
    let metrics = Metrics::new(px_size, line_height);
    let attrs = style.to_cosmic_attrs(0);
    let buffer = ensure_scratch_buffer(scratch_buffer, font_system, metrics);
    buffer.set_wrap(Wrap::None);
    buffer.set_size(None, None);
    buffer.set_ellipsize(Ellipsize::None);

    if ch == ' ' {
        buffer.set_text("a a", &attrs, Shaping::Advanced, Some(CosmicAlign::Left));
        buffer.shape_until_scroll(font_system, false);
        let (w_spaced, baseline) = buffer
            .layout_runs()
            .next()
            .map(|r| (r.line_w, Some(r.line_y)))
            .unwrap_or((0.0, None));

        buffer.set_text("aa", &attrs, Shaping::Advanced, Some(CosmicAlign::Left));
        buffer.shape_until_scroll(font_system, false);
        let w_joined = buffer.layout_runs().next().map_or(0.0, |r| r.line_w);
        let advance = (w_spaced - w_joined).max(px_size * 0.25);
        return (
            FastGlyphProbe::Supported(FastGlyphMetric {
                parts: [None; MAX_FAST_GLYPH_PARTS],
                part_count: 0,
                advance,
            }),
            baseline,
        );
    }

    let mut utf8 = [0u8; 4];
    let s = ch.encode_utf8(&mut utf8);
    buffer.set_text(s, &attrs, Shaping::Advanced, Some(CosmicAlign::Left));
    buffer.shape_until_scroll(font_system, false);

    let Some(run) = buffer.layout_runs().next() else {
        return (FastGlyphProbe::Complex, None);
    };
    if run.rtl || run.glyphs.is_empty() || run.glyphs.len() > MAX_FAST_GLYPH_PARTS {
        return (FastGlyphProbe::Complex, Some(run.line_y));
    }
    let advance = if run.line_w > 0.0 {
        run.line_w
    } else {
        run.glyphs.iter().map(|g| g.w).sum()
    };
    if advance <= 0.0 || run.glyphs.iter().any(|g| g.level.is_rtl()) {
        return (FastGlyphProbe::Complex, Some(run.line_y));
    }
    let mut parts = [None; MAX_FAST_GLYPH_PARTS];
    for (idx, g) in run.glyphs.iter().enumerate() {
        let phys = g.physical((0.0, 0.0), 1.0);
        parts[idx] = Some(FastGlyphPart {
            cache_key: phys.cache_key,
            x_offset: phys.x,
            y_offset: phys.y,
        });
    }
    (
        FastGlyphProbe::Supported(FastGlyphMetric {
            parts,
            part_count: run.glyphs.len() as u8,
            advance,
        }),
        Some(run.line_y),
    )
}

pub struct TextEngine {
    /// Khởi tạo lười (Lazy): chỉ quét font hệ thống khi lần đầu có chữ cần định hình.
    font_system: Option<FontSystem>,
    swash_cache: SwashCache,
    layout_cache: LayoutLruCache,
    /// Per-Line Shaped Layout Cache (tương đương `LineLayoutCache` của GPUI):
    /// sửa 1 dòng trong tài liệu trăm dòng chỉ shape lại đúng 1 dòng thay đổi!
    line_cache: LineLayoutCache,
    /// Bảng cache glyph O(1) cho chuỗi ASCII / Latin đơn dòng (không gọi lại HarfBuzz).
    fast_glyphs: FastGlyphTable,
    /// `cosmic_text::Buffer` tái sử dụng giữa các lần shape cold line (tránh `Buffer::new` mỗi dòng).
    scratch_buffer: Option<Buffer>,
    /// Cache mặt nạ Subpixel LCD đã lọc 5-tap để CPU & GPU tái sử dụng không tính lại mỗi frame.
    subpixel_cache: HashMap<(CacheKey, SubpixelMode), Option<GlyphBitmap>>,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    pub fn new() -> Self {
        Self::with_cache_limits(DEFAULT_MAX_CACHED_LAYOUTS, DEFAULT_MAX_CACHED_LINES)
    }

    /// Tạo `TextEngine` với trần kích thước LRU cache tùy chỉnh (hữu ích cho Peak RAM & test).
    pub fn with_max_layouts(max_layouts: usize) -> Self {
        Self::with_cache_limits(max_layouts, DEFAULT_MAX_CACHED_LINES)
    }

    /// Tạo `TextEngine` với trần riêng cho cả Document LRU Cache và Per-Line LRU Cache.
    pub fn with_cache_limits(max_layouts: usize, max_lines: usize) -> Self {
        Self {
            font_system: None,
            swash_cache: SwashCache::new(),
            layout_cache: LayoutLruCache::new(max_layouts),
            line_cache: LineLayoutCache::new(max_lines),
            fast_glyphs: FastGlyphTable::default(),
            scratch_buffer: None,
            subpixel_cache: HashMap::new(),
        }
    }

    /// Khởi tạo `TextEngine` với cơ sở dữ liệu font rỗng (bỏ qua hoàn toàn bước quét font OS ~40 ms).
    /// Gọi [`Self::load_font_data`] để nạp trực tiếp font nhúng vào ứng dụng.
    pub fn with_empty_font_db() -> Self {
        let mut engine = Self::new();
        engine.font_system = Some(FontSystem::new_with_locale_and_db(
            "en-US".to_string(),
            fontdb::Database::new(),
        ));
        engine
    }

    /// Khởi tạo `TextEngine` trực tiếp từ các slice byte TTF/OTF nhúng (0 ms quét font hệ thống!).
    /// Tự động gắn họ font mặc định (`SansSerif` / `Monospace` / `Serif`) từ các face vừa nạp.
    pub fn with_font_bytes(fonts: &[&[u8]]) -> Self {
        let mut db = fontdb::Database::new();
        for &bytes in fonts {
            db.load_font_data(bytes.to_vec());
        }
        let mut first_family: Option<String> = None;
        let mut mono_family: Option<String> = None;
        for face in db.faces() {
            if let Some((name, _)) = face.families.first() {
                if first_family.is_none() {
                    first_family = Some(name.clone());
                }
                if face.monospaced && mono_family.is_none() {
                    mono_family = Some(name.clone());
                }
            }
        }
        if let Some(ref fam) = first_family {
            db.set_sans_serif_family(fam.clone());
            db.set_serif_family(fam.clone());
            db.set_monospace_family(mono_family.unwrap_or_else(|| fam.clone()));
        }

        let mut engine = Self::new();
        engine.font_system = Some(FontSystem::new_with_locale_and_db("en-US".to_string(), db));
        engine
    }

    /// Nạp thêm một tệp font TTF/OTF vào `FontSystem` hiện có và tự động xóa cache glyph cũ.
    pub fn load_font_data(&mut self, data: Vec<u8>) {
        let fs = self.font_system.get_or_insert_with(FontSystem::new);
        let was_empty = fs.db().faces().next().is_none();
        fs.db_mut().load_font_data(data);
        let first_fam = if was_empty {
            fs.db()
                .faces()
                .next()
                .and_then(|f| f.families.first())
                .map(|(name, _)| name.clone())
        } else {
            None
        };
        if let Some(fam) = first_fam {
            let db = fs.db_mut();
            db.set_sans_serif_family(fam.clone());
            db.set_serif_family(fam.clone());
            db.set_monospace_family(fam);
        }
        self.fast_glyphs.clear();
        self.layout_cache = LayoutLruCache::new(self.layout_cache.max_entries);
        self.line_cache = LineLayoutCache::new(self.line_cache.max_entries());
        self.subpixel_cache.clear();
    }

    /// Tổng số dòng cold được định hình qua đường cao tốc `FastGlyphTable` (không gọi HarfBuzz).
    pub fn fast_path_hits(&self) -> u64 {
        self.fast_glyphs.fast_path_hits
    }

    /// Cho biết `FontSystem` đã được nạp font hệ thống hay chưa (kiểm chứng lazy init).
    pub fn is_font_system_loaded(&self) -> bool {
        self.font_system.is_some()
    }

    /// Số lượng mục đang nằm trong LRU cache định hình chữ (cấp đoạn văn).
    pub fn cached_layouts(&self) -> usize {
        self.layout_cache.len
    }

    /// Trần tối đa số mục được phép lưu trong LRU cache (cấp đoạn văn).
    pub fn max_layouts(&self) -> usize {
        self.layout_cache.max_entries
    }

    /// Tổng số mục cũ đã bị đẩy ra khỏi LRU cache (cấp đoạn văn).
    pub fn evictions(&self) -> u64 {
        self.layout_cache.evictions
    }

    /// Số lượng dòng logic đang được cache trong Per-Line Layout Cache.
    pub fn cached_lines(&self) -> usize {
        self.line_cache.len()
    }

    /// Trần tối đa số dòng trong Per-Line Layout Cache.
    pub fn max_lines(&self) -> usize {
        self.line_cache.max_entries()
    }

    /// Tổng số lần trúng cache theo dòng (không cần gọi lại HarfBuzz).
    pub fn line_cache_hits(&self) -> u64 {
        self.line_cache.hits()
    }

    /// Tổng số lần trượt cache theo dòng (gọi HarfBuzz shape đúng 1 dòng đó).
    pub fn line_cache_misses(&self) -> u64 {
        self.line_cache.misses()
    }

    /// Tổng số dòng cũ đã bị đẩy ra khỏi Per-Line Layout Cache.
    pub fn line_evictions(&self) -> u64 {
        self.line_cache.evictions()
    }

    #[inline]
    fn snapped_physical_box(rect: Rect, scale: f32) -> (f32, f32) {
        let x0 = (rect.x as f32 * scale).round();
        let x1 = ((rect.x + rect.width) as f32 * scale).round();
        let y0 = (rect.y as f32 * scale).round();
        let y1 = ((rect.y + rect.height) as f32 * scale).round();
        ((x1 - x0).max(1.0), (y1 - y0).max(1.0))
    }

    fn ensure_single_layout(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        scale: f32,
    ) -> (u64, usize) {
        let (max_w, max_h) = Self::snapped_physical_box(rect, scale);
        let meta = LayoutKeyMeta {
            width_px: max_w as u32,
            height_px: max_h as u32,
            align,
            overflow: style.overflow,
            scale_hundredths: (scale * 100.0).round().max(1.0) as u32,
        };

        if let Some(loc) = self.layout_cache.lookup_single(text, style, meta) {
            return loc;
        }
        let font_system = self.font_system.get_or_insert_with(FontSystem::new);
        let layout = shape_runs_cached(
            font_system,
            &mut self.line_cache,
            &mut self.fast_glyphs,
            &mut self.scratch_buffer,
            &[(text, style, None)],
            align,
            style.overflow,
            Some(max_w),
            Some(max_h),
            scale,
        );
        let hash = hash_single_key(text, style, meta);
        let key_runs = vec![RunKeyMeta::from_parts(text, style, None)];
        self.layout_cache.insert(hash, key_runs, meta, layout)
    }

    fn ensure_rich_layout(
        &mut self,
        rect: Rect,
        runs: &[TextRun],
        align: TextAlign,
        overflow: TextOverflow,
        scale: f32,
    ) -> (u64, usize) {
        let (max_w, max_h) = Self::snapped_physical_box(rect, scale);
        let meta = LayoutKeyMeta {
            width_px: max_w as u32,
            height_px: max_h as u32,
            align,
            overflow,
            scale_hundredths: (scale * 100.0).round().max(1.0) as u32,
        };

        if let Some(loc) = self.layout_cache.lookup_rich(runs, meta) {
            return loc;
        }
        let slices: Vec<(&str, TextStyle, Option<Color>)> = runs
            .iter()
            .map(|r| (r.text.as_ref(), r.style, r.background))
            .collect();
        let font_system = self.font_system.get_or_insert_with(FontSystem::new);
        let layout = shape_runs_cached(
            font_system,
            &mut self.line_cache,
            &mut self.fast_glyphs,
            &mut self.scratch_buffer,
            &slices,
            align,
            overflow,
            Some(max_w),
            Some(max_h),
            scale,
        );
        let hash = hash_rich_key(runs, meta);
        let key_runs = runs
            .iter()
            .map(|r| RunKeyMeta::from_parts(&r.text, r.style, r.background))
            .collect();
        self.layout_cache.insert(hash, key_runs, meta, layout)
    }

    /// Đo kích thước nội tại của văn bản (logical pixels) — dùng trực tiếp cho `taffy` layout.
    /// Truyền `max_width = None` để đo chiều rộng tự nhiên không xuống dòng; truyền `Some(w)` để đo có wrap.
    /// Mọi dòng đã đo đều được lưu vào Per-Line Cache để khung hình vẽ ngay sau đó hit 100% cache!
    pub fn measure_text(
        &mut self,
        text: &str,
        style: TextStyle,
        max_width: Option<f32>,
        scale: f32,
    ) -> TextMetrics {
        self.measure_text_aligned(text, style, TextAlign::Left, max_width, scale)
    }

    /// Đo kích thước nội tại của văn bản kèm `TextAlign` khớp lúc vẽ để đạt **100% Per-Line Cache Hit**
    /// (không cần định hình lại HarfBuzz cho các cột căn phải / căn giữa khi vẽ bảng).
    pub fn measure_text_aligned(
        &mut self,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        max_width: Option<f32>,
        scale: f32,
    ) -> TextMetrics {
        let scale = scale.max(0.01);
        let max_w_px = max_width.map(|w| (w * scale).round().max(1.0));
        let font_system = self.font_system.get_or_insert_with(FontSystem::new);
        let layout = shape_runs_cached(
            font_system,
            &mut self.line_cache,
            &mut self.fast_glyphs,
            &mut self.scratch_buffer,
            &[(text, style, None)],
            align,
            TextOverflow::Clip,
            max_w_px,
            None,
            scale,
        );
        layout.text_metrics(scale)
    }

    /// Đo kích thước nội tại của Rich Text (`&[TextRun]`) theo đơn vị **logical pixels**.
    pub fn measure_rich_text(
        &mut self,
        runs: &[TextRun],
        overflow: TextOverflow,
        max_width: Option<f32>,
        scale: f32,
    ) -> TextMetrics {
        if runs.is_empty() {
            return TextMetrics::default();
        }
        let scale = scale.max(0.01);
        let max_w_px = max_width.map(|w| (w * scale).max(1.0));
        let slices: Vec<(&str, TextStyle, Option<Color>)> = runs
            .iter()
            .map(|r| (r.text.as_ref(), r.style, r.background))
            .collect();
        let font_system = self.font_system.get_or_insert_with(FontSystem::new);
        let layout = shape_runs_cached(
            font_system,
            &mut self.line_cache,
            &mut self.fast_glyphs,
            &mut self.scratch_buffer,
            &slices,
            TextAlign::Left,
            overflow,
            max_w_px,
            None,
            scale,
        );
        layout.text_metrics(scale)
    }

    /// Lấy danh sách thông số từng dòng trực quan (`LineMetrics`, logical px) cho văn bản đơn kiểu.
    pub fn line_metrics(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        scale: f32,
    ) -> Vec<LineMetrics> {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        self.layout_cache.get_layout(hash, idx).line_metrics(scale)
    }

    /// Lấy danh sách thông số từng dòng trực quan (`LineMetrics`, logical px) cho Rich Text.
    pub fn rich_line_metrics(
        &mut self,
        rect: Rect,
        runs: &[TextRun],
        align: TextAlign,
        overflow: TextOverflow,
        scale: f32,
    ) -> Vec<LineMetrics> {
        if runs.is_empty() {
            return Vec::new();
        }
        let (hash, idx) = self.ensure_rich_layout(rect, runs, align, overflow, scale);
        self.layout_cache.get_layout(hash, idx).line_metrics(scale)
    }

    /// **Hit-Testing**: chuyển tọa độ chuột logical `point` trong khung `rect` thành chỉ số byte UTF-8
    /// chính xác từng cụm glyph & BiDi (LTR/RTL).
    #[allow(clippy::too_many_arguments)]
    pub fn index_for_point(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        point: Point,
        scale: f32,
    ) -> usize {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        self.layout_cache
            .get_layout(hash, idx)
            .index_for_point(rect, point, scale)
    }

    /// **Hit-Testing** cho Rich Text (`&[TextRun]`): trả về chỉ số byte UTF-8 trong chuỗi ghép của toàn bộ các run.
    #[allow(clippy::too_many_arguments)]
    pub fn index_for_rich_point(
        &mut self,
        rect: Rect,
        runs: &[TextRun],
        align: TextAlign,
        overflow: TextOverflow,
        point: Point,
        scale: f32,
    ) -> usize {
        if runs.is_empty() {
            return 0;
        }
        let (hash, idx) = self.ensure_rich_layout(rect, runs, align, overflow, scale);
        self.layout_cache
            .get_layout(hash, idx)
            .index_for_point(rect, point, scale)
    }

    /// Tính hình chữ nhật con trỏ văn bản (`Rect` logical px) tại chỉ số byte UTF-8 `byte_idx`.
    #[allow(clippy::too_many_arguments)]
    pub fn caret_rect_for_index(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        byte_idx: usize,
        scale: f32,
    ) -> Rect {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        self.layout_cache
            .get_layout(hash, idx)
            .caret_rect_for_index(text, rect, byte_idx, align, scale)
    }

    /// Tính danh sách các hình chữ nhật bôi đen đa dòng (`Vec<Rect>` logical px) cho `range`.
    #[allow(clippy::too_many_arguments)]
    pub fn selection_rects(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        range: Range<usize>,
        scale: f32,
    ) -> Vec<Rect> {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        self.layout_cache
            .get_layout(hash, idx)
            .selection_rects(text, rect, range, align, scale)
    }

    /// Lấy danh sách glyph đã định vị từ LRU cache (0 cấp phát bộ nhớ khi cache hit!).
    pub fn layout_glyphs(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        scale: f32,
    ) -> &[PositionedGlyph] {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        &self.layout_cache.get_layout(hash, idx).glyphs
    }

    /// Lấy trọn vẹn `ShapedLayout` (backgrounds + glyphs + decorations) cho văn bản 1 kiểu chữ.
    pub fn layout_single(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        scale: f32,
    ) -> &ShapedLayout {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        self.layout_cache.get_layout(hash, idx)
    }

    /// Lấy trọn vẹn `ShapedLayout` (backgrounds + glyphs + decorations) cho Rich Text nhiều `TextRun`.
    pub fn layout_rich(
        &mut self,
        rect: Rect,
        runs: &[TextRun],
        align: TextAlign,
        overflow: TextOverflow,
        scale: f32,
    ) -> &ShapedLayout {
        let (hash, idx) = self.ensure_rich_layout(rect, runs, align, overflow, scale);
        self.layout_cache.get_layout(hash, idx)
    }

    /// Physical bounds of the painted glyphs and decorations. A layout's
    /// logical box can be shorter than the text that is actually painted.
    pub(crate) fn command_ink_bounds(
        &mut self,
        cmd: &crate::DrawCmd,
        scale: f32,
    ) -> Option<[f32; 4]> {
        let (rect, (hash, index)) = match cmd {
            crate::DrawCmd::DrawText {
                rect,
                text,
                style,
                align,
            } if rect.width > 0.0 && rect.height > 0.0 && !text.is_empty() => (
                *rect,
                self.ensure_single_layout(*rect, text, *style, *align, scale),
            ),
            crate::DrawCmd::DrawRichText {
                rect,
                runs,
                align,
                overflow,
            } if rect.width > 0.0 && rect.height > 0.0 && !runs.is_empty() => (
                *rect,
                self.ensure_rich_layout(*rect, runs, *align, *overflow, scale),
            ),
            _ => return None,
        };
        let layout = self.layout_cache.get_layout(hash, index);
        let bounds = (*layout.ink_bounds.get_or_init(|| {
            let mut bounds: Option<[f32; 4]> = None;
            let mut include = |x: f32, y: f32, w: f32, h: f32| {
                let ink = [x, y, x + w, y + h];
                bounds = Some(match bounds {
                    Some([x0, y0, x1, y1]) => [
                        x0.min(ink[0]),
                        y0.min(ink[1]),
                        x1.max(ink[2]),
                        y1.max(ink[3]),
                    ],
                    None => ink,
                });
            };
            for rect in layout.backgrounds.iter().chain(&layout.decorations) {
                include(rect.rel_x, rect.rel_y, rect.width, rect.height);
            }
            let font_system = self.font_system.get_or_insert_with(FontSystem::new);
            for glyph in &layout.glyphs {
                let Some(image) = self
                    .swash_cache
                    .get_image(font_system, glyph.cache_key)
                    .as_ref()
                else {
                    continue;
                };
                let mut placement = image.placement;
                if placement.width == 0 || placement.height == 0 {
                    continue;
                }
                if glyph.subpixel != SubpixelMode::None && image.content == SwashContent::Mask {
                    let mut key = glyph.cache_key;
                    key.x_bin = SubpixelBin::Zero;
                    if let Some(center) = self.swash_cache.get_image(font_system, key).as_ref() {
                        placement = center.placement;
                    }
                    // Same one-pixel expansion as rasterize_subpixel_lcd.
                    placement.left -= 1;
                    placement.width += 2;
                }
                include(
                    (glyph.rel_x + placement.left) as f32,
                    (glyph.rel_y - placement.top) as f32,
                    placement.width as f32,
                    placement.height as f32,
                );
            }
            bounds
        }))?;
        let x = (rect.x as f32 * scale).round();
        let y = (rect.y as f32 * scale).round();
        Some([bounds[0] + x, bounds[1] + y, bounds[2] + x, bounds[3] + y])
    }

    /// Trích xuất bitmap của 1 glyph theo chế độ khử răng cưa chuẩn (`SubpixelMode::None`).
    /// Tự động giữ nguyên màu RGBA8 nếu glyph là Color Emoji (`GlyphContent::ColorRgba`).
    pub fn rasterize_glyph(&mut self, cache_key: CacheKey) -> Option<GlyphBitmap> {
        self.rasterize_glyph_with_mode(cache_key, SubpixelMode::None)
    }

    /// Trích xuất bitmap của 1 glyph kèm hỗ trợ **Color Emoji RGBA8** và **Subpixel LCD AA (`Rgb` / `Bgr`)**.
    pub fn rasterize_glyph_with_mode(
        &mut self,
        cache_key: CacheKey,
        subpixel: SubpixelMode,
    ) -> Option<GlyphBitmap> {
        if subpixel != SubpixelMode::None {
            if let Some(cached) = self.subpixel_cache.get(&(cache_key, subpixel)) {
                return cached.clone();
            }
            if self.subpixel_cache.len() >= MAX_SUBPIXEL_CACHE_ENTRIES {
                self.subpixel_cache.clear();
            }
            let computed = self.rasterize_subpixel_lcd(cache_key, subpixel);
            self.subpixel_cache
                .insert((cache_key, subpixel), computed.clone());
            return computed;
        }

        let font_system = self.font_system.get_or_insert_with(FontSystem::new);
        let image = self
            .swash_cache
            .get_image(font_system, cache_key)
            .as_ref()?;
        let w = image.placement.width;
        let h = image.placement.height;
        if w == 0 || h == 0 {
            return None;
        }
        match image.content {
            SwashContent::Mask => Some(GlyphBitmap {
                width: w,
                height: h,
                left: image.placement.left,
                top: image.placement.top,
                content: GlyphContent::AlphaMask,
                data: image.data.clone(),
            }),
            SwashContent::Color => Some(GlyphBitmap {
                width: w,
                height: h,
                left: image.placement.left,
                top: image.placement.top,
                content: GlyphContent::ColorRgba,
                data: image.data.clone(),
            }),
            SwashContent::SubpixelMask => Some(GlyphBitmap {
                width: w,
                height: h,
                left: image.placement.left,
                top: image.placement.top,
                content: GlyphContent::SubpixelRgb,
                data: image.data.clone(),
            }),
        }
    }

    /// Sinh mặt nạ độ phủ **Subpixel LCD (`[cov_r, cov_g, cov_b, max_cov]`)** bằng lấy mẫu lệch pha
    /// 3 subpixel ngang từ `SwashCache` + bộ lọc chống viền màu FreeType 5-tap `[1, 4, 6, 4, 1] / 16`
    /// + đường cong gamma bảo toàn độ đậm thân chữ!
    fn rasterize_subpixel_lcd(
        &mut self,
        cache_key: CacheKey,
        subpixel: SubpixelMode,
    ) -> Option<GlyphBitmap> {
        let font_system = self.font_system.get_or_insert_with(FontSystem::new);

        let base_img = self
            .swash_cache
            .get_image(font_system, cache_key)
            .as_ref()?
            .clone();
        let bw = base_img.placement.width;
        let bh = base_img.placement.height;
        if bw == 0 || bh == 0 {
            return None;
        }
        // Color Emoji luôn giữ nguyên RGBA8, không lọc subpixel.
        if base_img.content == SwashContent::Color {
            return Some(GlyphBitmap {
                width: bw,
                height: bh,
                left: base_img.placement.left,
                top: base_img.placement.top,
                content: GlyphContent::ColorRgba,
                data: base_img.data,
            });
        }
        if base_img.content == SwashContent::SubpixelMask {
            return Some(GlyphBitmap {
                width: bw,
                height: bh,
                left: base_img.placement.left,
                top: base_img.placement.top,
                content: GlyphContent::SubpixelRgb,
                data: base_img.data,
            });
        }

        // Lấy mẫu lệch pha ngang +0.25px (tương ứng subpixel trái -1/3) & +0.75px (subpixel phải +1/3).
        let mut key_left = cache_key;
        key_left.x_bin = SubpixelBin::One;
        let mut key_mid = cache_key;
        key_mid.x_bin = SubpixelBin::Zero;
        let mut key_right = cache_key;
        key_right.x_bin = SubpixelBin::Three;

        let img_l = self
            .swash_cache
            .get_image(font_system, key_left)
            .clone()
            .unwrap_or_else(|| base_img.clone());
        let img_m = self
            .swash_cache
            .get_image(font_system, key_mid)
            .clone()
            .unwrap_or(base_img);
        let img_r = self
            .swash_cache
            .get_image(font_system, key_right)
            .clone()
            .unwrap_or_else(|| img_m.clone());

        // Căn lưới chung mở rộng 1px trái/phải để bộ lọc 5-tap không cắt cụt viền chữ.
        let out_left = img_m.placement.left - 1;
        let out_top = img_m.placement.top;
        let out_w = img_m.placement.width + 2;
        let out_h = img_m.placement.height;

        let sample_alpha = |img: &cosmic_text::SwashImage, gx: i32, gy: i32| -> u8 {
            let ix = gx - img.placement.left;
            let iy = gy - (out_top - img.placement.top);
            if ix < 0 || iy < 0 {
                return 0;
            }
            let (ix, iy) = (ix as u32, iy as u32);
            if ix >= img.placement.width || iy >= img.placement.height {
                return 0;
            }
            match img.content {
                SwashContent::Mask => img.data[(iy * img.placement.width + ix) as usize],
                SwashContent::Color | SwashContent::SubpixelMask => {
                    img.data[((iy * img.placement.width + ix) * 4 + 3) as usize]
                }
            }
        };

        let sub_w = (out_w as usize) * 3;
        let mut raw_row = vec![0u16; sub_w];
        let mut out_rgba = vec![0u8; (out_w as usize) * (out_h as usize) * 4];

        for y in 0..out_h {
            let gy = y as i32;
            for x in 0..out_w {
                let gx = out_left + x as i32;
                let base_i = (x as usize) * 3;
                raw_row[base_i] = sample_alpha(&img_l, gx, gy) as u16;
                raw_row[base_i + 1] = sample_alpha(&img_m, gx, gy) as u16;
                // Dịch phải +0.75px tương đương dịch trái -0.25px ở cột kế tiếp (gx + 1).
                raw_row[base_i + 2] = sample_alpha(&img_r, gx + 1, gy) as u16;
            }

            let row_off = (y as usize) * (out_w as usize) * 4;
            for x in 0..(out_w as usize) {
                let mut rgb = [0u8; 3];
                for (c, slot) in rgb.iter_mut().enumerate() {
                    let s = x * 3 + c;
                    let v_m2 = if s >= 2 { raw_row[s - 2] } else { 0 };
                    let v_m1 = if s >= 1 { raw_row[s - 1] } else { 0 };
                    let v_0 = raw_row[s];
                    let v_p1 = if s + 1 < sub_w { raw_row[s + 1] } else { 0 };
                    let v_p2 = if s + 2 < sub_w { raw_row[s + 2] } else { 0 };
                    // Bộ lọc LCD FreeType 5-tap: [1, 4, 6, 4, 1] / 16 (bảo toàn 0 -> 0 và 255 -> 255).
                    let filtered = (v_m2 + 4 * v_m1 + 6 * v_0 + 4 * v_p1 + v_p2 + 8) / 16;
                    *slot = gamma_enhance_lcd(filtered.min(255) as u8);
                }
                if subpixel == SubpixelMode::Bgr {
                    rgb.swap(0, 2);
                }
                let max_cov = rgb[0].max(rgb[1]).max(rgb[2]);
                let p = row_off + x * 4;
                out_rgba[p] = rgb[0];
                out_rgba[p + 1] = rgb[1];
                out_rgba[p + 2] = rgb[2];
                out_rgba[p + 3] = max_cov;
            }
        }

        Some(GlyphBitmap {
            width: out_w,
            height: out_h,
            left: out_left,
            top: out_top,
            content: GlyphContent::SubpixelRgb,
            data: out_rgba,
        })
    }

    /// Vẽ trực tiếp văn bản đơn kiểu lên `tiny-skia::PixmapMut` (hỗ trợ Color Emoji, Subpixel AA,
    /// underline, strikethrough, ellipsis và Exact Pixel Damage).
    #[cfg(feature = "software")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_to_pixmap_mut(
        &mut self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: TextAlign,
        scale: f32,
        clip_px: [f32; 4],
        offset_x: i32,
        offset_y: i32,
    ) {
        let (hash, idx) = self.ensure_single_layout(rect, text, style, align, scale);
        self.draw_cached_layout_to_pixmap(
            pixmap, rect, hash, idx, scale, clip_px, offset_x, offset_y,
        );
    }

    /// Vẽ trực tiếp Rich Text (`&[TextRun]`) lên `tiny-skia::PixmapMut`.
    #[cfg(feature = "software")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_rich_to_pixmap_mut(
        &mut self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        rect: Rect,
        runs: &[TextRun],
        align: TextAlign,
        overflow: TextOverflow,
        scale: f32,
        clip_px: [f32; 4],
        offset_x: i32,
        offset_y: i32,
    ) {
        if runs.is_empty() {
            return;
        }
        let (hash, idx) = self.ensure_rich_layout(rect, runs, align, overflow, scale);
        self.draw_cached_layout_to_pixmap(
            pixmap, rect, hash, idx, scale, clip_px, offset_x, offset_y,
        );
    }

    #[cfg(feature = "software")]
    #[allow(clippy::too_many_arguments)]
    fn draw_cached_layout_to_pixmap(
        &mut self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        rect: Rect,
        hash: u64,
        idx: usize,
        scale: f32,
        clip_px: [f32; 4],
        offset_x: i32,
        offset_y: i32,
    ) {
        let origin_x = (rect.x as f32 * scale).round() as i32 + offset_x;
        let origin_y = (rect.y as f32 * scale).round() as i32 + offset_y;

        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let clip_x0 = (clip_px[0].floor() as i32).clamp(0, pw);
        let clip_y0 = (clip_px[1].floor() as i32).clamp(0, ph);
        let clip_x1 = (clip_px[2].ceil() as i32).clamp(0, pw);
        let clip_y1 = (clip_px[3].ceil() as i32).clamp(0, ph);

        if clip_x0 >= clip_x1 || clip_y0 >= clip_y1 {
            return;
        }

        // Trích bản sao siêu nhẹ nếu có subpixel glyph cần mượn `&mut self` để điền `subpixel_cache`,
        // còn đường nóng tiêu chuẩn (SubpixelMode::None) đọc zero-copy từ `layout_cache`!
        let has_subpixel = self
            .layout_cache
            .get_layout(hash, idx)
            .glyphs
            .iter()
            .any(|g| g.subpixel != SubpixelMode::None);

        let pixels = pixmap.data_mut();

        // 1. Nền highlight từng span (vẽ dưới chữ).
        for bg in &self.layout_cache.get_layout(hash, idx).backgrounds {
            blend_solid_rect(
                pixels, pw, origin_x, origin_y, clip_x0, clip_y0, clip_x1, clip_y1, *bg,
            );
        }

        // 2. Glyphs (AlphaMask, Color Emoji RGBA8, hoặc Subpixel LCD RGB/BGR).
        if has_subpixel {
            let glyphs_copy = self.layout_cache.get_layout(hash, idx).glyphs.clone();
            for g in glyphs_copy {
                let Some(bmp) = self.rasterize_glyph_with_mode(g.cache_key, g.subpixel) else {
                    continue;
                };
                blend_glyph_bitmap(
                    pixels,
                    pw,
                    origin_x + g.rel_x + bmp.left,
                    origin_y + g.rel_y - bmp.top,
                    clip_x0,
                    clip_y0,
                    clip_x1,
                    clip_y1,
                    g.rgb,
                    &bmp,
                );
            }
        } else {
            let font_system = self.font_system.get_or_insert_with(FontSystem::new);
            let glyphs = &self.layout_cache.get_layout(hash, idx).glyphs;
            for g in glyphs {
                let Some(img) = self
                    .swash_cache
                    .get_image(font_system, g.cache_key)
                    .as_ref()
                else {
                    continue;
                };
                let gw = img.placement.width as i32;
                let gh = img.placement.height as i32;
                if gw == 0 || gh == 0 {
                    continue;
                }
                let gx0 = origin_x + g.rel_x + img.placement.left;
                let gy0 = origin_y + g.rel_y - img.placement.top;

                let y_start = (clip_y0 - gy0).max(0);
                let y_end = (clip_y1 - gy0).min(gh);
                let x_start = (clip_x0 - gx0).max(0);
                let x_end = (clip_x1 - gx0).min(gw);
                if x_start >= x_end || y_start >= y_end {
                    continue;
                }

                let sr = g.rgb.0 as u32;
                let sg = g.rgb.1 as u32;
                let sb = g.rgb.2 as u32;

                match img.content {
                    SwashContent::Mask => {
                        for dy in y_start..y_end {
                            let py = gy0 + dy;
                            let src_row = (dy * gw) as usize;
                            let dst_row = (py * pw) as usize;
                            for dx in x_start..x_end {
                                let a = img.data[src_row + dx as usize] as u32;
                                if a == 0 {
                                    continue;
                                }
                                let inv_a = 255 - a;
                                let pidx = (dst_row + (gx0 + dx) as usize) * 4;
                                pixels[pidx] = ((sr * a + pixels[pidx] as u32 * inv_a) / 255) as u8;
                                pixels[pidx + 1] =
                                    ((sg * a + pixels[pidx + 1] as u32 * inv_a) / 255) as u8;
                                pixels[pidx + 2] =
                                    ((sb * a + pixels[pidx + 2] as u32 * inv_a) / 255) as u8;
                                pixels[pidx + 3] = 255;
                            }
                        }
                    }
                    SwashContent::Color => {
                        // Color Emoji RGBA8 nguyên màu!
                        for dy in y_start..y_end {
                            let py = gy0 + dy;
                            let src_row = (dy * gw) as usize;
                            let dst_row = (py * pw) as usize;
                            for dx in x_start..x_end {
                                let sidx = (src_row + dx as usize) * 4;
                                let a = img.data[sidx + 3] as u32;
                                if a == 0 {
                                    continue;
                                }
                                let er = img.data[sidx] as u32;
                                let eg = img.data[sidx + 1] as u32;
                                let eb = img.data[sidx + 2] as u32;
                                let inv_a = 255 - a;
                                let pidx = (dst_row + (gx0 + dx) as usize) * 4;
                                pixels[pidx] =
                                    ((er * a + pixels[pidx] as u32 * inv_a + 127) / 255) as u8;
                                pixels[pidx + 1] =
                                    ((eg * a + pixels[pidx + 1] as u32 * inv_a + 127) / 255) as u8;
                                pixels[pidx + 2] =
                                    ((eb * a + pixels[pidx + 2] as u32 * inv_a + 127) / 255) as u8;
                                pixels[pidx + 3] = 255;
                            }
                        }
                    }
                    SwashContent::SubpixelMask => {
                        for dy in y_start..y_end {
                            let py = gy0 + dy;
                            let src_row = (dy * gw) as usize;
                            let dst_row = (py * pw) as usize;
                            for dx in x_start..x_end {
                                let sidx = (src_row + dx as usize) * 4;
                                let cr = img.data[sidx] as u32;
                                let cg = img.data[sidx + 1] as u32;
                                let cb = img.data[sidx + 2] as u32;
                                if cr == 0 && cg == 0 && cb == 0 {
                                    continue;
                                }
                                let pidx = (dst_row + (gx0 + dx) as usize) * 4;
                                pixels[pidx] = ((sr * cr + pixels[pidx] as u32 * (255 - cr) + 127)
                                    / 255) as u8;
                                pixels[pidx + 1] =
                                    ((sg * cg + pixels[pidx + 1] as u32 * (255 - cg) + 127) / 255)
                                        as u8;
                                pixels[pidx + 2] =
                                    ((sb * cb + pixels[pidx + 2] as u32 * (255 - cb) + 127) / 255)
                                        as u8;
                                pixels[pidx + 3] = 255;
                            }
                        }
                    }
                }
            }
        }

        // 3. Đường gạch chân (underline) & gạch ngang (strikethrough) vẽ trên chữ.
        for dec in &self.layout_cache.get_layout(hash, idx).decorations {
            blend_solid_rect(
                pixels, pw, origin_x, origin_y, clip_x0, clip_y0, clip_x1, clip_y1, *dec,
            );
        }
    }
}

/// Đường cong hiệu chỉnh gamma nhẹ cho Subpixel LCD AA (bảo toàn 0 -> 0 và 255 -> 255, tăng độ đậm nét thân chữ mảnh).
#[inline]
pub(crate) fn gamma_enhance_lcd(coverage: u8) -> u8 {
    if coverage == 0 || coverage == 255 {
        return coverage;
    }
    let norm = coverage as f32 / 255.0;
    // Gamma ~0.88 tăng nhẹ mật độ nét mảnh như ClearType/Skia mà không làm biến dạng hình dáng.
    (norm.powf(0.88) * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(feature = "software")]
#[allow(clippy::too_many_arguments)]
fn blend_solid_rect(
    pixels: &mut [u8],
    pw: i32,
    origin_x: i32,
    origin_y: i32,
    clip_x0: i32,
    clip_y0: i32,
    clip_x1: i32,
    clip_y1: i32,
    dec: DecorationRect,
) {
    let a = dec.color.a as u32;
    if a == 0 {
        return;
    }
    let x0 = (origin_x + dec.rel_x.floor() as i32).max(clip_x0);
    let y0 = (origin_y + dec.rel_y.floor() as i32).max(clip_y0);
    let x1 = (origin_x + (dec.rel_x + dec.width).ceil() as i32).min(clip_x1);
    let y1 = (origin_y + (dec.rel_y + dec.height).ceil() as i32).min(clip_y1);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let sr = dec.color.r as u32;
    let sg = dec.color.g as u32;
    let sb = dec.color.b as u32;
    let inv_a = 255 - a;
    for py in y0..y1 {
        let dst_row = (py * pw) as usize;
        for px in x0..x1 {
            let pidx = (dst_row + px as usize) * 4;
            pixels[pidx] = ((sr * a + pixels[pidx] as u32 * inv_a + 127) / 255) as u8;
            pixels[pidx + 1] = ((sg * a + pixels[pidx + 1] as u32 * inv_a + 127) / 255) as u8;
            pixels[pidx + 2] = ((sb * a + pixels[pidx + 2] as u32 * inv_a + 127) / 255) as u8;
            pixels[pidx + 3] = 255;
        }
    }
}

#[cfg(feature = "software")]
#[allow(clippy::too_many_arguments)]
fn blend_glyph_bitmap(
    pixels: &mut [u8],
    pw: i32,
    gx0: i32,
    gy0: i32,
    clip_x0: i32,
    clip_y0: i32,
    clip_x1: i32,
    clip_y1: i32,
    rgb: (u8, u8, u8),
    bmp: &GlyphBitmap,
) {
    let gw = bmp.width as i32;
    let gh = bmp.height as i32;
    let y_start = (clip_y0 - gy0).max(0);
    let y_end = (clip_y1 - gy0).min(gh);
    let x_start = (clip_x0 - gx0).max(0);
    let x_end = (clip_x1 - gx0).min(gw);
    if x_start >= x_end || y_start >= y_end {
        return;
    }
    let sr = rgb.0 as u32;
    let sg = rgb.1 as u32;
    let sb = rgb.2 as u32;

    match bmp.content {
        GlyphContent::AlphaMask => {
            for dy in y_start..y_end {
                let py = gy0 + dy;
                let src_row = (dy * gw) as usize;
                let dst_row = (py * pw) as usize;
                for dx in x_start..x_end {
                    let a = bmp.data[src_row + dx as usize] as u32;
                    if a == 0 {
                        continue;
                    }
                    let inv_a = 255 - a;
                    let pidx = (dst_row + (gx0 + dx) as usize) * 4;
                    pixels[pidx] = ((sr * a + pixels[pidx] as u32 * inv_a) / 255) as u8;
                    pixels[pidx + 1] = ((sg * a + pixels[pidx + 1] as u32 * inv_a) / 255) as u8;
                    pixels[pidx + 2] = ((sb * a + pixels[pidx + 2] as u32 * inv_a) / 255) as u8;
                    pixels[pidx + 3] = 255;
                }
            }
        }
        GlyphContent::ColorRgba => {
            for dy in y_start..y_end {
                let py = gy0 + dy;
                let src_row = (dy * gw) as usize;
                let dst_row = (py * pw) as usize;
                for dx in x_start..x_end {
                    let sidx = (src_row + dx as usize) * 4;
                    let a = bmp.data[sidx + 3] as u32;
                    if a == 0 {
                        continue;
                    }
                    let er = bmp.data[sidx] as u32;
                    let eg = bmp.data[sidx + 1] as u32;
                    let eb = bmp.data[sidx + 2] as u32;
                    let inv_a = 255 - a;
                    let pidx = (dst_row + (gx0 + dx) as usize) * 4;
                    pixels[pidx] = ((er * a + pixels[pidx] as u32 * inv_a + 127) / 255) as u8;
                    pixels[pidx + 1] =
                        ((eg * a + pixels[pidx + 1] as u32 * inv_a + 127) / 255) as u8;
                    pixels[pidx + 2] =
                        ((eb * a + pixels[pidx + 2] as u32 * inv_a + 127) / 255) as u8;
                    pixels[pidx + 3] = 255;
                }
            }
        }
        GlyphContent::SubpixelRgb => {
            for dy in y_start..y_end {
                let py = gy0 + dy;
                let src_row = (dy * gw) as usize;
                let dst_row = (py * pw) as usize;
                for dx in x_start..x_end {
                    let sidx = (src_row + dx as usize) * 4;
                    let cr = bmp.data[sidx] as u32;
                    let cg = bmp.data[sidx + 1] as u32;
                    let cb = bmp.data[sidx + 2] as u32;
                    if cr == 0 && cg == 0 && cb == 0 {
                        continue;
                    }
                    let pidx = (dst_row + (gx0 + dx) as usize) * 4;
                    pixels[pidx] = ((sr * cr + pixels[pidx] as u32 * (255 - cr) + 127) / 255) as u8;
                    pixels[pidx + 1] =
                        ((sg * cg + pixels[pidx + 1] as u32 * (255 - cg) + 127) / 255) as u8;
                    pixels[pidx + 2] =
                        ((sb * cb + pixels[pidx + 2] as u32 * (255 - cb) + 127) / 255) as u8;
                    pixels[pidx + 3] = 255;
                }
            }
        }
    }
}

/// Định hình toàn bộ văn bản (Single-style hoặc Rich Text) tận dụng **Per-Line Layout Cache**
/// (`LineLayoutCache`): các dòng không thay đổi được ghép trực tiếp từ cache mà không gọi lại HarfBuzz!
#[allow(clippy::too_many_arguments)]
fn shape_runs_cached(
    font_system: &mut FontSystem,
    line_cache: &mut LineLayoutCache,
    fast_glyphs: &mut FastGlyphTable,
    scratch_buffer: &mut Option<Buffer>,
    runs: &[(&str, TextStyle, Option<Color>)],
    align: TextAlign,
    overflow: TextOverflow,
    max_w: Option<f32>,
    max_h: Option<f32>,
    scale: f32,
) -> ShapedLayout {
    if runs.is_empty() {
        return ShapedLayout::default();
    }

    let base_style = runs[0].1;
    let base_px_size = (base_style.size * scale).max(1.0);
    let default_lh_mult = base_style.line_height.unwrap_or(match align {
        TextAlign::Center => 1.25,
        TextAlign::Left | TextAlign::Right | TextAlign::Justify => 1.45,
    });
    let base_line_height = (base_px_size * default_lh_mult).max(1.0);

    // Chế độ Ellipsis đa dòng phụ thuộc tổng chiều cao `max_h` -> shape trực tiếp trên Buffer có Ellipsize.
    if overflow == TextOverflow::Ellipsis
        && let (Some(mw), Some(mh)) = (max_w, max_h)
    {
        return shape_buffer_direct(
            font_system,
            scratch_buffer,
            runs,
            align,
            overflow,
            mw,
            mh,
            scale,
            base_px_size,
            default_lh_mult,
            base_line_height,
        );
    }

    let logical_lines = split_runs_by_newline(runs);
    let max_width_px = max_w.map(|w| w.round().max(1.0) as u32);
    let line_meta = LineKeyMeta {
        max_width_px,
        align,
        scale_hundredths: (scale * 100.0).round().max(1.0) as u32,
        base_line_height_tenths: (base_line_height * 10.0).round().max(1.0) as u32,
    };

    let mut out = ShapedLayout {
        default_line_height: base_line_height,
        ..ShapedLayout::default()
    };
    let mut cursor_y = 0.0_f32;
    let mut max_line_w = 0.0_f32;

    for (logical_idx, para) in logical_lines.iter().enumerate() {
        let cached: CachedLine = if let Some(hit) = line_cache.lookup(&para.runs, line_meta) {
            hit.clone()
        } else {
            let shaped = shape_single_logical_line(
                font_system,
                fast_glyphs,
                scratch_buffer,
                &para.runs,
                align,
                max_w,
                scale,
                base_px_size,
                default_lh_mult,
                base_line_height,
            );
            line_cache.insert(&para.runs, line_meta, shaped).clone()
        };

        let y_shift_i = cursor_y.round() as i32;
        let cluster_base = out.clusters.len();

        for bg in &cached.backgrounds {
            out.backgrounds.push(DecorationRect {
                rel_y: bg.rel_y + cursor_y,
                ..*bg
            });
        }
        for g in &cached.glyphs {
            out.glyphs.push(PositionedGlyph {
                rel_y: g.rel_y + y_shift_i,
                ..*g
            });
        }
        for dec in &cached.decorations {
            out.decorations.push(DecorationRect {
                rel_y: dec.rel_y + cursor_y,
                ..*dec
            });
        }
        for c in &cached.clusters {
            out.clusters.push(GlyphCluster {
                byte_start: para.byte_start + c.byte_start,
                byte_end: para.byte_start + c.byte_end,
                x: c.x,
                w: c.w,
                rtl: c.rtl,
            });
        }
        for vl in &cached.visual_lines {
            let visual_idx = out.lines.len();
            out.lines.push(VisualLineLayout {
                line_index: visual_idx,
                logical_line: logical_idx,
                byte_start: para.byte_start + vl.byte_start,
                byte_end: para.byte_start + vl.byte_end,
                top: vl.top + cursor_y,
                baseline: vl.baseline + cursor_y,
                height: vl.height,
                width: vl.width,
                rtl: vl.rtl,
                is_wrapped: vl.is_wrapped,
                cluster_range: (cluster_base + vl.cluster_range.start)
                    ..(cluster_base + vl.cluster_range.end),
            });
        }

        max_line_w = max_line_w.max(cached.max_width);
        cursor_y += cached.total_height;
    }

    out.width = max_line_w;
    out.height = cursor_y.max(base_line_height);

    // Căn giữa dọc cho `TextAlign::Center` khi có khung `max_h` xác định.
    if align == TextAlign::Center
        && let Some(mh) = max_h
    {
        let offset_y_f = ((mh - out.height) * 0.5).round();
        let offset_y_i = offset_y_f as i32;
        if offset_y_i != 0 {
            for bg in &mut out.backgrounds {
                bg.rel_y += offset_y_f;
            }
            for g in &mut out.glyphs {
                g.rel_y += offset_y_i;
            }
            for dec in &mut out.decorations {
                dec.rel_y += offset_y_f;
            }
            for l in &mut out.lines {
                l.top += offset_y_f;
                l.baseline += offset_y_f;
            }
        }
    }

    out
}

/// Đường cao tốc định hình 1 dòng logic thuần ASCII / Latin dựng sẵn bằng `FastGlyphTable` O(1).
/// Trả về `None` (rơi mượt về HarfBuzz `Shaping::Advanced`) nếu gặp BiDi/Emoji/CJK, `Justify`,
/// `letter_spacing != 0`, run trộn cỡ chữ, hoặc dòng vượt `max_w` cần soft-wrap.
#[allow(clippy::too_many_arguments)]
fn try_shape_fast_logical_line(
    font_system: &mut FontSystem,
    fast_glyphs: &mut FastGlyphTable,
    scratch_buffer: &mut Option<Buffer>,
    runs: &[(&str, TextStyle, Option<Color>)],
    align: TextAlign,
    max_w: Option<f32>,
    scale: f32,
    base_px_size: f32,
    default_lh_mult: f32,
    base_line_height: f32,
) -> Option<CachedLine> {
    if align == TextAlign::Justify {
        return None;
    }

    let mut total_chars = 0usize;
    for &(txt, st, _) in runs {
        if st.letter_spacing != 0.0 {
            return None;
        }
        let run_px = (st.size * scale).max(1.0);
        let run_lh = (run_px * st.line_height.unwrap_or(default_lh_mult)).max(1.0);
        if (run_px - base_px_size).abs() > 0.05 || (run_lh - base_line_height).abs() > 0.05 {
            return None;
        }
        for ch in txt.chars() {
            if !is_fast_glyph_char(ch) {
                return None;
            }
            total_chars += 1;
        }
    }

    let px_tenths = (base_px_size * 10.0).round().max(1.0) as u32;
    let lh_tenths = (base_line_height * 10.0).round().max(1.0) as u32;

    let mut glyphs = Vec::with_capacity(total_chars);
    let mut clusters = Vec::with_capacity(total_chars);
    let mut backgrounds = Vec::new();
    let mut decorations = Vec::new();

    let mut pen_x = 0.0_f32;
    let mut byte_cursor = 0usize;
    let mut resolved_baseline: Option<f32> = None;

    for &(txt, st, bg) in runs {
        if txt.is_empty() {
            continue;
        }
        let key = FastFontKey {
            family: st.family,
            weight: st.effective_weight(),
            italic: st.italic,
            px_size_tenths: px_tenths,
            line_height_tenths: lh_tenths,
        };
        let run_x0 = pen_x;
        let entry = fast_glyphs
            .entries
            .entry(key)
            .or_insert_with(|| FastFontEntry::new(base_px_size * 0.8));

        for (local_byte, ch) in txt.char_indices() {
            let cp = ch as u32;
            let probe = if (0x20..=0x7E).contains(&cp) {
                let slot = (cp - 0x20) as usize;
                if let Some(p) = entry.ascii[slot] {
                    p
                } else {
                    let (p, bl) = probe_fast_glyph(
                        font_system,
                        scratch_buffer,
                        st,
                        ch,
                        base_px_size,
                        base_line_height,
                    );
                    if let Some(b) = bl {
                        entry.baseline = b;
                    }
                    entry.ascii[slot] = Some(p);
                    p
                }
            } else if let Some(&p) = entry.latin_extra.get(&ch) {
                p
            } else {
                let (p, bl) = probe_fast_glyph(
                    font_system,
                    scratch_buffer,
                    st,
                    ch,
                    base_px_size,
                    base_line_height,
                );
                if let Some(b) = bl {
                    entry.baseline = b;
                }
                entry.latin_extra.insert(ch, p);
                p
            };

            let metric = match probe {
                FastGlyphProbe::Supported(m) => m,
                FastGlyphProbe::Complex => return None,
            };

            let next_x = pen_x + metric.advance;
            if let Some(mw) = max_w
                && next_x > mw
            {
                return None;
            }

            let baseline = *resolved_baseline.get_or_insert(entry.baseline);
            let baseline_i = baseline.round() as i32;
            for part in metric.parts[..metric.part_count as usize].iter().flatten() {
                glyphs.push(PositionedGlyph {
                    cache_key: part.cache_key,
                    rel_x: pen_x.round() as i32 + part.x_offset,
                    rel_y: baseline_i + part.y_offset,
                    rgb: st.rgb,
                    subpixel: st.subpixel,
                });
            }

            let abs_start = byte_cursor + local_byte;
            clusters.push(GlyphCluster {
                byte_start: abs_start,
                byte_end: abs_start + ch.len_utf8(),
                x: pen_x,
                w: metric.advance,
                rtl: false,
            });
            pen_x = next_x;
        }

        let run_baseline = entry.baseline;

        let span_w = (pen_x - run_x0).max(0.0);
        if span_w > 0.0 {
            if let Some(bg_col) = bg {
                backgrounds.push(DecorationRect {
                    rel_x: run_x0,
                    rel_y: 0.0,
                    width: span_w,
                    height: base_line_height,
                    color: bg_col,
                });
            }
            let thickness = (base_px_size * 0.08).max(1.0);
            let fg_col = Color::from_rgb8(st.rgb.0, st.rgb.1, st.rgb.2);
            let bl = resolved_baseline.unwrap_or(run_baseline);
            if st.underline {
                decorations.push(DecorationRect {
                    rel_x: run_x0,
                    rel_y: bl + (base_px_size * 0.14).max(1.0),
                    width: span_w,
                    height: thickness,
                    color: fg_col,
                });
            }
            if st.strikethrough {
                decorations.push(DecorationRect {
                    rel_x: run_x0,
                    rel_y: bl - (base_px_size * 0.28).max(2.0),
                    width: span_w,
                    height: thickness,
                    color: fg_col,
                });
            }
        }
        byte_cursor += txt.len();
    }

    if let Some(mw) = max_w {
        let shift_x = match align {
            TextAlign::Center => ((mw - pen_x) * 0.5).max(0.0),
            TextAlign::Right => (mw - pen_x).max(0.0),
            TextAlign::Left | TextAlign::Justify => 0.0,
        };
        if shift_x > 0.0 {
            let shift_i = shift_x.round() as i32;
            for g in &mut glyphs {
                g.rel_x += shift_i;
            }
            for c in &mut clusters {
                c.x += shift_x;
            }
            for bg in &mut backgrounds {
                bg.rel_x += shift_x;
            }
            for dec in &mut decorations {
                dec.rel_x += shift_x;
            }
        }
    }

    let baseline = resolved_baseline.unwrap_or(base_px_size * 0.8);
    let cluster_end = clusters.len();
    fast_glyphs.fast_path_hits += 1;
    Some(CachedLine {
        visual_lines: vec![VisualLineLayout {
            line_index: 0,
            logical_line: 0,
            byte_start: 0,
            byte_end: byte_cursor,
            top: 0.0,
            baseline,
            height: base_line_height,
            width: pen_x,
            rtl: false,
            is_wrapped: false,
            cluster_range: 0..cluster_end,
        }],
        glyphs,
        clusters,
        backgrounds,
        decorations,
        max_width: pen_x,
        total_height: base_line_height,
    })
}

/// Shape duy nhất 1 dòng logic (không chứa `\n`) để lưu vào [`LineLayoutCache`].
#[allow(clippy::too_many_arguments)]
fn shape_single_logical_line(
    font_system: &mut FontSystem,
    fast_glyphs: &mut FastGlyphTable,
    scratch_buffer: &mut Option<Buffer>,
    runs: &[(&str, TextStyle, Option<Color>)],
    align: TextAlign,
    max_w: Option<f32>,
    scale: f32,
    base_px_size: f32,
    default_lh_mult: f32,
    base_line_height: f32,
) -> CachedLine {
    let is_empty = runs.iter().all(|(t, _, _)| t.is_empty());
    if is_empty {
        return CachedLine {
            visual_lines: vec![VisualLineLayout {
                line_index: 0,
                logical_line: 0,
                byte_start: 0,
                byte_end: 0,
                top: 0.0,
                baseline: base_px_size * 0.8,
                height: base_line_height,
                width: 0.0,
                rtl: false,
                is_wrapped: false,
                cluster_range: 0..0,
            }],
            glyphs: Vec::new(),
            clusters: Vec::new(),
            backgrounds: Vec::new(),
            decorations: Vec::new(),
            max_width: 0.0,
            total_height: base_line_height,
        };
    }

    if let Some(fast) = try_shape_fast_logical_line(
        font_system,
        fast_glyphs,
        scratch_buffer,
        runs,
        align,
        max_w,
        scale,
        base_px_size,
        default_lh_mult,
        base_line_height,
    ) {
        return fast;
    }

    let buffer = ensure_scratch_buffer(
        scratch_buffer,
        font_system,
        Metrics::new(base_px_size, base_line_height),
    );
    if let Some(mw) = max_w {
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(mw), None);
    } else {
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
    }
    buffer.set_ellipsize(Ellipsize::None);

    let cosmic_align = match (align, max_w) {
        (TextAlign::Center, Some(_)) => Some(CosmicAlign::Center),
        (TextAlign::Right, Some(_)) => Some(CosmicAlign::Right),
        (TextAlign::Justify, Some(_)) => Some(CosmicAlign::Justified),
        _ => Some(CosmicAlign::Left),
    };

    let base_style = runs[0].1;
    let default_attrs = base_style.to_cosmic_attrs(0);
    if runs.len() == 1 {
        buffer.set_text(runs[0].0, &default_attrs, Shaping::Advanced, cosmic_align);
    } else {
        let spans: Vec<(&str, Attrs<'static>)> = runs
            .iter()
            .enumerate()
            .map(|(i, &(txt, st, _))| {
                let mut attrs = st.to_cosmic_attrs(i);
                let run_px = (st.size * scale).max(1.0);
                let run_lh_mult = st.line_height.unwrap_or(default_lh_mult);
                let run_lh = (run_px * run_lh_mult).max(1.0);
                if (run_px - base_px_size).abs() > 0.05 || (run_lh - base_line_height).abs() > 0.05
                {
                    attrs = attrs.metrics(Metrics::new(run_px, run_lh));
                }
                (txt, attrs)
            })
            .collect();
        buffer.set_rich_text(spans, &default_attrs, Shaping::Advanced, cosmic_align);
    }
    buffer.shape_until_scroll(font_system, false);

    let mut cached = CachedLine {
        visual_lines: Vec::new(),
        glyphs: Vec::new(),
        clusters: Vec::new(),
        backgrounds: Vec::new(),
        decorations: Vec::new(),
        max_width: 0.0,
        total_height: 0.0,
    };

    for (v_idx, run) in buffer.layout_runs().enumerate() {
        let line_y_i = run.line_y.round() as i32;
        let cluster_start = cached.clusters.len();
        let mut min_byte = usize::MAX;
        let mut max_byte = 0usize;

        let mut span_start: Option<(usize, f32, f32)> = None;
        let flush_span = |cached: &mut CachedLine, meta: usize, x0: f32, x1: f32| {
            let Some(&(_, st, bg)) = runs.get(meta) else {
                return;
            };
            let w = (x1 - x0).max(0.0);
            if w <= 0.0 {
                return;
            }
            if let Some(bg_col) = bg {
                cached.backgrounds.push(DecorationRect {
                    rel_x: x0,
                    rel_y: run.line_top,
                    width: w,
                    height: run.line_height,
                    color: bg_col,
                });
            }
            let px_sz = (st.size * scale).max(1.0);
            let thickness = (px_sz * 0.08).max(1.0);
            let fg_col = Color::from_rgb8(st.rgb.0, st.rgb.1, st.rgb.2);
            if st.underline {
                cached.decorations.push(DecorationRect {
                    rel_x: x0,
                    rel_y: run.line_y + (px_sz * 0.14).max(1.0),
                    width: w,
                    height: thickness,
                    color: fg_col,
                });
            }
            if st.strikethrough {
                cached.decorations.push(DecorationRect {
                    rel_x: x0,
                    rel_y: run.line_y - (px_sz * 0.28).max(2.0),
                    width: w,
                    height: thickness,
                    color: fg_col,
                });
            }
        };

        for glyph in run.glyphs {
            let meta = glyph.metadata.min(runs.len().saturating_sub(1));
            let st = runs[meta].1;
            let phys = glyph.physical((0.0, 0.0), 1.0);
            cached.glyphs.push(PositionedGlyph {
                cache_key: phys.cache_key,
                rel_x: phys.x,
                rel_y: line_y_i + phys.y,
                rgb: st.rgb,
                subpixel: st.subpixel,
            });

            min_byte = min_byte.min(glyph.start);
            max_byte = max_byte.max(glyph.end);
            let rtl = glyph.level.is_rtl();
            push_or_merge_cluster(
                &mut cached.clusters,
                cluster_start,
                GlyphCluster {
                    byte_start: glyph.start,
                    byte_end: glyph.end,
                    x: glyph.x,
                    w: glyph.w,
                    rtl,
                },
            );

            let gx0 = glyph.x;
            let gx1 = glyph.x + glyph.w;
            match span_start {
                Some((cur_m, sx0, sx1)) if cur_m == meta => {
                    span_start = Some((cur_m, sx0.min(gx0), sx1.max(gx1)));
                }
                Some((cur_m, sx0, sx1)) => {
                    flush_span(&mut cached, cur_m, sx0, sx1);
                    span_start = Some((meta, gx0, gx1));
                }
                None => {
                    span_start = Some((meta, gx0, gx1));
                }
            }
        }
        if let Some((cur_m, sx0, sx1)) = span_start {
            flush_span(&mut cached, cur_m, sx0, sx1);
        }

        let cluster_end = cached.clusters.len();
        if min_byte == usize::MAX {
            min_byte = 0;
            max_byte = 0;
        }
        cached.visual_lines.push(VisualLineLayout {
            line_index: v_idx,
            logical_line: 0,
            byte_start: min_byte,
            byte_end: max_byte,
            top: run.line_top,
            baseline: run.line_y,
            height: run.line_height,
            width: run.line_w,
            rtl: run.rtl,
            is_wrapped: v_idx > 0,
            cluster_range: cluster_start..cluster_end,
        });
        cached.max_width = cached.max_width.max(run.line_w);
        cached.total_height = cached.total_height.max(run.line_top + run.line_height);
    }

    if cached.visual_lines.is_empty() {
        cached.visual_lines.push(VisualLineLayout {
            line_index: 0,
            logical_line: 0,
            byte_start: 0,
            byte_end: 0,
            top: 0.0,
            baseline: base_px_size * 0.8,
            height: base_line_height,
            width: 0.0,
            rtl: false,
            is_wrapped: false,
            cluster_range: 0..0,
        });
        cached.total_height = base_line_height;
    }

    cached
}

/// Shape trực tiếp toàn Buffer (dùng cho `TextOverflow::Ellipsis` cần giới hạn theo tổng `max_h`).
#[allow(clippy::too_many_arguments)]
fn shape_buffer_direct(
    font_system: &mut FontSystem,
    scratch_buffer: &mut Option<Buffer>,
    runs: &[(&str, TextStyle, Option<Color>)],
    align: TextAlign,
    overflow: TextOverflow,
    max_w: f32,
    max_h: f32,
    scale: f32,
    base_px_size: f32,
    default_lh_mult: f32,
    base_line_height: f32,
) -> ShapedLayout {
    let buffer = ensure_scratch_buffer(
        scratch_buffer,
        font_system,
        Metrics::new(base_px_size, base_line_height),
    );
    buffer.set_wrap(Wrap::WordOrGlyph);
    buffer.set_size(Some(max_w), Some(max_h));
    if overflow == TextOverflow::Ellipsis {
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Height(max_h)));
    } else {
        buffer.set_ellipsize(Ellipsize::None);
    }

    let cosmic_align = match align {
        TextAlign::Left => Some(CosmicAlign::Left),
        TextAlign::Center => Some(CosmicAlign::Center),
        TextAlign::Right => Some(CosmicAlign::Right),
        TextAlign::Justify => Some(CosmicAlign::Justified),
    };

    let base_style = runs[0].1;
    let default_attrs = base_style.to_cosmic_attrs(0);
    if runs.len() == 1 {
        buffer.set_text(runs[0].0, &default_attrs, Shaping::Advanced, cosmic_align);
    } else {
        let spans: Vec<(&str, Attrs<'static>)> = runs
            .iter()
            .enumerate()
            .map(|(i, &(txt, st, _))| {
                let mut attrs = st.to_cosmic_attrs(i);
                let run_px = (st.size * scale).max(1.0);
                let run_lh_mult = st.line_height.unwrap_or(default_lh_mult);
                let run_lh = (run_px * run_lh_mult).max(1.0);
                if (run_px - base_px_size).abs() > 0.05 || (run_lh - base_line_height).abs() > 0.05
                {
                    attrs = attrs.metrics(Metrics::new(run_px, run_lh));
                }
                (txt, attrs)
            })
            .collect();
        buffer.set_rich_text(spans, &default_attrs, Shaping::Advanced, cosmic_align);
    }
    buffer.shape_until_scroll(font_system, false);

    // Tính byte offset đầu mỗi đoạn logic trong văn bản gốc để `byte_start..byte_end` luôn tuyệt đối.
    let line_starts: Vec<usize> = split_runs_by_newline(runs)
        .into_iter()
        .map(|l| l.byte_start)
        .collect();

    let total_h: f32 = buffer
        .layout_runs()
        .map(|r| r.line_top + r.line_height)
        .fold(0.0_f32, f32::max)
        .max(base_line_height);
    let offset_y_f = if align == TextAlign::Center {
        ((max_h - total_h) * 0.5).round()
    } else {
        0.0
    };
    let offset_y_i = offset_y_f as i32;

    let mut out = ShapedLayout {
        default_line_height: base_line_height,
        ..ShapedLayout::default()
    };
    let mut prev_logical: Option<usize> = None;

    for (v_idx, run) in buffer.layout_runs().enumerate() {
        let line_y = run.line_y.round() as i32;
        let para_byte_start = line_starts.get(run.line_i).copied().unwrap_or(0);
        let cluster_start = out.clusters.len();
        let mut min_byte = usize::MAX;
        let mut max_byte = 0usize;

        let mut span_start: Option<(usize, f32, f32)> = None;
        let flush_span = |out: &mut ShapedLayout, meta: usize, x0: f32, x1: f32| {
            let Some(&(_, st, bg)) = runs.get(meta) else {
                return;
            };
            let w = (x1 - x0).max(0.0);
            if w <= 0.0 {
                return;
            }
            if let Some(bg_col) = bg {
                out.backgrounds.push(DecorationRect {
                    rel_x: x0,
                    rel_y: offset_y_f + run.line_top,
                    width: w,
                    height: run.line_height,
                    color: bg_col,
                });
            }
            let px_sz = (st.size * scale).max(1.0);
            let thickness = (px_sz * 0.08).max(1.0);
            let fg_col = Color::from_rgb8(st.rgb.0, st.rgb.1, st.rgb.2);
            if st.underline {
                out.decorations.push(DecorationRect {
                    rel_x: x0,
                    rel_y: offset_y_f + run.line_y + (px_sz * 0.14).max(1.0),
                    width: w,
                    height: thickness,
                    color: fg_col,
                });
            }
            if st.strikethrough {
                out.decorations.push(DecorationRect {
                    rel_x: x0,
                    rel_y: offset_y_f + run.line_y - (px_sz * 0.28).max(2.0),
                    width: w,
                    height: thickness,
                    color: fg_col,
                });
            }
        };

        for glyph in run.glyphs {
            let meta = glyph.metadata.min(runs.len().saturating_sub(1));
            let st = runs[meta].1;
            let phys = glyph.physical((0.0, 0.0), 1.0);
            out.glyphs.push(PositionedGlyph {
                cache_key: phys.cache_key,
                rel_x: phys.x,
                rel_y: offset_y_i + line_y + phys.y,
                rgb: st.rgb,
                subpixel: st.subpixel,
            });

            let abs_start = para_byte_start + glyph.start;
            let abs_end = para_byte_start + glyph.end;
            min_byte = min_byte.min(abs_start);
            max_byte = max_byte.max(abs_end);
            push_or_merge_cluster(
                &mut out.clusters,
                cluster_start,
                GlyphCluster {
                    byte_start: abs_start,
                    byte_end: abs_end,
                    x: glyph.x,
                    w: glyph.w,
                    rtl: glyph.level.is_rtl(),
                },
            );

            let gx0 = glyph.x;
            let gx1 = glyph.x + glyph.w;
            match span_start {
                Some((cur_m, sx0, sx1)) if cur_m == meta => {
                    span_start = Some((cur_m, sx0.min(gx0), sx1.max(gx1)));
                }
                Some((cur_m, sx0, sx1)) => {
                    flush_span(&mut out, cur_m, sx0, sx1);
                    span_start = Some((meta, gx0, gx1));
                }
                None => {
                    span_start = Some((meta, gx0, gx1));
                }
            }
        }
        if let Some((cur_m, sx0, sx1)) = span_start {
            flush_span(&mut out, cur_m, sx0, sx1);
        }

        let cluster_end = out.clusters.len();
        if min_byte == usize::MAX {
            min_byte = para_byte_start;
            max_byte = para_byte_start;
        }
        let is_wrapped = prev_logical == Some(run.line_i);
        prev_logical = Some(run.line_i);

        out.lines.push(VisualLineLayout {
            line_index: v_idx,
            logical_line: run.line_i,
            byte_start: min_byte,
            byte_end: max_byte,
            top: offset_y_f + run.line_top,
            baseline: offset_y_f + run.line_y,
            height: run.line_height,
            width: run.line_w,
            rtl: run.rtl,
            is_wrapped,
            cluster_range: cluster_start..cluster_end,
        });
        out.width = out.width.max(run.line_w);
    }

    out.height = total_h;
    out
}

/// Gộp các glyph kế tiếp thuộc cùng 1 cụm UTF-8 (vd ký tự tách dấu NFD tiếng Việt) thành 1 `GlyphCluster`.
fn push_or_merge_cluster(
    clusters: &mut Vec<GlyphCluster>,
    line_cluster_start: usize,
    next: GlyphCluster,
) {
    if clusters.len() > line_cluster_start
        && let Some(last) = clusters.last_mut()
        && last.byte_start == next.byte_start
        && last.byte_end == next.byte_end
        && last.rtl == next.rtl
    {
        let x0 = last.x.min(next.x);
        let x1 = (last.x + last.w).max(next.x + next.w);
        last.x = x0;
        last.w = x1 - x0;
        return;
    }
    clusters.push(next);
}
