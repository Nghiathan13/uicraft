//! Behavior `ScrollModel` & `virtual_visible_range`:
//! Quản lý vị trí cuộn, tính kích thước thanh trượt Scrollbar, `scroll_into_view(rect)`,
//! và ảo hóa danh sách lớn (`virtual_visible_range` cho 100.000+ mục chỉ vẽ ~20 mục đang hiện).
//!
//! Spec: W3C CSSOM View Module + Virtualized Scroll Viewport

use std::ops::Range;

use crate::{Effect, NodeId, Rect, Size};

#[derive(Debug, Clone)]
pub struct ScrollModel {
    target: NodeId,
    viewport: Size,
    content: Size,
    offset_x: f64,
    offset_y: f64,
}

impl ScrollModel {
    pub fn new(target: NodeId, viewport: Size, content: Size) -> Self {
        Self {
            target,
            viewport,
            content,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }

    pub fn content(&self) -> Size {
        self.content
    }

    pub fn offset_x(&self) -> f64 {
        self.offset_x
    }

    pub fn offset_y(&self) -> f64 {
        self.offset_y
    }

    pub fn max_scroll_x(&self) -> f64 {
        (self.content.width - self.viewport.width).max(0.0)
    }

    pub fn max_scroll_y(&self) -> f64 {
        (self.content.height - self.viewport.height).max(0.0)
    }

    pub fn set_sizes(&mut self, viewport: Size, content: Size) -> Vec<Effect> {
        self.viewport = viewport;
        self.content = content;
        self.scroll_to(self.offset_x, self.offset_y)
    }

    pub fn scroll_by(&mut self, dx: f64, dy: f64) -> Vec<Effect> {
        self.scroll_to(self.offset_x + dx, self.offset_y + dy)
    }

    pub fn scroll_to(&mut self, x: f64, y: f64) -> Vec<Effect> {
        if !x.is_finite() || !y.is_finite() {
            return Vec::new();
        }
        let next_x = x.clamp(0.0, self.max_scroll_x());
        let next_y = y.clamp(0.0, self.max_scroll_y());
        if (self.offset_x - next_x).abs() < f64::EPSILON
            && (self.offset_y - next_y).abs() < f64::EPSILON
        {
            return Vec::new();
        }
        self.offset_x = next_x;
        self.offset_y = next_y;
        vec![
            Effect::ScrollChanged {
                target: self.target,
                offset_x: next_x,
                offset_y: next_y,
            },
            Effect::RequestRedraw,
        ]
    }

    /// Cuộn tối thiểu để `item_rect` (tọa độ trong hệ nội dung) hiện trọn vẹn trong `viewport`.
    pub fn scroll_into_view(&mut self, item_rect: Rect) -> Vec<Effect> {
        let mut next_x = self.offset_x;
        let mut next_y = self.offset_y;

        if item_rect.y < next_y {
            next_y = item_rect.y;
        } else if item_rect.y + item_rect.height > next_y + self.viewport.height {
            next_y = item_rect.y + item_rect.height - self.viewport.height;
        }

        if item_rect.x < next_x {
            next_x = item_rect.x;
        } else if item_rect.x + item_rect.width > next_x + self.viewport.width {
            next_x = item_rect.x + item_rect.width - self.viewport.width;
        }

        self.scroll_to(next_x, next_y)
    }

    /// Tính `(thumb_offset, thumb_length)` cho thanh cuộn dọc trên đường ray `track_length`.
    /// Trả `None` nếu nội dung không tràn khỏi viewport.
    pub fn vertical_thumb(&self, track_length: f64, min_thumb: f64) -> Option<(f64, f64)> {
        let max_y = self.max_scroll_y();
        if max_y <= 0.0 || self.content.height <= 0.0 || track_length <= 0.0 {
            return None;
        }
        let ratio = (self.viewport.height / self.content.height).clamp(0.0, 1.0);
        let thumb_len = (track_length * ratio).clamp(min_thumb.min(track_length), track_length);
        let travel = (track_length - thumb_len).max(0.0);
        let thumb_offset = (self.offset_y / max_y) * travel;
        Some((thumb_offset, thumb_len))
    }

    /// Chuyển độ dịch chuyển kéo chuột `delta_thumb` trên thanh cuộn dọc sang cuộn nội dung.
    pub fn drag_vertical_thumb(
        &mut self,
        delta_thumb: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        let Some((_, thumb_len)) = self.vertical_thumb(track_length, min_thumb) else {
            return Vec::new();
        };
        let travel = (track_length - thumb_len).max(1.0);
        let content_delta = (delta_thumb / travel) * self.max_scroll_y();
        self.scroll_by(0.0, content_delta)
    }

    /// Scroll to the position of the thumb's top edge within its track.
    pub fn scroll_vertical_thumb_to(
        &mut self,
        thumb_offset: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        if !thumb_offset.is_finite() {
            return Vec::new();
        }
        let Some((_, thumb_len)) = self.vertical_thumb(track_length, min_thumb) else {
            return Vec::new();
        };
        let travel = track_length - thumb_len;
        if travel <= 0.0 {
            return Vec::new();
        }
        self.scroll_to(self.offset_x, thumb_offset / travel * self.max_scroll_y())
    }

    /// Tính `(thumb_offset, thumb_length)` cho thanh cuộn ngang trên đường ray `track_length`.
    /// Trả `None` nếu nội dung không tràn khỏi viewport theo chiều ngang.
    pub fn horizontal_thumb(&self, track_length: f64, min_thumb: f64) -> Option<(f64, f64)> {
        let max_x = self.max_scroll_x();
        if max_x <= 0.0
            || self.content.width <= 0.0
            || !track_length.is_finite()
            || track_length <= 0.0
        {
            return None;
        }
        let ratio = (self.viewport.width / self.content.width).clamp(0.0, 1.0);
        let min_len = if min_thumb.is_finite() {
            min_thumb.max(0.0)
        } else {
            0.0
        };
        let thumb_len = (track_length * ratio).clamp(min_len.min(track_length), track_length);
        let travel = (track_length - thumb_len).max(0.0);
        let thumb_offset = (self.offset_x / max_x) * travel;
        Some((thumb_offset, thumb_len))
    }

    /// Chuyển độ dịch chuyển kéo chuột `delta_thumb` trên thanh cuộn ngang sang cuộn nội dung.
    pub fn drag_horizontal_thumb(
        &mut self,
        delta_thumb: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        let Some((_, thumb_len)) = self.horizontal_thumb(track_length, min_thumb) else {
            return Vec::new();
        };
        let travel = (track_length - thumb_len).max(1.0);
        let content_delta = (delta_thumb / travel) * self.max_scroll_x();
        self.scroll_by(content_delta, 0.0)
    }

    /// Scroll to the position of the horizontal thumb's left edge within its track.
    pub fn scroll_horizontal_thumb_to(
        &mut self,
        thumb_offset: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        if !thumb_offset.is_finite() {
            return Vec::new();
        }
        let Some((_, thumb_len)) = self.horizontal_thumb(track_length, min_thumb) else {
            return Vec::new();
        };
        let travel = track_length - thumb_len;
        if travel <= 0.0 {
            return Vec::new();
        }
        self.scroll_to(thumb_offset / travel * self.max_scroll_x(), self.offset_y)
    }
}

/// Ảo hóa danh sách (Virtualization): Tính đúng khoảng chỉ số mục cần vẽ trong khung nhìn
/// kèm vùng đệm `overscan` (vd danh sách 100.000 dòng chỉ cần vẽ ~15 dòng!).
pub fn virtual_visible_range(
    total_items: usize,
    item_height: f64,
    scroll_y: f64,
    viewport_height: f64,
    overscan: usize,
) -> Range<usize> {
    if total_items == 0 || item_height <= 0.0 || viewport_height <= 0.0 {
        return 0..0;
    }
    let first = (scroll_y.max(0.0) / item_height).floor() as usize;
    let visible_count = (viewport_height / item_height).ceil() as usize + 1;
    let start = first.saturating_sub(overscan).min(total_items);
    let end = (first + visible_count + overscan).min(total_items);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_into_view_and_thumb_calculation() {
        let mut s = ScrollModel::new(
            NodeId(1),
            Size {
                width: 400.0,
                height: 200.0,
            },
            Size {
                width: 400.0,
                height: 1000.0,
            },
        );
        assert_eq!(s.max_scroll_y(), 800.0);

        // Mục nằm ở y=350..390 -> phải cuộn xuống y=190 để thấy trọn vẹn.
        s.scroll_into_view(Rect {
            x: 0.0,
            y: 350.0,
            width: 400.0,
            height: 40.0,
        });
        assert_eq!(s.offset_y(), 190.0);

        // Thumb trên ray 200px: tỷ lệ 200/1000 = 20% -> dài 40px.
        let (thumb_y, thumb_h) = s.vertical_thumb(200.0, 24.0).unwrap();
        assert_eq!(thumb_h, 40.0);
        assert!((thumb_y - (190.0 / 800.0) * 160.0).abs() < 0.001);
    }

    #[test]
    fn virtualizes_100k_items_into_small_window() {
        let range = virtual_visible_range(100_000, 40.0, 40_000.0, 400.0, 2);
        // 40_000 / 40 = index 1000, hiển thị 10 + 1 mục + overscan 2 mỗi đầu.
        assert_eq!(range, 998..1013);
        assert_eq!(range.len(), 15);
    }

    #[test]
    fn horizontal_thumb_helpers_and_non_finite_guards() {
        let mut s = ScrollModel::new(
            NodeId(1),
            Size {
                width: 200.0,
                height: 150.0,
            },
            Size {
                width: 1000.0,
                height: 150.0,
            },
        );
        assert_eq!(s.content().width, 1000.0);
        assert_eq!(s.max_scroll_x(), 800.0);
        assert!(s.vertical_thumb(150.0, 24.0).is_none());

        // Non-finite inputs are safely ignored.
        assert!(s.scroll_to(f64::NAN, 0.0).is_empty());
        assert!(s.scroll_to(0.0, f64::INFINITY).is_empty());
        assert!(s.scroll_by(f64::NEG_INFINITY, 0.0).is_empty());
        assert_eq!(s.offset_x(), 0.0);

        let (offset, len) = s.horizontal_thumb(200.0, 24.0).unwrap();
        assert_eq!(offset, 0.0);
        assert_eq!(len, 40.0); // 200 / 1000 * 200 = 40

        // Dragging 40px along travel 160px moves content by 200px.
        let eff = s.drag_horizontal_thumb(40.0, 200.0, 24.0);
        assert!(!eff.is_empty());
        assert!((s.offset_x() - 200.0).abs() < 1e-6);

        // Jumping thumb to end of travel (160px) scrolls to max_scroll_x (800px).
        s.scroll_horizontal_thumb_to(160.0, 200.0, 24.0);
        assert!((s.offset_x() - 800.0).abs() < 1e-6);
    }
}
