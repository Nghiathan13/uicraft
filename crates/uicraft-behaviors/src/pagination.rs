//! Hành vi `PaginationModel` thuần toán học (0 dependencies) cho phân trang danh sách / bảng dữ liệu.
//!
//! Spec: Material Design / Ark UI Pagination Ellipsis Algorithm
//!
//! Sinh danh sách trang 1-based kèm dấu rút gọn thông minh (`...`) theo chuẩn Material / Radix / AntD:
//! - Không bao giờ hiển thị `Ellipsis` nếu giữa 2 đầu chỉ khuyết đúng 1 trang (vd luôn hiện `[1, 2, 3, 4, 5]`
//!   thay vì `[1, …, 3, 4, 5]`).
//! - Tự động clamp `current_page` an toàn khi `total_pages` thay đổi (kể cả `total_pages == 0`).

/// Một mục hiển thị trên thanh phân trang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaginationItem {
    /// Số trang (1-based: `1..=total_pages`).
    Page(usize),
    /// Dấu rút gọn `...` đại diện cho nhiều trang ẩn ở giữa.
    Ellipsis,
}

/// Bộ máy quản lý trạng thái phân trang thuần logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaginationModel {
    total_pages: usize,
    current_page: usize,
    sibling_count: usize,
    boundary_count: usize,
}

impl PaginationModel {
    /// Tạo `PaginationModel` với mặc định `sibling_count = 1`, `boundary_count = 1`.
    pub fn new(total_pages: usize, initial_page: usize) -> Self {
        Self::with_options(total_pages, initial_page, 1, 1)
    }

    pub fn with_options(
        total_pages: usize,
        initial_page: usize,
        sibling_count: usize,
        boundary_count: usize,
    ) -> Self {
        let current_page = if total_pages == 0 {
            0
        } else {
            initial_page.clamp(1, total_pages)
        };
        Self {
            total_pages,
            current_page,
            sibling_count,
            boundary_count,
        }
    }

    pub const fn total_pages(&self) -> usize {
        self.total_pages
    }

    /// Trang hiện tại (1-based; trả `0` nếu `total_pages == 0`).
    pub const fn current_page(&self) -> usize {
        self.current_page
    }

    pub const fn sibling_count(&self) -> usize {
        self.sibling_count
    }

    pub const fn boundary_count(&self) -> usize {
        self.boundary_count
    }

    pub const fn can_prev(&self) -> bool {
        self.total_pages > 0 && self.current_page > 1
    }

    pub const fn can_next(&self) -> bool {
        self.total_pages > 0 && self.current_page < self.total_pages
    }

    /// Chuyển tới trang `page` (tự clamp về `1..=total_pages`). Trả `true` nếu trang thực sự thay đổi.
    pub fn set_page(&mut self, page: usize) -> bool {
        if self.total_pages == 0 {
            return false;
        }
        let clamped = page.clamp(1, self.total_pages);
        if clamped != self.current_page {
            self.current_page = clamped;
            true
        } else {
            false
        }
    }

    /// Cập nhật tổng số trang (tự clamp `current_page` hợp lệ). Trả `true` nếu `current_page` thay đổi.
    pub fn set_total_pages(&mut self, total_pages: usize) -> bool {
        self.total_pages = total_pages;
        let next = if total_pages == 0 {
            0
        } else {
            self.current_page.clamp(1, total_pages)
        };
        if next != self.current_page {
            self.current_page = next;
            true
        } else {
            false
        }
    }

    pub fn next_page(&mut self) -> bool {
        self.set_page(self.current_page.saturating_add(1))
    }

    pub fn prev_page(&mut self) -> bool {
        self.set_page(self.current_page.saturating_sub(1))
    }

    pub fn first_page(&mut self) -> bool {
        self.set_page(1)
    }

    pub fn last_page(&mut self) -> bool {
        self.set_page(self.total_pages)
    }

    /// Tính dải các mục hiển thị (1-based [`PaginationItem::Page`] và [`PaginationItem::Ellipsis`]).
    ///
    /// Các bất biến toán học luôn đúng với mọi `(total_pages, current_page, sibling, boundary)`:
    /// - Luôn trả `vec![]` nếu `total_pages == 0`.
    /// - Mọi trang trả ra đều nghiêm ngặt tăng dần trong `1..=total_pages`.
    /// - `current_page` luôn xuất hiện trong danh sách.
    /// - Không bao giờ có 2 `Ellipsis` đứng liền kề nhau.
    /// - Không bao giờ thay thế duy nhất 1 trang bằng `Ellipsis`.
    pub fn items(&self) -> Vec<PaginationItem> {
        let total = self.total_pages;
        if total == 0 {
            return Vec::new();
        }

        let boundary = self.boundary_count.min(total);
        let sibling = self.sibling_count;
        let current = self.current_page.clamp(1, total);

        if boundary == 0 {
            let lo = current.saturating_sub(sibling).max(1);
            let hi = current.saturating_add(sibling).min(total);
            let mut out = Vec::with_capacity(hi.saturating_sub(lo) + 3);
            if lo > 2 {
                out.push(PaginationItem::Ellipsis);
            } else if lo == 2 {
                out.push(PaginationItem::Page(1));
            }
            for p in lo..=hi {
                out.push(PaginationItem::Page(p));
            }
            if total - hi > 1 {
                out.push(PaginationItem::Ellipsis);
            } else if total - hi == 1 {
                out.push(PaginationItem::Page(total));
            }
            return out;
        }

        // Nếu tổng số trang nhỏ hơn hoặc bằng số khe tối đa -> hiển thị đầy đủ không rút gọn!
        let max_slots = boundary
            .saturating_mul(2)
            .saturating_add(sibling.saturating_mul(2))
            .saturating_add(5);
        if total <= max_slots {
            return (1..=total).map(PaginationItem::Page).collect();
        }

        let start_pages_end = boundary;
        let end_pages_start = total.saturating_sub(boundary).saturating_add(1);

        let siblings_start = current
            .saturating_sub(sibling)
            .min(
                total
                    .saturating_sub(boundary)
                    .saturating_sub(sibling.saturating_mul(2))
                    .saturating_sub(1),
            )
            .max(boundary.saturating_add(2));

        let siblings_end = current
            .saturating_add(sibling)
            .max(
                boundary
                    .saturating_add(sibling.saturating_mul(2))
                    .saturating_add(2),
            )
            .min(end_pages_start.saturating_sub(2));

        let mut out = Vec::with_capacity(max_slots);

        // 1. Nhóm trang đầu (boundary)
        for p in 1..=start_pages_end {
            out.push(PaginationItem::Page(p));
        }

        // 2. Nối đầu -> siblings
        if siblings_start > start_pages_end + 2 {
            out.push(PaginationItem::Ellipsis);
        } else if start_pages_end + 1 < siblings_start {
            out.push(PaginationItem::Page(start_pages_end + 1));
        }

        // 3. Nhóm trang lân cận `current`
        let sib_lo = siblings_start.max(start_pages_end + 1);
        let sib_hi = siblings_end.min(end_pages_start.saturating_sub(1));
        for p in sib_lo..=sib_hi {
            out.push(PaginationItem::Page(p));
        }

        // 4. Nối siblings -> cuối
        if siblings_end + 2 < end_pages_start {
            out.push(PaginationItem::Ellipsis);
        } else if siblings_end + 1 < end_pages_start {
            out.push(PaginationItem::Page(end_pages_start - 1));
        }

        // 5. Nhóm trang cuối (boundary)
        let tail_start = end_pages_start.max(sib_hi + 1);
        for p in tail_start..=total {
            out.push(PaginationItem::Page(p));
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PaginationItem::{Ellipsis, Page};

    #[test]
    fn small_total_shows_all_pages_without_ellipsis() {
        let model = PaginationModel::new(7, 4);
        assert_eq!(
            model.items(),
            vec![
                Page(1),
                Page(2),
                Page(3),
                Page(4),
                Page(5),
                Page(6),
                Page(7)
            ]
        );
    }

    #[test]
    fn large_total_collapses_left_right_and_both_sides_cleanly() {
        // Đầu danh sách: [1, 2, 3, 4, 5, ..., 20]
        let mut model = PaginationModel::new(20, 1);
        assert_eq!(
            model.items(),
            vec![
                Page(1),
                Page(2),
                Page(3),
                Page(4),
                Page(5),
                Ellipsis,
                Page(20)
            ]
        );
        assert!(!model.can_prev());
        assert!(model.can_next());

        // Giữa danh sách: [1, ..., 9, 10, 11, ..., 20]
        assert!(model.set_page(10));
        assert_eq!(
            model.items(),
            vec![
                Page(1),
                Ellipsis,
                Page(9),
                Page(10),
                Page(11),
                Ellipsis,
                Page(20)
            ]
        );

        // Cuối danh sách: [1, ..., 16, 17, 18, 19, 20]
        assert!(model.last_page());
        assert_eq!(
            model.items(),
            vec![
                Page(1),
                Ellipsis,
                Page(16),
                Page(17),
                Page(18),
                Page(19),
                Page(20)
            ]
        );
        assert!(!model.can_next());
    }

    #[test]
    fn zero_pages_and_shrinking_total_clamp_safely() {
        let mut model = PaginationModel::new(0, 5);
        assert_eq!(model.current_page(), 0);
        assert!(model.items().is_empty());
        assert!(!model.next_page());
        assert!(!model.prev_page());

        assert!(model.set_total_pages(10));
        assert_eq!(model.current_page(), 1);
        assert!(model.set_page(8));
        assert!(model.set_total_pages(3));
        assert_eq!(model.current_page(), 3);
    }

    #[test]
    fn last_pages_with_no_boundary_are_safe_at_usize_max() {
        let model = PaginationModel::with_options(usize::MAX, usize::MAX, 1, 0);
        assert_eq!(
            model.items(),
            [Ellipsis, Page(usize::MAX - 1), Page(usize::MAX)]
        );
    }
}
