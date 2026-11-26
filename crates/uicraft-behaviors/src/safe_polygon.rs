//! Hành vi `SafePolygon` (Hover Triangle / Hành lang an toàn) chuẩn Floating UI / Radix / Ariakit
//! (0 dependencies, thuần hình học 2D $O(1)$ không cấp phát bộ nhớ!).
//!
//! Spec: Amazon Mega-Menu + Floating UI `safePolygon` + Radix Hover Corridor
//!
//! Khi người dùng mở Submenu hoặc HoverCard rồi lia chuột chéo từ mục cha (`trigger`) sang bảng con
//! (`target`), chuột tạm thời đi qua các mục khác ở bên cạnh. `SafePolygon` tạo một vùng tam giác
//! nối điểm xuất phát (`exit_point`, có đệm `buffer_px`) tới 2 góc đối diện của `target` để giữ
//! Submenu/HoverCard mở yên ổn trong suốt hành trình di chuyển hợp lệ.

use crate::{Point, Rect};

/// Kết quả đánh giá vị trí con trỏ so với hành lang an toàn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafePolygonHit {
    /// Con trỏ đã đi vào bên trong bảng đích (`target_rect`) — có thể tắt hành lang tạm.
    EnteredTarget,
    /// Con trỏ vẫn đang nằm trên phần tử kích hoạt gốc (`trigger_rect`).
    InsideTrigger,
    /// Con trỏ đang di chuyển bên trong tam giác an toàn hướng tới `target_rect`.
    InsideCorridor,
    /// Con trỏ đã thoát ra khỏi hành lang (hoặc đi ngược hướng) — nên đóng Submenu / HoverCard!
    Outside,
}

/// Hành lang tam giác an toàn giữa 1 `trigger_rect` và 1 `target_rect` (Submenu / HoverCard).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafePolygon {
    trigger: Rect,
    target: Rect,
    /// Đỉnh xuất phát khi chuột rời `trigger` (cập nhật dần khi tiến gần `target` để thu hẹp tự nhiên).
    apex: Point,
    /// Đệm nhỏ quanh đỉnh và mép bảng (mặc định `4.0` logical px) để tránh rớt biên khi lắc tay nhẹ.
    buffer: f64,
    /// Khoảng cách bình phương gần nhất từng đạt tới tâm `target` (phát hiện nếu đi lùi quá xa).
    best_dist_sq: f64,
    /// Ngưỡng đi lùi tối đa (logical px) trước khi coi là người dùng đã đổi ý rời đi.
    max_retreat: f64,
}

impl SafePolygon {
    pub fn new(trigger: Rect, target: Rect, exit_point: Point) -> Self {
        Self::with_options(trigger, target, exit_point, 4.0, 24.0)
    }

    pub fn with_options(
        trigger: Rect,
        target: Rect,
        exit_point: Point,
        buffer: f64,
        max_retreat: f64,
    ) -> Self {
        let buffer = buffer.max(0.0);
        let max_retreat = max_retreat.max(0.0);
        let best_dist_sq = dist_sq_to_rect(exit_point, target);
        Self {
            trigger,
            target,
            apex: exit_point,
            buffer,
            best_dist_sq,
            max_retreat,
        }
    }

    pub const fn apex(&self) -> Point {
        self.apex
    }

    pub const fn target(&self) -> Rect {
        self.target
    }

    /// Kiểm tra vị trí con trỏ `point` có nằm trong vùng an toàn không (không đổi trạng thái nội bộ).
    pub fn contains(&self, point: Point) -> bool {
        if self.target.contains(point) || self.trigger.contains(point) {
            return true;
        }
        let (a, b, c) = self.triangle_vertices();
        point_in_triangle(point, a, b, c)
    }

    /// Đánh giá vị trí con trỏ mới khi chuột di chuyển và cập nhật tiến độ tiếp cận `target`.
    pub fn evaluate(&mut self, point: Point) -> SafePolygonHit {
        if self.target.contains(point) {
            self.best_dist_sq = 0.0;
            return SafePolygonHit::EnteredTarget;
        }
        if self.trigger.contains(point) {
            return SafePolygonHit::InsideTrigger;
        }

        let (a, b, c) = self.triangle_vertices();
        if !point_in_triangle(point, a, b, c) {
            return SafePolygonHit::Outside;
        }

        let d_sq = dist_sq_to_rect(point, self.target);
        let best_d = self.best_dist_sq.sqrt();
        let curr_d = d_sq.sqrt();
        if curr_d > best_d + self.max_retreat {
            return SafePolygonHit::Outside;
        }
        if d_sq < self.best_dist_sq {
            self.best_dist_sq = d_sq;
        }

        SafePolygonHit::InsideCorridor
    }

    /// Tính 3 đỉnh tam giác `(apex_buffered, corner_1, corner_2)` dựa theo phía tương đối của `target`
    /// so với `apex`. Cạnh đáy tam giác luôn áp sát đúng biên `target` (không bao giờ tạo khe hở!)
    /// và chỉ nới `pad` theo chiều vuông góc hướng tiếp cận để chống rớt biên khi lắc tay nhẹ.
    pub fn triangle_vertices(&self) -> (Point, Point, Point) {
        let t = self.target;
        let pad = self.buffer;
        let left = t.x;
        let right = t.x + t.width;
        let top = t.y;
        let bottom = t.y + t.height;
        let p = self.apex;

        if p.x < left {
            // Target nằm bên PHẢI của apex (Submenu mở sang phải)
            let apex = Point {
                x: p.x - pad,
                y: p.y,
            };
            if p.y < top {
                (
                    apex,
                    Point { x: right, y: top },
                    Point { x: left, y: bottom },
                )
            } else if p.y > bottom {
                (
                    apex,
                    Point { x: left, y: top },
                    Point {
                        x: right,
                        y: bottom,
                    },
                )
            } else {
                (
                    apex,
                    Point {
                        x: left,
                        y: top - pad,
                    },
                    Point {
                        x: left,
                        y: bottom + pad,
                    },
                )
            }
        } else if p.x > right {
            // Target nằm bên TRÁI của apex (Submenu lật sang trái)
            let apex = Point {
                x: p.x + pad,
                y: p.y,
            };
            if p.y < top {
                (
                    apex,
                    Point { x: left, y: top },
                    Point {
                        x: right,
                        y: bottom,
                    },
                )
            } else if p.y > bottom {
                (
                    apex,
                    Point { x: right, y: top },
                    Point { x: left, y: bottom },
                )
            } else {
                (
                    apex,
                    Point {
                        x: right,
                        y: top - pad,
                    },
                    Point {
                        x: right,
                        y: bottom + pad,
                    },
                )
            }
        } else if p.y < top {
            // Target nằm bên DƯỚI apex (Dropdown / HoverCard mở xuống)
            let apex = Point {
                x: p.x,
                y: p.y - pad,
            };
            (
                apex,
                Point {
                    x: left - pad,
                    y: top,
                },
                Point {
                    x: right + pad,
                    y: top,
                },
            )
        } else {
            // Target nằm bên TRÊN apex (HoverCard mở lên trên)
            let apex = Point {
                x: p.x,
                y: p.y + pad,
            };
            (
                apex,
                Point {
                    x: left - pad,
                    y: bottom,
                },
                Point {
                    x: right + pad,
                    y: bottom,
                },
            )
        }
    }
}

#[inline]
fn cross2d(o: Point, a: Point, b: Point) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

#[inline]
fn point_in_triangle(p: Point, a: Point, b: Point, c: Point) -> bool {
    let d1 = cross2d(a, b, p);
    let d2 = cross2d(b, c, p);
    let d3 = cross2d(c, a, p);

    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

#[inline]
fn dist_sq_to_rect(p: Point, r: Rect) -> f64 {
    let cx = p.x.clamp(r.x, r.x + r.width);
    let cy = p.y.clamp(r.y, r.y + r.height);
    let dx = p.x - cx;
    let dy = p.y - cy;
    dx * dx + dy * dy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_move_from_menu_item_to_right_submenu_stays_safe() {
        let trigger = Rect {
            x: 0.0,
            y: 40.0,
            width: 120.0,
            height: 30.0,
        };
        let submenu = Rect {
            x: 130.0,
            y: 20.0,
            width: 160.0,
            height: 180.0,
        };
        let mut poly = SafePolygon::new(trigger, submenu, Point { x: 100.0, y: 55.0 });

        // Lia chuột chéo xuống dưới qua mục menu kế bên (y=90) vẫn nằm trong hành lang!
        assert_eq!(
            poly.evaluate(Point { x: 118.0, y: 90.0 }),
            SafePolygonHit::InsideCorridor
        );
        // Vào tới submenu -> EnteredTarget
        assert_eq!(
            poly.evaluate(Point { x: 145.0, y: 120.0 }),
            SafePolygonHit::EnteredTarget
        );
    }

    #[test]
    fn moving_straight_down_outside_corridor_closes_submenu() {
        let trigger = Rect {
            x: 0.0,
            y: 40.0,
            width: 120.0,
            height: 30.0,
        };
        let submenu = Rect {
            x: 130.0,
            y: 20.0,
            width: 160.0,
            height: 180.0,
        };
        let mut poly = SafePolygon::new(trigger, submenu, Point { x: 100.0, y: 55.0 });

        // Di chuyển sang trái / đi xuống xa ngoài tam giác -> Outside
        assert_eq!(
            poly.evaluate(Point { x: 40.0, y: 110.0 }),
            SafePolygonHit::Outside
        );
    }

    #[test]
    fn works_for_bottom_hovercard_and_retreat_detection() {
        let trigger = Rect {
            x: 100.0,
            y: 20.0,
            width: 80.0,
            height: 24.0,
        };
        let card = Rect {
            x: 60.0,
            y: 60.0,
            width: 200.0,
            height: 120.0,
        };
        let mut poly =
            SafePolygon::with_options(trigger, card, Point { x: 140.0, y: 44.0 }, 4.0, 5.0);

        assert_eq!(
            poly.evaluate(Point { x: 150.0, y: 55.0 }),
            SafePolygonHit::InsideCorridor
        );
        // Lùi ngược trở lại > max_retreat (5px) về gần apex -> Outside
        assert_eq!(
            poly.evaluate(Point { x: 140.0, y: 46.0 }),
            SafePolygonHit::Outside
        );
    }
}
