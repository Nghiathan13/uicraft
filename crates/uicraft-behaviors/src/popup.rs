//! Behavior `PopupPlacement`: Tính toán vị trí nổi cho Menu / Popover / Tooltip thuần toán học.
//! Không cần DOM — chỉ cần `anchor: Rect`, `popup_size: Size` và `viewport: Size` (Logical pixels).
//! Hỗ trợ tự động lật (flip) khi chạm mép dưới/trên và trượt chống tràn (clamp) ở mép trái/phải.
//!
//! Spec: Floating UI (`flip`/`shift`/`arrow`) + W3C CSS Anchor Positioning

use crate::{Rect, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupSide {
    Bottom,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupAlign {
    Start,
    End,
}

#[derive(Debug, Clone, Copy)]
pub struct PopupOptions {
    pub preferred_side: PopupSide,
    pub align: PopupAlign,
    /// Khoảng hở giữa nút trigger và popup.
    pub offset: f64,
    /// Lề an toàn cách mép cửa sổ.
    pub viewport_padding: f64,
    /// Khoảng lề tối thiểu từ 2 góc trái/phải của popup dành cho mũi tên (`arrow_offset`),
    /// theo chuẩn Floating UI `arrow({ padding })` để mũi tên không đè lên góc bo tròn.
    pub arrow_padding: f64,
}

impl Default for PopupOptions {
    fn default() -> Self {
        Self {
            preferred_side: PopupSide::Bottom,
            align: PopupAlign::Start,
            offset: 6.0,
            viewport_padding: 12.0,
            arrow_padding: 8.0,
        }
    }
}

impl PopupOptions {
    pub const fn with_side(mut self, side: PopupSide) -> Self {
        self.preferred_side = side;
        self
    }

    pub const fn with_align(mut self, align: PopupAlign) -> Self {
        self.align = align;
        self
    }

    pub const fn with_offset(mut self, offset: f64) -> Self {
        self.offset = offset;
        self
    }

    pub const fn with_viewport_padding(mut self, viewport_padding: f64) -> Self {
        self.viewport_padding = viewport_padding;
        self
    }

    pub const fn with_arrow_padding(mut self, arrow_padding: f64) -> Self {
        self.arrow_padding = arrow_padding;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupPosition {
    pub rect: Rect,
    pub side: PopupSide,
    /// Tọa độ ngang tương đối (so với `rect.x`) của mũi tên chỉ vào tâm ngang của `anchor`,
    /// đã được kẹp an toàn trong `[arrow_padding, rect.width - arrow_padding]` sau khi `flip`/`shift`.
    /// Trả `None` nếu `popup_size.width <= 0.0`.
    pub arrow_offset: Option<f64>,
}

/// Tính tọa độ `Rect` tối ưu cho popup sao cho bám sát `anchor` và không bị cắt ngoài `viewport`.
pub fn compute_popup_position(
    anchor: Rect,
    popup_size: Size,
    viewport: Size,
    options: PopupOptions,
) -> PopupPosition {
    let pad = options.viewport_padding;

    // 1. Tính không gian trống ở phía dưới và phía trên nút trigger.
    let space_below = viewport.height - pad - (anchor.y + anchor.height + options.offset);
    let space_above = anchor.y - options.offset - pad;

    let fits_below = space_below >= popup_size.height;
    let fits_above = space_above >= popup_size.height;

    let side = match options.preferred_side {
        PopupSide::Bottom => {
            if fits_below || space_below >= space_above {
                PopupSide::Bottom
            } else {
                PopupSide::Top
            }
        }
        PopupSide::Top => {
            if fits_above || space_above >= space_below {
                PopupSide::Top
            } else {
                PopupSide::Bottom
            }
        }
    };

    let raw_y = match side {
        PopupSide::Bottom => anchor.y + anchor.height + options.offset,
        PopupSide::Top => anchor.y - options.offset - popup_size.height,
    };

    let raw_x = match options.align {
        PopupAlign::Start => anchor.x,
        PopupAlign::End => anchor.x + anchor.width - popup_size.width,
    };

    // 2. Chống tràn mép cửa sổ (shift / clamp).
    let max_x = (viewport.width - pad - popup_size.width).max(pad);
    let max_y = (viewport.height - pad - popup_size.height).max(pad);

    let x = raw_x.clamp(pad, max_x);
    let y = raw_y.clamp(pad, max_y);

    // 3. Tính vị trí mũi tên bám tâm ngang của anchor và kẹp trong [arrow_padding, width - arrow_padding].
    let arrow_offset = if popup_size.width > 0.0 {
        let anchor_center_x = anchor.x + anchor.width * 0.5;
        let raw_arrow = anchor_center_x - x;
        let arrow_pad = if options.arrow_padding.is_finite() {
            options.arrow_padding.max(0.0)
        } else {
            0.0
        };
        if arrow_pad * 2.0 >= popup_size.width {
            Some(popup_size.width * 0.5)
        } else {
            Some(raw_arrow.clamp(arrow_pad, popup_size.width - arrow_pad))
        }
    } else {
        None
    };

    PopupPosition {
        rect: Rect {
            x,
            y,
            width: popup_size.width,
            height: popup_size.height,
        },
        side,
        arrow_offset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_below_when_space_is_available() {
        let anchor = Rect {
            x: 100.0,
            y: 100.0,
            width: 180.0,
            height: 40.0,
        };
        let pos = compute_popup_position(
            anchor,
            Size {
                width: 220.0,
                height: 200.0,
            },
            Size {
                width: 900.0,
                height: 600.0,
            },
            PopupOptions::default(),
        );
        assert_eq!(pos.side, PopupSide::Bottom);
        assert_eq!(pos.rect.x, 100.0);
        assert_eq!(pos.rect.y, 146.0);
    }

    #[test]
    fn flips_to_top_when_near_bottom_edge() {
        let anchor = Rect {
            x: 100.0,
            y: 450.0,
            width: 180.0,
            height: 40.0,
        };
        let pos = compute_popup_position(
            anchor,
            Size {
                width: 220.0,
                height: 200.0,
            },
            Size {
                width: 900.0,
                height: 550.0,
            },
            PopupOptions::default(),
        );
        assert_eq!(pos.side, PopupSide::Top);
        assert_eq!(pos.rect.y, 450.0 - 6.0 - 200.0);
    }

    #[test]
    fn clamps_horizontally_when_overflowing_right_edge() {
        let anchor = Rect {
            x: 750.0,
            y: 100.0,
            width: 120.0,
            height: 40.0,
        };
        let pos = compute_popup_position(
            anchor,
            Size {
                width: 240.0,
                height: 150.0,
            },
            Size {
                width: 900.0,
                height: 600.0,
            },
            PopupOptions::default(),
        );
        // 900 - 12 (padding) - 240 = 648
        assert_eq!(pos.rect.x, 648.0);
    }

    #[test]
    fn preferred_top_flips_to_bottom_and_align_end_works() {
        let anchor = Rect {
            x: 300.0,
            y: 30.0,
            width: 100.0,
            height: 40.0,
        };
        let pos = compute_popup_position(
            anchor,
            Size {
                width: 160.0,
                height: 180.0,
            },
            Size {
                width: 800.0,
                height: 600.0,
            },
            PopupOptions {
                preferred_side: PopupSide::Top,
                align: PopupAlign::End,
                offset: 6.0,
                viewport_padding: 12.0,
                ..PopupOptions::default()
            },
        );
        // Sát mép trên -> lật xuống dưới; Align::End -> x = 300 + 100 - 160 = 240.
        assert_eq!(pos.side, PopupSide::Bottom);
        assert_eq!(pos.rect.x, 240.0);
        assert_eq!(pos.rect.y, 76.0);
        // Tâm anchor = 350, popup.x = 240 -> arrow_offset = 110.0.
        assert_eq!(pos.arrow_offset, Some(110.0));
    }

    #[test]
    fn clamps_safely_when_viewport_is_smaller_than_popup() {
        let pos = compute_popup_position(
            Rect {
                x: 20.0,
                y: 20.0,
                width: 80.0,
                height: 30.0,
            },
            Size {
                width: 300.0,
                height: 300.0,
            },
            Size {
                width: 150.0,
                height: 150.0,
            },
            PopupOptions::default(),
        );
        // Không bao giờ ra tọa độ âm, luôn nằm ở viewport_padding (12.0).
        assert_eq!(pos.rect.x, 12.0);
        assert_eq!(pos.rect.y, 12.0);
        assert_eq!(pos.arrow_offset, Some(48.0)); // center = 60, rect.x = 12 -> 48
    }

    #[test]
    fn arrow_offset_tracks_anchor_after_shift_and_clamps_to_arrow_padding() {
        // Anchor nằm sát mép phải (x=860, w=30 -> center=875), popup bị shift sang trái ở x=648 (w=240).
        // raw_arrow = 875 - 648 = 227; với arrow_padding=16 -> clamp về 240 - 16 = 224.
        let pos = compute_popup_position(
            Rect {
                x: 860.0,
                y: 100.0,
                width: 30.0,
                height: 32.0,
            },
            Size {
                width: 240.0,
                height: 120.0,
            },
            Size {
                width: 900.0,
                height: 600.0,
            },
            PopupOptions::default().with_arrow_padding(16.0),
        );
        assert_eq!(pos.rect.x, 648.0);
        assert_eq!(pos.arrow_offset, Some(224.0));

        // Popup rộng 0 -> arrow_offset = None.
        let zero = compute_popup_position(
            Rect {
                x: 100.0,
                y: 100.0,
                width: 40.0,
                height: 20.0,
            },
            Size {
                width: 0.0,
                height: 100.0,
            },
            Size {
                width: 800.0,
                height: 600.0,
            },
            PopupOptions::default(),
        );
        assert_eq!(zero.arrow_offset, None);
    }
}
