//! GPU 2D Vector Path & SVG Cache (`gpu_path.rs`) — Bounded LRU caching lên `ImageAtlas`.
//!
//! Rasterize mỗi `(path_hash, style_hash, color, scale)` đúng 1 lần, tải vào `ImageAtlas`
//! và vẽ như quad Mode 6 bình thường → giữ 100% Z-order, Rounded Clip, Scissor Partial Damage,
//! và 0 re-rasterization ở các frame kế tiếp!

use std::collections::HashMap;

use crate::image::ImageData;
use crate::path::{
    PathFillRule, StrokeStyle, VectorPath, rasterize_fill_path_image, rasterize_stroke_path_image,
};
use crate::scene::Color;
use crate::svg::SvgIcon;

const MAX_CACHED_VECTORS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct VectorCacheKey {
    pub(crate) content_hash: u64,
    pub(crate) style_hash: u64,
    pub(crate) color: Color,
    pub(crate) size_or_scale_key: u64,
}

#[derive(Clone)]
pub(crate) struct CachedVectorImage {
    pub(crate) offset_x: f32,
    pub(crate) offset_y: f32,
    pub(crate) image: ImageData,
    last_used: u64,
}

pub(crate) struct GpuVectorCache {
    entries: HashMap<VectorCacheKey, CachedVectorImage>,
    tick: u64,
}

impl Default for GpuVectorCache {
    fn default() -> Self {
        Self {
            entries: HashMap::with_capacity(64),
            tick: 0,
        }
    }
}

impl GpuVectorCache {
    fn touch_or_evict(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        if self.entries.len() >= MAX_CACHED_VECTORS {
            let cutoff = self.tick.saturating_sub(MAX_CACHED_VECTORS as u64 / 2);
            self.entries.retain(|_, v| v.last_used >= cutoff);
            if self.entries.len() >= MAX_CACHED_VECTORS {
                self.entries.clear();
            }
        }
        self.tick
    }

    pub(crate) fn get_or_rasterize_fill(
        &mut self,
        path: &VectorPath,
        fill_rule: PathFillRule,
        color: Color,
        scale: f32,
    ) -> Option<&CachedVectorImage> {
        let key = VectorCacheKey {
            content_hash: path.content_hash(),
            style_hash: 1u64 | ((fill_rule as u64) << 8),
            color,
            size_or_scale_key: (scale * 100.0).round().max(1.0) as u64,
        };
        let now = self.touch_or_evict();
        if let std::collections::hash_map::Entry::Vacant(e) = self.entries.entry(key) {
            let (ox, oy, image) = rasterize_fill_path_image(path, fill_rule, color, scale)?;
            e.insert(CachedVectorImage {
                offset_x: ox,
                offset_y: oy,
                image,
                last_used: now,
            });
        }
        let rec = self.entries.get_mut(&key)?;
        rec.last_used = now;
        Some(rec)
    }

    pub(crate) fn get_or_rasterize_stroke(
        &mut self,
        path: &VectorPath,
        stroke: &StrokeStyle,
        color: Color,
        scale: f32,
    ) -> Option<&CachedVectorImage> {
        let key = VectorCacheKey {
            content_hash: path.content_hash(),
            style_hash: 2u64 ^ stroke.content_hash().rotate_left(3),
            color,
            size_or_scale_key: (scale * 100.0).round().max(1.0) as u64,
        };
        let now = self.touch_or_evict();
        if let std::collections::hash_map::Entry::Vacant(e) = self.entries.entry(key) {
            let (ox, oy, image) = rasterize_stroke_path_image(path, stroke, color, scale)?;
            e.insert(CachedVectorImage {
                offset_x: ox,
                offset_y: oy,
                image,
                last_used: now,
            });
        }
        let rec = self.entries.get_mut(&key)?;
        rec.last_used = now;
        Some(rec)
    }

    pub(crate) fn get_or_rasterize_svg(
        &mut self,
        icon: &SvgIcon,
        width_px: u32,
        height_px: u32,
        color: Color,
    ) -> Option<&CachedVectorImage> {
        let w = width_px.clamp(1, 1024);
        let h = height_px.clamp(1, 1024);
        let key = VectorCacheKey {
            content_hash: icon.content_hash(),
            style_hash: 3u64,
            color,
            size_or_scale_key: ((w as u64) << 32) | (h as u64),
        };
        let now = self.touch_or_evict();
        if let std::collections::hash_map::Entry::Vacant(e) = self.entries.entry(key) {
            let image = icon.rasterize(w, h, color)?;
            e.insert(CachedVectorImage {
                offset_x: 0.0,
                offset_y: 0.0,
                image,
                last_used: now,
            });
        }
        let rec = self.entries.get_mut(&key)?;
        rec.last_used = now;
        Some(rec)
    }
}
