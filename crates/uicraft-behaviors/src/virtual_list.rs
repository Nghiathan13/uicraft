//! Behavior `VariableHeightVirtualizer`: Ảo hóa danh sách có chiều cao dòng thay đổi động
//! bằng cây Fenwick (Binary Indexed Tree) $O(\log N)$ với 0 dependency.
//!
//! - Cập nhật chiều cao 1 mục (`set_height`): $O(\log N)$
//! - Tính tọa độ `offset_of(index)`: $O(\log N)$
//! - Tìm chỉ số mục tại tọa độ cuộn `index_at_offset(y)` (binary lifting): $O(\log N)$
//! - Tính cửa sổ hiển thị `visible_range(scroll_y, viewport_height, overscan)`: $O(\log N)$
//!
//! Spec: W3C WAI-ARIA 1.2 (Feed / List Virtualization) + Fenwick Prefix-Sum Indexing

use std::ops::Range;

/// Bố cục dọc đã tính sẵn cho một mục đang hiển thị trong viewport ảo hóa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualItemLayout {
    pub index: usize,
    pub offset: f64,
    pub height: f64,
}

/// Bộ ảo hóa danh sách chiều cao biến thiên dựa trên Fenwick Tree (1-indexed nội bộ).
#[derive(Debug, Clone)]
pub struct VariableHeightVirtualizer {
    heights: Vec<f64>,
    /// Fenwick tree (`len = heights.len() + 1`, index `0` bỏ trống).
    bit: Vec<f64>,
    total_height: f64,
}

impl VariableHeightVirtualizer {
    /// Khởi tạo $O(N)$ từ danh sách chiều cao từng mục (giá trị âm được kẹp về `0.0`).
    pub fn new(heights: Vec<f64>) -> Self {
        let n = heights.len();
        let mut clean = Vec::with_capacity(n);
        let mut total = 0.0_f64;
        for h in heights {
            let v = if h.is_finite() && h > 0.0 { h } else { 0.0 };
            clean.push(v);
            total += v;
        }
        let mut bit = vec![0.0_f64; n + 1];
        for i in 1..=n {
            bit[i] += clean[i - 1];
            let parent = i + (i & i.wrapping_neg());
            if parent <= n {
                bit[parent] += bit[i];
            }
        }
        Self {
            heights: clean,
            bit,
            total_height: total,
        }
    }

    /// Khởi tạo $O(N)$ cho `count` mục với chiều cao ước lượng ban đầu `default_height`.
    pub fn with_uniform(count: usize, default_height: f64) -> Self {
        let h = if default_height.is_finite() && default_height > 0.0 {
            default_height
        } else {
            0.0
        };
        Self::new(vec![h; count])
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.heights.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.heights.is_empty()
    }

    #[inline]
    pub fn total_height(&self) -> f64 {
        self.total_height
    }

    #[inline]
    pub fn height_of(&self, index: usize) -> f64 {
        self.heights.get(index).copied().unwrap_or(0.0)
    }

    /// Cập nhật chiều cao thật sau khi đo cho mục `index` trong $O(\log N)$.
    /// Trả về độ lệch `delta = new_height - old_height`.
    pub fn set_height(&mut self, index: usize, new_height: f64) -> f64 {
        if index >= self.heights.len() {
            return 0.0;
        }
        let clean = if new_height.is_finite() && new_height > 0.0 {
            new_height
        } else {
            0.0
        };
        let old = self.heights[index];
        let delta = clean - old;
        if delta == 0.0 {
            return 0.0;
        }
        self.heights[index] = clean;
        self.total_height = (self.total_height + delta).max(0.0);
        self.bit_add(index + 1, delta);
        delta
    }

    /// Thêm 1 mục mới vào cuối danh sách trong $O(\log N)$.
    pub fn push(&mut self, height: f64) {
        let clean = if height.is_finite() && height > 0.0 {
            height
        } else {
            0.0
        };
        let new_idx = self.heights.len();
        self.heights.push(clean);
        self.total_height += clean;

        // Tính tổng nhánh con Fenwick cho vị trí 1-based `n = new_idx + 1`.
        let n = new_idx + 1;
        let lowbit = n & n.wrapping_neg();
        let mut sum = clean;
        let mut child = 1usize;
        while child < lowbit {
            sum += self.bit[n - child];
            child <<= 1;
        }
        self.bit.push(sum);
    }

    /// Tọa độ đỉnh (prefix sum của `0..index`) trong $O(\log N)$.
    pub fn offset_of(&self, index: usize) -> f64 {
        let count = index.min(self.heights.len());
        if count == 0 {
            return 0.0;
        }
        if count == self.heights.len() {
            return self.total_height;
        }
        let mut i = count;
        let mut sum = 0.0_f64;
        while i > 0 {
            sum += self.bit[i];
            i &= i - 1;
        }
        sum
    }

    /// Tìm chỉ số mục đầu tiên có đáy (`offset + height`) lớn hơn `y` bằng Fenwick binary lifting $O(\log N)$.
    /// - `y <= 0.0` → `0`
    /// - `y >= total_height` → `self.len()`
    pub fn index_at_offset(&self, y: f64) -> usize {
        let n = self.heights.len();
        if n == 0 || y <= 0.0 {
            return 0;
        }
        if y >= self.total_height {
            return n;
        }

        // Tìm lũy thừa 2 lớn nhất <= n
        let mut step = 1usize << (usize::BITS - 1 - n.leading_zeros());
        let mut pos = 0usize;
        let mut acc = 0.0_f64;
        while step > 0 {
            let next = pos + step;
            if next <= n && acc + self.bit[next] <= y {
                acc += self.bit[next];
                pos = next;
            }
            step >>= 1;
        }
        pos.min(n)
    }

    /// Tính dải chỉ số cần dựng trong khung nhìn `[scroll_y, scroll_y + viewport_height]` kèm `overscan` ($O(\log N)$).
    pub fn visible_range(
        &self,
        scroll_y: f64,
        viewport_height: f64,
        overscan: usize,
    ) -> Range<usize> {
        let n = self.heights.len();
        if n == 0 || viewport_height <= 0.0 {
            return 0..0;
        }
        let clamped_y = scroll_y.max(0.0);
        let first = self.index_at_offset(clamped_y).min(n.saturating_sub(1));
        let last_exclusive = (self.index_at_offset(clamped_y + viewport_height) + 1).min(n);
        let start = first.saturating_sub(overscan);
        let end = (last_exclusive + overscan).min(n);
        start..end
    }

    /// Trả về danh sách `(index, offset, height)` cho mọi mục trong `visible_range` (chỉ gọi `offset_of` 1 lần!).
    pub fn visible_items(
        &self,
        scroll_y: f64,
        viewport_height: f64,
        overscan: usize,
    ) -> Vec<VirtualItemLayout> {
        let range = self.visible_range(scroll_y, viewport_height, overscan);
        let mut out = Vec::with_capacity(range.len());
        self.visible_items_into(scroll_y, viewport_height, overscan, &mut out);
        out
    }

    /// Phiên bản zero-alloc ghi trực tiếp vào buffer `out` tái sử dụng.
    pub fn visible_items_into(
        &self,
        scroll_y: f64,
        viewport_height: f64,
        overscan: usize,
        out: &mut Vec<VirtualItemLayout>,
    ) {
        out.clear();
        let range = self.visible_range(scroll_y, viewport_height, overscan);
        if range.is_empty() {
            return;
        }
        let mut offset = self.offset_of(range.start);
        for index in range {
            let height = self.heights[index];
            out.push(VirtualItemLayout {
                index,
                offset,
                height,
            });
            offset += height;
        }
    }

    fn bit_add(&mut self, mut idx: usize, delta: f64) {
        let n = self.heights.len();
        while idx <= n {
            self.bit[idx] += delta;
            idx += idx & idx.wrapping_neg();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fenwick_matches_bruteforce_across_variable_heights_and_mutations() {
        let mut raw: Vec<f64> = (0..500)
            .map(|i| match i % 5 {
                0 => 24.0,
                1 => 42.5,
                2 => 18.0,
                3 => 96.0,
                _ => 33.25,
            })
            .collect();
        let mut virt = VariableHeightVirtualizer::new(raw.clone());

        let check_all = |raw: &[f64], virt: &VariableHeightVirtualizer| {
            let mut prefix = 0.0_f64;
            for (i, &h) in raw.iter().enumerate() {
                assert!(
                    (virt.offset_of(i) - prefix).abs() < 1e-6,
                    "offset_of({i}) mismatch: got {}, expected {prefix}",
                    virt.offset_of(i)
                );
                assert_eq!(virt.height_of(i), h);
                let mid = prefix + h * 0.5;
                assert_eq!(
                    virt.index_at_offset(mid),
                    i,
                    "index_at_offset({mid}) phải trả về {i}"
                );
                prefix += h;
            }
            assert!((virt.total_height() - prefix).abs() < 1e-6);
            assert_eq!(virt.offset_of(raw.len()), virt.total_height());
            assert_eq!(virt.index_at_offset(prefix + 10.0), raw.len());
        };

        check_all(&raw, &virt);

        // Cập nhật chiều cao động ngẫu nhiên nhiều vị trí
        for &(idx, new_h) in &[(0, 120.0), (17, 12.0), (255, 210.5), (499, 64.0)] {
            let delta = virt.set_height(idx, new_h);
            assert!((delta - (new_h - raw[idx])).abs() < 1e-9);
            raw[idx] = new_h;
        }
        check_all(&raw, &virt);

        // Push thêm mục mới
        for extra in [50.0, 15.0, 88.0, 31.0] {
            virt.push(extra);
            raw.push(extra);
        }
        check_all(&raw, &virt);
    }

    #[test]
    fn virtualizes_100k_variable_height_rows_in_log_time() {
        let heights: Vec<f64> = (0..100_000)
            .map(|i| 28.0 + ((i * 17) % 64) as f64)
            .collect();
        let virt = VariableHeightVirtualizer::new(heights);
        assert_eq!(virt.len(), 100_000);

        let mid_scroll = virt.offset_of(50_000);
        let range = virt.visible_range(mid_scroll, 600.0, 2);
        assert!(range.start <= 50_000 && range.end > 50_000);
        assert!(
            range.len() < 40,
            "100k dòng trên viewport 600px chỉ nên dựng <40 dòng, thực tế={}",
            range.len()
        );

        let items = virt.visible_items(mid_scroll, 600.0, 2);
        assert_eq!(items.len(), range.len());
        for pair in items.windows(2) {
            assert!((pair[0].offset + pair[0].height - pair[1].offset).abs() < 1e-6);
        }
    }
}
