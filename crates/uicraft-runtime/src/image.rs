//! Hạ tầng Hình ảnh & Biểu tượng (`ImageData`, `ImageId`) trung lập giữa GPU (`wgpu` Texture Atlas)
//! và CPU (`tiny-skia`).
//!
//! Nguyên tắc:
//! - Lưu thẳng pixel `RGBA8` (`Arc<[u8]>`) để nhân bản vào Display List (`Scene`) tốn `O(1)` (chỉ tăng refcount).
//! - Gắn [`ImageId`] băm nội dung FNV-1a 64-bit xác định để `DamageTracker` so khớp trong `O(1)`
//!   và GPU `ImageAtlas` tái sử dụng texture không upload lại mỗi frame!

use std::sync::Arc;

/// Mã định danh 64-bit duy nhất cho 1 ảnh / icon trong Texture Atlas & `DamageTracker`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageId(pub u64);

/// Dữ liệu ảnh RGBA 8-bit (straight alpha) chia sẻ zero-copy qua `Arc<[u8]>`.
#[derive(Debug, Clone)]
pub struct ImageData {
    id: ImageId,
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
}

impl PartialEq for ImageData {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.width == other.width && self.height == other.height
    }
}

impl Eq for ImageData {}

impl ImageData {
    /// Tạo `ImageData` từ bộ đệm pixel RGBA8 (`rgba.len() == width * height * 4`).
    /// Tự động tính [`ImageId`] theo băm nội dung FNV-1a 64-bit.
    pub fn from_rgba8(width: u32, height: u32, rgba: impl Into<Arc<[u8]>>) -> Option<Self> {
        let rgba: Arc<[u8]> = rgba.into();
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if width == 0 || height == 0 || rgba.len() != expected {
            return None;
        }
        let id = hash_image_content(width, height, &rgba);
        Some(Self {
            id,
            width,
            height,
            rgba,
        })
    }

    /// Tạo icon đơn sắc từ mặt nạ alpha 8-bit (`alpha.len() == width * height`),
    /// lưu dưới dạng trắng `(255, 255, 255, a)` để user tự do nhuộm màu bằng `tint` khi vẽ!
    pub fn from_alpha_mask(width: u32, height: u32, alpha: &[u8]) -> Option<Self> {
        let expected = (width as usize).checked_mul(height as usize)?;
        if width == 0 || height == 0 || alpha.len() != expected {
            return None;
        }
        let mut rgba = Vec::with_capacity(expected * 4);
        for &a in alpha {
            rgba.extend_from_slice(&[255, 255, 255, a]);
        }
        Self::from_rgba8(width, height, rgba)
    }

    #[inline]
    pub const fn id(&self) -> ImageId {
        self.id
    }

    #[inline]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[inline]
    pub const fn height(&self) -> u32 {
        self.height
    }

    #[inline]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

fn hash_image_content(width: u32, height: u32, rgba: &[u8]) -> ImageId {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in width.to_le_bytes().into_iter().chain(height.to_le_bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for &b in rgba {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    ImageId(h)
}
