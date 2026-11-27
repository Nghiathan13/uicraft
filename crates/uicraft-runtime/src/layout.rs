//! Ergonomic CSS Grid & Flexbox layout builders cho Tầng 1 (`taffy 0.15`, 0 dependency mới).
//!
//! Giúp Tầng 4 (Styled Component Library) và ứng dụng khai báo bố cục lưới 12-cột,
//! `col_span`/`row_span`, `minmax(...)`, `fr`, và Flex ngang/dọc chỉ trong 1–2 dòng code.

use taffy::prelude::{
    AlignItems, Dimension, Display, FlexDirection, GridPlacement, JustifyContent, LengthPercentage,
    Line, Size as TaffySize, Style as TaffyStyle, TaffyAuto, TrackSizingFunction, fr, length,
    minmax, percent, repeat,
};
use taffy::style::GridTemplateComponent;

/// Mô tả một cột hoặc hàng trong CSS Grid (`fr`, `px`, `%`, `auto`, `minmax`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridTrack {
    /// Tỷ lệ phần mềm dẻo (`1fr`, `2fr`...).
    Fr(f32),
    /// Kích thước cố định theo logical pixels.
    Px(f32),
    /// Phần trăm theo container (`0.0..=1.0`, vd `0.25` = 25%).
    Percent(f32),
    /// Tự động co giãn theo nội dung (`auto`).
    Auto,
    /// `minmax(min_px, max_px)`.
    MinMaxPx(f32, f32),
    /// `minmax(min_px, max_fr)` (rất phổ biến cho dashboard card lưới đáp ứng!).
    MinMaxFr(f32, f32),
}

impl GridTrack {
    pub fn to_taffy(self) -> TrackSizingFunction {
        match self {
            Self::Fr(v) => fr(v.max(0.0)),
            Self::Px(v) => length(v.max(0.0)),
            Self::Percent(v) => percent(v.clamp(0.0, 1.0)),
            Self::Auto => TrackSizingFunction::AUTO,
            Self::MinMaxPx(min_px, max_px) => minmax(
                taffy::MinTrackSizingFunction::length(min_px.max(0.0)),
                taffy::MaxTrackSizingFunction::length(max_px.max(min_px.max(0.0))),
            ),
            Self::MinMaxFr(min_px, max_fr) => minmax(
                taffy::MinTrackSizingFunction::length(min_px.max(0.0)),
                taffy::MaxTrackSizingFunction::fr(max_fr.max(0.0)),
            ),
        }
    }
}

/// Tạo `taffy::Style` dạng **CSS Grid** với danh sách track cột, hàng và khoảng cách `col_gap` / `row_gap`.
pub fn grid_layout(
    columns: &[GridTrack],
    rows: &[GridTrack],
    col_gap: f32,
    row_gap: f32,
) -> TaffyStyle {
    TaffyStyle {
        display: Display::Grid,
        grid_template_columns: columns
            .iter()
            .map(|t| GridTemplateComponent::Single(t.to_taffy()))
            .collect(),
        grid_template_rows: rows
            .iter()
            .map(|t| GridTemplateComponent::Single(t.to_taffy()))
            .collect(),
        gap: TaffySize {
            width: LengthPercentage::length(col_gap.max(0.0)),
            height: LengthPercentage::length(row_gap.max(0.0)),
        },
        ..Default::default()
    }
}

/// Tạo nhanh lưới `count` cột bằng nhau (`repeat(count, 1fr)`) kèm `gap` đều (vd lưới 12-cột chuẩn UI!).
pub fn grid_columns(count: u16, gap: f32) -> TaffyStyle {
    let n = count.max(1);
    TaffyStyle {
        display: Display::Grid,
        grid_template_columns: vec![repeat(n, vec![fr(1.0)])],
        gap: TaffySize {
            width: LengthPercentage::length(gap.max(0.0)),
            height: LengthPercentage::length(gap.max(0.0)),
        },
        ..Default::default()
    }
}

/// Tạo nhanh `taffy::Style` cho 1 ô con trong CSS Grid chiếm `col_span` cột × `row_span` hàng.
pub fn grid_item(col_span: u16, row_span: u16) -> TaffyStyle {
    TaffyStyle {
        grid_column: Line {
            start: GridPlacement::Auto,
            end: GridPlacement::Span(col_span.max(1)),
        },
        grid_row: Line {
            start: GridPlacement::Auto,
            end: GridPlacement::Span(row_span.max(1)),
        },
        ..Default::default()
    }
}

/// Đặt ô con vào đúng tọa độ CSS Grid 1-based `(col_start, row_start)` với kích thước `col_span × row_span`.
pub fn grid_place(col_start: i16, col_span: u16, row_start: i16, row_span: u16) -> TaffyStyle {
    TaffyStyle {
        grid_column: Line {
            start: GridPlacement::Line(col_start.into()),
            end: GridPlacement::Span(col_span.max(1)),
        },
        grid_row: Line {
            start: GridPlacement::Line(row_start.into()),
            end: GridPlacement::Span(row_span.max(1)),
        },
        ..Default::default()
    }
}

/// Tạo nhanh container Flex ngang (`FlexDirection::Row`) kèm `gap`.
pub fn flex_row(gap: f32) -> TaffyStyle {
    TaffyStyle {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::CENTER,
        gap: TaffySize {
            width: LengthPercentage::length(gap.max(0.0)),
            height: LengthPercentage::length(0.0),
        },
        ..Default::default()
    }
}

/// Tạo nhanh container Flex dọc (`FlexDirection::Column`) kèm `gap`.
pub fn flex_col(gap: f32) -> TaffyStyle {
    TaffyStyle {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: TaffySize {
            width: LengthPercentage::length(0.0),
            height: LengthPercentage::length(gap.max(0.0)),
        },
        ..Default::default()
    }
}

/// Tạo nhanh container căn giữa cả ngang lẫn dọc chiếm `100%` cha.
pub fn flex_center() -> TaffyStyle {
    TaffyStyle {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::CENTER,
        size: TaffySize {
            width: Dimension::percent(1.0),
            height: Dimension::percent(1.0),
        },
        ..Default::default()
    }
}
