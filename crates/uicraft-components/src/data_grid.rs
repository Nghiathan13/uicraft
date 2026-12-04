//! Neutral DataGrid recipe — header, cell, resize handle, container & virtualized mount (`min row_h=32 · font=12 · lh=16 · r=8`).
//! Supports 3 cell text overflow behaviors via [`DataGridCellOverflow`]:
//! - `Wrap` (default): wraps to whole lines and ellipsizes the last line if needed.
//! - `Ellipsis`: single-line truncation with `…`.
//! - `Clip`: single-line clip without wrapping or `…`.
//!
//! Paint shared dividers with [`paint_data_grid_dividers`] after drawing the cells,
//! or mount the full virtualized table via [`mount_data_grid`].
//! Installed via `uicraft add data-grid`. Override `[parts.data_grid]` / `[parts.data_grid_header]` /
//! `[parts.data_grid_cell]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

/// Default minimum scrollbar thumb length (logical px) used by [`mount_data_grid`].
pub const DATA_GRID_SCROLLBAR_MIN_THUMB: f64 = 24.0;
const SCROLLBAR_THICKNESS: f64 = 6.0;
const SCROLLBAR_INSET: f64 = 2.0;

/// Grab target width (logical px) centered on each resizable column boundary.
pub const DATA_GRID_RESIZE_HANDLE_WIDTH: f32 = 8.0;

const SORT_ASC_SVG: &str = LucideIcon::ArrowUp.svg();
const SORT_DESC_SVG: &str = LucideIcon::ArrowDown.svg();
const SORT_IDLE_SVG: &str = LucideIcon::ChevronsUpDown.svg();

/// How overflowing cell text behaves inside a `DataGrid` cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataGridCellOverflow {
    /// Fit as many whole wrapped lines as the row can show, with `…` on overflow.
    #[default]
    Wrap,
    /// Truncate single-line overflowing text with `…`.
    Ellipsis,
    /// Hide overflowing single-line text cleanly at the cell edge.
    Clip,
}

/// Configuration for [`mount_data_grid`].
#[derive(Debug, Clone)]
pub struct DataGridRenderConfig {
    pub label: Cow<'static, str>,
    pub labelled_by: Option<NodeId>,
    pub overflow: DataGridCellOverflow,
    pub selectable_text: bool,
    pub scrollbar_id: Option<NodeId>,
    pub scrollbar_dragging: bool,
    pub horizontal_scrollbar_id: Option<NodeId>,
    pub horizontal_scrollbar_dragging: bool,
    pub scrollbar_pointer_inside: bool,
    pub header_height: Option<f64>,
    pub scale_factor: f64,
    pub z_index: i32,
    pub focused_node: Option<NodeId>,
    pub dividers_id: Option<NodeId>,
}

impl Default for DataGridRenderConfig {
    fn default() -> Self {
        Self {
            label: Cow::Borrowed("Data grid"),
            labelled_by: None,
            overflow: DataGridCellOverflow::Wrap,
            selectable_text: false,
            scrollbar_id: None,
            scrollbar_dragging: false,
            horizontal_scrollbar_id: None,
            horizontal_scrollbar_dragging: false,
            scrollbar_pointer_inside: false,
            header_height: None,
            scale_factor: 1.0,
            z_index: 1,
            focused_node: None,
            dividers_id: None,
        }
    }
}

impl DataGridRenderConfig {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    pub const fn with_labelled_by(mut self, labelled_by: Option<NodeId>) -> Self {
        self.labelled_by = labelled_by;
        self
    }

    pub const fn with_overflow(mut self, overflow: DataGridCellOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Let mounted body cells participate in a read-only text selection scope.
    /// Route those pointer gestures to `SelectableText` before grid cell selection.
    /// Sort headers and resize handles keep their normal pointer targets.
    pub const fn with_selectable_text(mut self, enabled: bool) -> Self {
        self.selectable_text = enabled;
        self
    }

    pub const fn with_scrollbar(mut self, scrollbar_id: Option<NodeId>, dragging: bool) -> Self {
        self.scrollbar_id = scrollbar_id;
        self.scrollbar_dragging = dragging;
        self
    }

    pub const fn with_horizontal_scrollbar(mut self, id: Option<NodeId>, dragging: bool) -> Self {
        self.horizontal_scrollbar_id = id;
        self.horizontal_scrollbar_dragging = dragging;
        self
    }

    /// Reveal both overflowing scrollbar thumbs while the pointer is over the grid.
    /// A thumb also remains visible on focus or during an active drag.
    pub const fn with_scrollbar_pointer_inside(mut self, inside: bool) -> Self {
        self.scrollbar_pointer_inside = inside;
        self
    }

    pub const fn with_header_height(mut self, header_height: Option<f64>) -> Self {
        self.header_height = header_height;
        self
    }

    pub const fn with_scale_factor(mut self, scale_factor: f64) -> Self {
        self.scale_factor = scale_factor;
        self
    }

    pub const fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    pub const fn with_focused_node(mut self, focused_node: Option<NodeId>) -> Self {
        self.focused_node = focused_node;
        self
    }

    pub const fn with_dividers_id(mut self, dividers_id: Option<NodeId>) -> Self {
        self.dividers_id = dividers_id;
        self
    }
}

/// Computed regions of a mounted `DataGrid` inside `bounds`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataGridMetrics {
    pub table_rect: Rect,
    pub header_rect: Rect,
    pub body_rect: Rect,
    pub scrollbar_track_rect: Rect,
    pub horizontal_scrollbar_track_rect: Rect,
}

/// Compute the header, virtualized body viewport, and scrollbar track rectangles for `bounds`.
pub fn data_grid_metrics(
    bounds: Rect,
    header_height: Option<f64>,
    tokens: &GeistTokens,
) -> DataGridMetrics {
    let container = data_grid_container_style(tokens).resolve(&PartState::new());
    data_grid_metrics_with_style(bounds, header_height, tokens, container)
}

fn data_grid_metrics_with_style(
    bounds: Rect,
    header_height: Option<f64>,
    tokens: &GeistTokens,
    container: BoxStyle,
) -> DataGridMetrics {
    let inset = f64::from(container.border_width.unwrap_or(0.0).max(0.0));
    let inner = Rect {
        x: bounds.x + inset,
        y: bounds.y + inset,
        width: (bounds.width - 2.0 * inset).max(0.0),
        height: (bounds.height - 2.0 * inset).max(0.0),
    };
    let header_h = header_height
        .unwrap_or_else(|| f64::from(tokens.ctrl_height))
        .max(f64::from(tokens.ctrl_height))
        .min(inner.height);
    let header_rect = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: header_h,
    };
    let body_rect = Rect {
        x: inner.x,
        y: inner.y + header_h,
        width: inner.width,
        height: (inner.height - header_h).max(0.0),
    };
    let scrollbar_track_rect = Rect {
        x: (body_rect.x + body_rect.width - SCROLLBAR_THICKNESS - SCROLLBAR_INSET).max(body_rect.x),
        y: body_rect.y + SCROLLBAR_INSET,
        width: SCROLLBAR_THICKNESS.min(body_rect.width),
        height: (body_rect.height - 2.0 * SCROLLBAR_INSET).max(0.0),
    };
    let horizontal_scrollbar_track_rect = Rect {
        x: body_rect.x + SCROLLBAR_INSET,
        y: (body_rect.y + body_rect.height - SCROLLBAR_THICKNESS - SCROLLBAR_INSET)
            .max(body_rect.y),
        width: (body_rect.width - 2.0 * SCROLLBAR_INSET).max(0.0),
        height: SCROLLBAR_THICKNESS.min(body_rect.height),
    };
    DataGridMetrics {
        table_rect: bounds,
        header_rect,
        body_rect,
        scrollbar_track_rect,
        horizontal_scrollbar_track_rect,
    }
}

fn contrast_border(tokens: &GeistTokens, current: Option<Color>, bg: Color) -> Color {
    if let Some(color) = current
        && meets_wcag(color, tokens.canvas, WcagLevel::UiComponent)
        && meets_wcag(color, tokens.surface, WcagLevel::UiComponent)
        && meets_wcag(color, bg, WcagLevel::UiComponent)
    {
        return color;
    }
    [
        tokens.border_strong,
        tokens.border_active,
        tokens.fg_muted,
        tokens.fg,
    ]
    .into_iter()
    .find(|&candidate| {
        meets_wcag(candidate, tokens.canvas, WcagLevel::UiComponent)
            && meets_wcag(candidate, tokens.surface, WcagLevel::UiComponent)
            && meets_wcag(candidate, bg, WcagLevel::UiComponent)
    })
    .unwrap_or(tokens.fg)
}

fn verified_fg(preferred: Color, bg: Color, tokens: &GeistTokens) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else if meets_wcag(tokens.fg, bg, WcagLevel::AaNormal) {
        tokens.fg
    } else if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
        tokens.primary_fg
    } else {
        tokens.fg
    }
}

fn contrast_ring(tokens: &GeistTokens, bg: Color) -> Color {
    if meets_wcag(tokens.ring, tokens.canvas, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, tokens.surface, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, bg, WcagLevel::UiComponent)
    {
        tokens.ring
    } else {
        tokens.fg
    }
}

/// Vector SVG markup for a `DataGrid` column sort direction indicator.
pub const fn data_grid_sort_indicator_svg(direction: SortDirection) -> &'static str {
    match direction {
        SortDirection::None => SORT_IDLE_SVG,
        SortDirection::Ascending => SORT_ASC_SVG,
        SortDirection::Descending => SORT_DESC_SVG,
    }
}

/// Neutral container style (`[parts.data_grid]` -> `[parts.card]`) with the shared surface border.
pub fn data_grid_container_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("data_grid", ThemeRole::Surface);
    if tokens.part("data_grid").is_some() {
        return base;
    }
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    resolved = resolved.bg(bg).radius(tokens.radius_ctrl).text(
        resolved.font_size.unwrap_or(tokens.font_size),
        resolved.font_bold.unwrap_or(false),
        resolved
            .text_color
            .unwrap_or_else(|| GeistTokens::rgb(verified_fg(tokens.fg, bg, tokens))),
    );
    base.base(resolved)
}

pub fn data_grid_header_style(tokens: &GeistTokens) -> Style {
    let bg = tokens.surface_elevated;
    let default = Style::new()
        .base(BoxStyle::new().bg(bg).font_weight(500).text(
            tokens.font_size,
            false,
            GeistTokens::rgb(tokens.fg),
        ))
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -2.0, contrast_ring(tokens, bg)),
        );
    tokens.themed_only("data_grid_header", default)
}

pub fn data_grid_cell_style(tokens: &GeistTokens, selected: bool) -> Style {
    let base = BoxStyle::new().text(tokens.font_size, false, GeistTokens::rgb(tokens.fg));
    let base = if selected {
        base.bg(tokens.surface_active)
    } else {
        base
    };
    let hover_bg = if selected {
        tokens.surface_active
    } else {
        tokens.surface_hover
    };
    let default = Style::new()
        .base(base)
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(hover_bg))
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -2.0, contrast_ring(tokens, tokens.surface_active)),
        );
    tokens.themed_only("data_grid_cell", default)
}

fn take_cell_focus_ring(style: &mut BoxStyle) -> BoxStyle {
    BoxStyle {
        radius: style.radius,
        focus_ring_width: style.focus_ring_width.take(),
        focus_ring_color: style.focus_ring_color,
        focus_ring_offset: style.focus_ring_offset,
        ..BoxStyle::new()
    }
}

fn inset_rect(rect: Rect, inset: f64) -> Rect {
    Rect {
        x: rect.x + inset,
        y: rect.y + inset,
        width: rect.width - inset * 2.0,
        height: rect.height - inset * 2.0,
    }
}

fn snap_rect(rect: Rect, scale: f64) -> Rect {
    let snap = |edge: f64| (edge * scale).round() / scale;
    let x = snap(rect.x);
    let y = snap(rect.y);
    Rect {
        x,
        y,
        width: snap(rect.x + rect.width) - x,
        height: snap(rect.y + rect.height) - y,
    }
}

fn paint_cell_focus_ring(
    cx: &mut PaintCx<'_>,
    cell: Rect,
    style: BoxStyle,
    clip: Rect,
    clip_radius: f32,
    scale: f64,
) {
    let (Some(width), Some(color)) = (style.focus_ring_width, style.focus_ring_color) else {
        return;
    };
    if width <= 0.0 {
        return;
    }
    let scale = f64::from(scale as f32);
    let offset = f64::from(style.focus_ring_offset.unwrap_or(2.0));
    // Snap the cell first so the same device-pixel inset applies to all sides.
    let inset = (-offset * scale).round() / scale;
    let ring = inset_rect(snap_rect(cell, scale), inset);
    let ring_radius = (style.radius.unwrap_or(0.0) - inset as f32).max(0.0);
    let margin = inset.max(0.0);
    let viewport = inset_rect(snap_rect(clip, scale), margin);
    let radius = (clip_radius - margin as f32)
        .min(viewport.width as f32 * 0.5)
        .min(viewport.height as f32 * 0.5);
    let arc = f64::from(radius);
    let near_side =
        ring.x < viewport.x + arc || ring.x + ring.width > viewport.x + viewport.width - arc;
    let near_end =
        ring.y < viewport.y + arc || ring.y + ring.height > viewport.y + viewport.height - arc;
    if radius <= 0.0 || !near_side || !near_end || style.radius.is_some() {
        cx.stroke_rounded_rect(ring, ring_radius, width, color);
        return;
    }

    // The outline of the intersection consists of the cell sides and any
    // exposed viewport edge. Draw the latter only inside the cell stroke so
    // the two pieces meet without a second coat of color at their join.
    cx.push_rounded_clip(viewport, radius);
    cx.stroke_rounded_rect(ring, ring_radius, width, color);
    cx.pop_clip();

    let stroke = f64::from((width * scale as f32).floor().max(1.0)) / scale;
    let inside = inset_rect(ring, stroke);
    if inside.width > 0.0 && inside.height > 0.0 {
        cx.push_clip(inside);
        cx.stroke_rounded_rect(viewport, radius, width, color);
        cx.pop_clip();
    }
}

/// Interactive resize handle centered on a column boundary.
pub fn data_grid_resize_handle_part(
    id: NodeId,
    height: f32,
    resizing: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    column_resize_handle(id, height, resizing, None, 1.0, tokens)
}

fn column_resize_handle(
    id: NodeId,
    height: f32,
    pressed: bool,
    rest: Option<Color>,
    scale: f64,
    tokens: &GeistTokens,
) -> PartSpec {
    let hover = tokens.border_hover;
    let active = tokens.ring;
    let scale = scale.max(0.01);
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(DATA_GRID_RESIZE_HANDLE_WIDTH),
                height: taffy::Dimension::length(height.max(1.0)),
            },
            ..Default::default()
        })
        .z_index(10)
        .interactive(true)
        .cursor(CursorIcon::ColResize)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, pressed))
        .render_slot(move |cx, rect, state| {
            let color = if state.is_pressed() {
                active
            } else if state.is_hovered() {
                hover
            } else if let Some(color) = rest {
                color
            } else {
                return;
            };
            let seam = ((rect.x + rect.width * 0.5) * scale).round();
            cx.fill_rounded_rect(
                Rect {
                    x: (seam - 1.0) / scale,
                    width: scale.recip(),
                    ..rect
                },
                0.0,
                color,
            );
        })
}

/// Paint shared dividers aligned to one physical pixel across the header and body.
/// Pass the full table bounds and the starts of interior columns and body rows.
pub fn paint_data_grid_dividers(
    cx: &mut PaintCx<'_>,
    table: Rect,
    scale_factor: f64,
    column_starts: impl IntoIterator<Item = f64>,
    row_starts: impl IntoIterator<Item = f64>,
    tokens: &GeistTokens,
) {
    let scale_factor = scale_factor.max(0.01);
    let pixel = scale_factor.recip();
    let snap = |coord: f64| (coord * scale_factor).round() * pixel;
    let left = snap(table.x) + pixel;
    let top = snap(table.y) + pixel;
    let width = snap(table.x + table.width) - left - pixel;
    let height = snap(table.y + table.height) - top - pixel;
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    for x in column_starts {
        cx.fill_rounded_rect(
            Rect {
                x: snap(x),
                y: top,
                width: pixel,
                height,
            },
            0.0,
            tokens.border_disabled,
        );
    }
    for y in row_starts {
        cx.fill_rounded_rect(
            Rect {
                x: left,
                y: snap(y),
                width,
                height: pixel,
            },
            0.0,
            tokens.border_disabled,
        );
    }
}

fn column_header_text_style(resolved: &BoxStyle, tokens: &GeistTokens) -> (TextStyle, Color) {
    let bg = match resolved.background {
        Some(Background::Solid(c)) if c.a > 0 => c,
        _ => tokens.surface,
    };
    let fg = verified_fg(
        resolved
            .text_color
            .map_or(tokens.fg, |(r, g, b)| Color::from_rgb8(r, g, b)),
        bg,
        tokens,
    );
    let style = TextStyle::new(
        resolved.font_size.unwrap_or(tokens.font_size),
        GeistTokens::rgb(fg),
    )
    .bold(resolved.font_bold.unwrap_or(false))
    .weight(resolved.font_weight.unwrap_or(500))
    .line_height(tokens.line_height / tokens.font_size.max(1.0))
    .overflow(TextOverflow::Ellipsis);
    (style, bg)
}

fn column_header_text_rect(rect: Rect, icon_reserve: f64, tokens: &GeistTokens) -> Rect {
    let pad = f64::from(tokens.pad_x);
    let height = f64::from(tokens.line_height).min(rect.height.max(1.0));
    Rect {
        x: rect.x + pad,
        y: rect.y + ((rect.height - height) * 0.5).round(),
        width: (rect.width - 2.0 * pad - icon_reserve).max(0.0),
        height,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_column_header_content(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    state: &PartState,
    resolved: &BoxStyle,
    label: &str,
    sortable: bool,
    direction: SortDirection,
    tokens: &GeistTokens,
) {
    let (style, bg) = column_header_text_style(resolved, tokens);
    let pad_x = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let icon_sz = if sortable {
        (f64::from(tokens.icon_size) * 0.875)
            .min((rect.height - 4.0).max(0.0))
            .min((rect.width - 2.0 * pad_x).max(0.0))
    } else {
        0.0
    };
    let icon_reserve = if icon_sz > 0.0 {
        icon_sz + gap * 0.5
    } else {
        0.0
    };
    let text_rect = column_header_text_rect(rect, icon_reserve, tokens);
    if text_rect.width > 0.0 && text_rect.height > 0.0 {
        cx.push_clip(text_rect);
        cx.draw_text_aligned(
            text_rect,
            Cow::Owned(label.to_owned()),
            style,
            TextAlign::Left,
        );
        cx.pop_clip();
    }
    if sortable && icon_sz > 0.0 {
        let icon_color =
            if direction == SortDirection::None && !state.is_hovered() && !state.is_pressed() {
                verified_fg(tokens.fg_muted, bg, tokens)
            } else {
                Color::from_rgb8(style.rgb.0, style.rgb.1, style.rgb.2)
            };
        if let Ok(icon) = SvgIcon::parse(data_grid_sort_indicator_svg(direction)) {
            cx.draw_svg(
                Rect {
                    x: rect.x + rect.width - pad_x - icon_sz,
                    y: rect.y + (rect.height - icon_sz) * 0.5,
                    width: icon_sz,
                    height: icon_sz,
                },
                icon,
                icon_color,
            );
        }
    }
}

fn cell_text_rect(
    rect: Rect,
    overflow: DataGridCellOverflow,
    tokens: &GeistTokens,
) -> Option<Rect> {
    let pad_x = f64::from(tokens.pad_x);
    let pad_y = f64::from(tokens.pad_y);
    let lh = f64::from(tokens.line_height.max(1.0));
    if rect.height < lh {
        return None;
    }
    let (text_y, box_h) = match overflow {
        DataGridCellOverflow::Wrap => {
            let v_pad = ((rect.height - lh) * 0.5).min(pad_y);
            let lines = ((rect.height - 2.0 * v_pad) / lh).floor();
            (rect.y + v_pad, lines * lh)
        }
        DataGridCellOverflow::Ellipsis | DataGridCellOverflow::Clip => {
            (rect.y + ((rect.height - lh) * 0.5).round(), lh)
        }
    };
    let cell_rect = Rect {
        x: rect.x + pad_x,
        y: text_y,
        width: (rect.width - pad_x * 2.0).max(0.0),
        height: box_h,
    };
    (cell_rect.width > 0.0 && cell_rect.height > 0.0).then_some(cell_rect)
}

fn cell_text_style(overflow: DataGridCellOverflow, fg: Color, tokens: &GeistTokens) -> TextStyle {
    let lh = tokens.line_height.max(1.0) / tokens.font_size.max(1.0);
    let mut style = TextStyle::new(tokens.font_size, GeistTokens::rgb(fg)).line_height(lh);
    if overflow != DataGridCellOverflow::Clip {
        style = style.overflow(TextOverflow::Ellipsis);
    }
    style
}

fn paint_cell_text(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    content: &str,
    overflow: DataGridCellOverflow,
    fg: Color,
    tokens: &GeistTokens,
) {
    let Some(cell_rect) = cell_text_rect(rect, overflow, tokens) else {
        return;
    };
    let style = cell_text_style(overflow, fg, tokens);
    cx.push_clip(cell_rect);
    if overflow == DataGridCellOverflow::Clip {
        cx.draw_text_left(
            Rect {
                width: 10_000.0,
                ..cell_rect
            },
            content,
            style,
        );
    } else {
        cx.draw_text_left(cell_rect, content, style);
    }
    cx.pop_clip();
}

pub fn data_grid_column_header_part(
    grid: &DataGrid,
    col_idx: usize,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    let col = grid.columns().get(col_idx)?;
    let sort_dir = grid
        .sort_state()
        .filter(|s| s.column_index == col_idx)
        .map_or(SortDirection::None, |s| s.direction);
    let label = col.label.to_string();
    let sortable = col.sortable;
    let style = data_grid_header_style(tokens);
    let style_for_paint = style.clone();
    let t = tokens.clone();

    Some(
        PartSpec::new(col.id)
            .layout(layout)
            .interactive(sortable)
            .cursor(if sortable {
                CursorIcon::Pointer
            } else {
                CursorIcon::Default
            })
            .state(
                PartState::new().with_flag(PartStateFlags::PRESSED, grid.is_header_pressed(col.id)),
            )
            .semantics(grid.column_header_semantics(col_idx)?)
            .style(style)
            .render_slot(move |cx, rect, state| {
                paint_column_header_content(
                    cx,
                    rect,
                    state,
                    &style_for_paint.resolve(state),
                    &label,
                    sortable,
                    sort_dir,
                    &t,
                );
            }),
    )
}

/// Build a column header and its full-cell sort button. Mount the button inside the header.
pub fn data_grid_sortable_column_header_parts(
    grid: &DataGrid,
    col_idx: usize,
    header_id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<(PartSpec, PartSpec)> {
    let col = grid.columns().get(col_idx).filter(|col| col.sortable)?;
    let button_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::percent(1.0),
            height: taffy::Dimension::percent(1.0),
        },
        ..Default::default()
    };
    let mut button = data_grid_column_header_part(grid, col_idx, button_layout, tokens)?;
    let mut semantics = button.semantics.take()?;
    semantics.id = header_id;
    let header = PartSpec::new(header_id).layout(layout).semantics(semantics);
    let button = button.semantics(SemanticsNode::new(col.id, Role::Button, col.label.clone()));
    Some((header, button))
}

/// Clipped `DataGrid` cell with selectable [`DataGridCellOverflow`] (`Wrap` default / `Ellipsis` / `Clip`).
#[allow(clippy::too_many_arguments)]
pub fn data_grid_cell_part(
    id: NodeId,
    text: impl Into<String>,
    width: f32,
    row_height: f32,
    selected: bool,
    overflow: DataGridCellOverflow,
    tokens: &GeistTokens,
) -> PartSpec {
    let content = text.into();
    let style = data_grid_cell_style(tokens, selected);
    let style_for_paint = style.clone();
    let t = tokens.clone();

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(row_height.max(tokens.ctrl_height)),
            },
            ..Default::default()
        })
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::SELECTED, selected))
        .semantics(SemanticsNode::new(id, Role::GridCell, content.clone()).with_selected(selected))
        .style(style)
        .render_slot(move |cx, rect, state| {
            let resolved = style_for_paint.resolve(state);
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => t.surface,
            };
            let fg = verified_fg(
                resolved
                    .text_color
                    .map_or(t.fg, |(r, g, b)| Color::from_rgb8(r, g, b)),
                bg,
                &t,
            );
            paint_cell_text(cx, rect, &content, overflow, fg, &t);
        })
}

fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (left < right && top < bottom).then_some(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

fn rebase_rect(raw: Rect, visible: Rect, placed: Rect) -> Rect {
    Rect {
        x: raw.x + placed.x - visible.x,
        y: raw.y + placed.y - visible.y,
        ..raw
    }
}

/// Mount a complete virtualized `DataGrid` into `tree` with:
/// - `Role::Grid` container (`multiselectable`, `set_size`)
/// - Header `Role::GridRow` + `Role::ColumnHeader`s (vector sort indicator + resize handles)
/// - Virtualized visible `Role::GridRow`s + `Role::GridCell`s (`pos_in_set`, `set_size`, `selected`, 2D clip)
/// - Shared 1-physical-pixel dividers via [`paint_data_grid_dividers`]
/// - Optional synced vertical and horizontal scrollbar thumbs (`Role::ScrollBar`)
#[allow(clippy::too_many_arguments)]
pub fn mount_data_grid(
    tree: &mut UnstyledTree,
    grid: &DataGrid,
    bounds: Rect,
    config: &DataGridRenderConfig,
    row_node_id: impl Fn(usize) -> NodeId,
    cell_node_id: impl Fn(usize, usize) -> NodeId,
    cell_label: impl Fn(usize, usize) -> Cow<'static, str>,
    tokens: &GeistTokens,
) -> DataGridMetrics {
    let container_style = data_grid_container_style(tokens);
    let container_resolved = container_style.resolve(&PartState::new());
    let mut metrics =
        data_grid_metrics_with_style(bounds, config.header_height, tokens, container_resolved);
    let z = config.z_index.max(1);
    let scroll = grid.content_offset();
    let model = grid.scroll_model();
    if config.scrollbar_id.is_some()
        && config.horizontal_scrollbar_id.is_some()
        && model.max_scroll_x() > 0.0
        && model.max_scroll_y() > 0.0
        && metrics.scrollbar_track_rect.height > 0.0
        && metrics.horizontal_scrollbar_track_rect.width > 0.0
    {
        let vertical = &mut metrics.scrollbar_track_rect;
        let horizontal = &mut metrics.horizontal_scrollbar_track_rect;
        let vertical_end = horizontal.y - SCROLLBAR_INSET - vertical.y;
        let horizontal_end = vertical.x - SCROLLBAR_INSET - horizontal.x;
        // Keep the thumb lanes separate at the corner, without shrinking the body viewport.
        if horizontal_end <= 0.0 {
            horizontal.width = 0.0;
        } else if vertical_end <= 0.0 {
            vertical.height = 0.0;
        } else {
            vertical.height = vertical_end;
            horizontal.width = horizontal_end;
        }
    }
    let vertical_thumb = config.scrollbar_id.and_then(|id| {
        model
            .vertical_thumb(
                metrics.scrollbar_track_rect.height,
                DATA_GRID_SCROLLBAR_MIN_THUMB,
            )
            .map(|thumb| (id, thumb))
    });
    let total_rows = grid.total_rows();
    let col_count = grid.columns().len();
    let row_h = grid.row_height();
    let visible = grid.visible_row_range(metrics.body_rect.height, 0);

    let container_radius = container_resolved.radius.unwrap_or(0.0);
    let inner_clip_rect = Rect {
        height: metrics.header_rect.height + metrics.body_rect.height,
        ..metrics.header_rect
    };
    let border_width = container_resolved.border_width.unwrap_or(0.0);
    let scale = config.scale_factor.max(0.01);
    let border = tree.align_overlay_border(bounds, container_radius, border_width, scale);
    let (outer_rect, outer_radius) = border.map_or((bounds, container_radius), |border| {
        (border.outer, border.outer_radius)
    });
    let (content_clip, content_radius) = border
        .map_or((inner_clip_rect, container_radius), |border| {
            (border.inner, border.inner_radius)
        });
    let header_band = Rect {
        height: (metrics.body_rect.y - content_clip.y).clamp(0.0, content_clip.height),
        ..content_clip
    };

    // Determine visible rows & optional off-screen focused row (to keep SemanticsTree.focused valid).
    let mut mounted_rows: Vec<(usize, Option<Rect>)> = Vec::with_capacity(visible.len() + 1);
    for r in visible.clone() {
        let row_y = metrics.body_rect.y + r as f64 * row_h - scroll.y;
        let raw_row_rect = Rect {
            x: metrics.body_rect.x,
            y: row_y,
            width: metrics.body_rect.width,
            height: row_h,
        };
        if let Some(vis_row) = intersect_rect(raw_row_rect, metrics.body_rect) {
            mounted_rows.push((r, Some(vis_row)));
        }
    }
    if let Some(focused_coord) = grid.focused_cell()
        && focused_coord.row < total_rows
        && focused_coord.col < col_count
        && !mounted_rows.iter().any(|&(r, _)| r == focused_coord.row)
        && config.focused_node == Some(cell_node_id(focused_coord.row, focused_coord.col))
    {
        mounted_rows.push((focused_coord.row, None));
    }

    let mut grid_children = Vec::with_capacity(1 + mounted_rows.len());
    grid_children.push(grid.header_row_id());
    for &(r, _) in &mounted_rows {
        grid_children.push(row_node_id(r));
    }

    let mut grid_sem = SemanticsNode::new(grid.id(), Role::Grid, config.label.clone())
        .with_multiselectable(grid.selection_mode() == SelectionMode::Multiple)
        .with_set_size(total_rows)
        .with_children(grid_children);
    if let Some(label_id) = config.labelled_by {
        grid_sem = grid_sem.with_labelled_by([label_id]);
    }
    tree.add_overlay(
        PartSpec::new(grid.id())
            .z_index(z)
            .semantics(grid_sem)
            .render_slot(move |cx, rect, state| {
                let mut surface = container_style.resolve(state);
                surface.border_width = None;
                surface.radius = Some(outer_radius);
                surface.paint(cx, rebase_rect(outer_rect, bounds, rect), None);
            }),
        bounds,
    );

    tree.with_rounded_overlay_clip(content_clip, content_radius, |tree| {
        let header_style = data_grid_header_style(tokens);
        let header_background = header_style.resolve(&PartState::new()).background;
        let header_rect = metrics.header_rect;
        tree.add_overlay_child(
            grid.id(),
            PartSpec::new(grid.header_row_id())
                .z_index(z + 1)
                .semantics(
                    SemanticsNode::new(grid.header_row_id(), Role::GridRow, "Header")
                        .with_children(grid.columns().iter().map(|c| c.id)),
                )
                .render_slot(move |cx, rect, _| {
                    BoxStyle {
                        background: header_background,
                        ..BoxStyle::new()
                    }
                    .paint(
                        cx,
                        rebase_rect(header_band, header_rect, rect),
                        None,
                    );
                }),
            metrics.header_rect,
        );

        let mut col_starts = Vec::with_capacity(col_count);
        let mut previous_has_handle = false;
        for col_idx in 0..col_count {
            let col = &grid.columns()[col_idx];
            let col_x = grid.column_x(col_idx).unwrap_or(0.0);
            let raw_header = Rect {
                x: metrics.header_rect.x + col_x - scroll.x,
                y: metrics.header_rect.y,
                width: col.width,
                height: metrics.header_rect.height,
            };
            if col_idx > 0
                && !previous_has_handle
                && raw_header.x > bounds.x + 1.0
                && raw_header.x < bounds.x + bounds.width - 1.0
            {
                col_starts.push(raw_header.x);
            }
            previous_has_handle = col.resizable && col.resize_handle_id.is_some();
            let Some(sem) = grid.column_header_semantics(col_idx) else {
                continue;
            };
            let sort_dir = grid
                .sort_state()
                .filter(|s| s.column_index == col_idx)
                .map_or(SortDirection::None, |s| s.direction);
            let label = col.label.to_string();
            let sortable = col.sortable;
            let pressed = grid.is_header_pressed(col.id);

            if let Some(vis_header) = intersect_rect(raw_header, metrics.header_rect) {
                let left = if raw_header.x <= header_rect.x {
                    header_band.x
                } else {
                    vis_header.x
                };
                let right = if raw_header.x + raw_header.width >= header_rect.x + header_rect.width
                {
                    header_band.x + header_band.width
                } else {
                    vis_header.x + vis_header.width
                };
                let header_fill = Rect {
                    x: left,
                    width: (right - left).max(0.0),
                    ..header_band
                };
                let h_style = header_style.clone();
                let t = tokens.clone();
                let selectable_header = config.selectable_text && !sortable;
                let header_text = selectable_header.then(|| {
                    let text = column_header_text_rect(raw_header, 0.0, tokens);
                    let (style, _) =
                        column_header_text_style(&header_style.resolve(&PartState::new()), tokens);
                    tokens
                        .selectable_text(label.clone(), style, TextAlign::Left)
                        .with_insets(
                            text.y - vis_header.y,
                            vis_header.x + vis_header.width - text.x - text.width,
                            vis_header.y + vis_header.height - text.y - text.height,
                            text.x - vis_header.x,
                        )
                        .with_selection_separator(if col_idx + 1 == grid.columns().len() {
                            "\n"
                        } else {
                            "\t"
                        })
                });
                let mut spec = PartSpec::new(col.id)
                    .z_index(z + 1)
                    .interactive(sortable)
                    .cursor(if sortable {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    })
                    .state(PartState::new().with_flag(PartStateFlags::PRESSED, pressed))
                    .semantics(sem)
                    .render_slot(move |cx, rect, state| {
                        let mut resolved = h_style.resolve(state);
                        let ring = take_cell_focus_ring(&mut resolved);
                        let mut surface = resolved;
                        if surface.background == header_background {
                            surface.background = None;
                        }
                        let fill = rebase_rect(header_fill, vis_header, rect);
                        cx.push_clip(fill);
                        surface.paint(cx, fill, None);
                        cx.pop_clip();
                        cx.push_clip(rect);
                        let cell = rebase_rect(raw_header, vis_header, rect);
                        if !selectable_header {
                            paint_column_header_content(
                                cx, cell, state, &resolved, &label, sortable, sort_dir, &t,
                            );
                        }
                        paint_cell_focus_ring(
                            cx,
                            cell,
                            ring,
                            rebase_rect(content_clip, vis_header, rect),
                            content_radius,
                            scale,
                        );
                        cx.pop_clip();
                    });
                if let Some(text) = header_text {
                    spec = spec.text_part(text);
                    tree.with_rounded_overlay_clip(vis_header, 0.0, |tree| {
                        tree.add_overlay_child(grid.header_row_id(), spec, vis_header);
                    });
                } else {
                    tree.add_overlay_child(grid.header_row_id(), spec, vis_header);
                }
                tree.keep_focus_visible_on_press(col.id);
            } else {
                tree.add_overlay_child(
                    grid.header_row_id(),
                    PartSpec::new(col.id).z_index(z + 1).semantics(sem),
                    Rect::default(),
                );
            }

            if col.resizable
                && let Some(handle_id) = col.resize_handle_id
            {
                let half = f64::from(DATA_GRID_RESIZE_HANDLE_WIDTH) * 0.5;
                let seam_x = raw_header.x + raw_header.width;
                let handle_rect = Rect {
                    x: seam_x - half,
                    width: f64::from(DATA_GRID_RESIZE_HANDLE_WIDTH),
                    ..inner_clip_rect
                };
                if intersect_rect(handle_rect, inner_clip_rect).is_some() {
                    let pressed = grid.resizing_column() == Some(col_idx);
                    let rest = (seam_x > content_clip.x + 0.5 / scale
                        && seam_x < content_clip.x + content_clip.width - 0.5 / scale)
                        .then_some(tokens.border);
                    let mut handle = column_resize_handle(
                        handle_id,
                        handle_rect.height as f32,
                        pressed,
                        rest,
                        scale,
                        tokens,
                    );
                    handle.z_index = z + 3;
                    tree.add_overlay_child(grid.id(), handle, handle_rect);
                }
            }
        }
        let trailing_x = metrics.header_rect.x + grid.total_width() - scroll.x;
        if col_count > 0
            && !previous_has_handle
            && trailing_x > bounds.x + 1.0
            && trailing_x < bounds.x + bounds.width - 1.5
        {
            col_starts.push(trailing_x);
        }

        // Body rows & cells (O(1) visible window)
        let unselected_cell_style = data_grid_cell_style(tokens, false);
        let selected_cell_style = data_grid_cell_style(tokens, true);
        let mut row_starts = Vec::with_capacity(mounted_rows.len() + 1);
        if metrics.body_rect.y > bounds.y + 1.0
            && metrics.body_rect.y < bounds.y + bounds.height - 1.0
        {
            row_starts.push(metrics.body_rect.y);
        }

        for (r, vis_row) in mounted_rows {
            let rid = row_node_id(r);
            let selected = grid.is_row_selected(r);
            let row_sem = SemanticsNode::new(rid, Role::GridRow, format!("Row {}", r + 1))
                .with_selected(selected)
                .with_pos_in_set(r + 1)
                .with_set_size(total_rows)
                .with_children((0..col_count).map(|c| cell_node_id(r, c)));
            tree.add_overlay_child(
                grid.id(),
                PartSpec::new(rid).z_index(z + 1).semantics(row_sem),
                vis_row.unwrap_or_default(),
            );

            let row_y = metrics.body_rect.y + r as f64 * row_h - scroll.y;
            if vis_row.is_some() {
                let bottom_y = row_y + row_h;
                if bottom_y > metrics.body_rect.y + 0.5 && bottom_y < bounds.y + bounds.height - 1.0
                {
                    row_starts.push(bottom_y);
                }
            }

            for col_idx in 0..col_count {
                let cell_id = cell_node_id(r, col_idx);
                let label = cell_label(r, col_idx);
                let cell_sem = SemanticsNode::new(cell_id, Role::GridCell, label.clone())
                    .with_pos_in_set(col_idx + 1)
                    .with_set_size(col_count);

                let Some(vis_row_rect) = vis_row else {
                    tree.add_overlay_child(
                        rid,
                        PartSpec::new(cell_id).z_index(z + 1).semantics(cell_sem),
                        Rect::default(),
                    );
                    continue;
                };

                let col_x = grid.column_x(col_idx).unwrap_or(0.0);
                let col_w = grid.columns()[col_idx].width;
                let raw_cell = Rect {
                    x: metrics.body_rect.x + col_x - scroll.x,
                    y: row_y,
                    width: col_w,
                    height: row_h,
                };

                if let Some(vis_cell) = intersect_rect(raw_cell, vis_row_rect) {
                    let cell_style = if selected {
                        selected_cell_style.clone()
                    } else {
                        unselected_cell_style.clone()
                    };
                    let t = tokens.clone();
                    let overflow = config.overflow;
                    let content = label.into_owned();
                    let selectable = config
                        .selectable_text
                        .then(|| {
                            let text_rect = cell_text_rect(raw_cell, overflow, tokens)?;
                            let paint_width = if overflow == DataGridCellOverflow::Clip {
                                10_000.0
                            } else {
                                text_rect.width
                            };
                            let resolved = cell_style.resolve(&PartState::new());
                            let bg = match resolved.background {
                                Some(Background::Solid(color)) if color.a > 0 => color,
                                _ => tokens.surface,
                            };
                            let preferred = resolved
                                .text_color
                                .map_or(tokens.fg, |(r, g, b)| Color::from_rgb8(r, g, b));
                            let fg = verified_fg(preferred, bg, tokens);
                            let accent = tokens.accent;
                            Some(
                                TextPart::selectable(
                                    content.clone(),
                                    cell_text_style(overflow, fg, tokens),
                                    TextAlign::Left,
                                    Color::from_rgba8(accent.r, accent.g, accent.b, 92),
                                )
                                .with_insets(
                                    text_rect.y - vis_cell.y,
                                    vis_cell.x + vis_cell.width - text_rect.x - text_rect.width,
                                    vis_cell.y + vis_cell.height - text_rect.y - text_rect.height,
                                    text_rect.x - vis_cell.x,
                                )
                                .with_layout_width(paint_width)
                                .with_selection_separator(
                                    if col_idx + 1 == col_count { "\n" } else { "\t" },
                                ),
                            )
                        })
                        .flatten();
                    let paints_text_part = selectable.is_some();

                    let spec = PartSpec::new(cell_id)
                        .z_index(z + 1)
                        .interactive(true)
                        .cursor(CursorIcon::Pointer)
                        .state(
                            PartState::new()
                                .with_flag(PartStateFlags::SELECTED, selected)
                                .with_flag(
                                    PartStateFlags::PRESSED,
                                    grid.pressed_cell() == Some(cell_id),
                                ),
                        )
                        .semantics(cell_sem)
                        .render_slot(move |cx, rect, state| {
                            let state = state.with_flag(
                                PartStateFlags::PRESSED,
                                state.is_pressed() && state.is_hovered(),
                            );
                            let mut resolved = cell_style.resolve(&state);
                            let ring = take_cell_focus_ring(&mut resolved);
                            cx.push_clip(rect);
                            resolved.paint(cx, rect, None);
                            let bg = match resolved.background {
                                Some(Background::Solid(c)) if c.a > 0 => c,
                                _ => t.surface,
                            };
                            let fg = verified_fg(
                                resolved
                                    .text_color
                                    .map_or(t.fg, |(r, g, b)| Color::from_rgb8(r, g, b)),
                                bg,
                                &t,
                            );
                            let cell = rebase_rect(raw_cell, vis_cell, rect);
                            if !paints_text_part {
                                paint_cell_text(cx, cell, &content, overflow, fg, &t);
                            }
                            paint_cell_focus_ring(
                                cx,
                                cell,
                                ring,
                                rebase_rect(content_clip, vis_cell, rect),
                                content_radius,
                                scale,
                            );
                            cx.pop_clip();
                        });
                    if let Some(text) = selectable {
                        tree.with_rounded_overlay_clip(vis_cell, 0.0, |tree| {
                            // Truncate the hit viewport and the paint to the visible cell.
                            tree.add_overlay_child(rid, spec.text_part(text), vis_cell);
                        });
                    } else {
                        tree.add_overlay_child(rid, spec, vis_cell);
                    }
                    tree.keep_focus_visible_on_press(cell_id);
                } else {
                    tree.add_overlay_child(
                        rid,
                        PartSpec::new(cell_id).z_index(z + 1).semantics(cell_sem),
                        Rect::default(),
                    );
                }
            }
        }

        // Shared 1px physical-pixel dividers across header & body
        let dividers_id = config
            .dividers_id
            .unwrap_or_else(|| NodeId(grid.id().0 ^ 0x4447_5244_0000_0001));
        let div_tokens = tokens.clone();
        let scale = config.scale_factor;
        tree.add_overlay_child(
            grid.id(),
            PartSpec::new(dividers_id)
                .z_index(z + 2)
                .render_slot(move |cx, rect, _| {
                    let dx = rect.x - inner_clip_rect.x;
                    let dy = rect.y - inner_clip_rect.y;
                    let table = rebase_rect(bounds, inner_clip_rect, rect);
                    paint_data_grid_dividers(
                        cx,
                        table,
                        scale,
                        col_starts.iter().map(|x| x + dx),
                        row_starts.iter().map(|y| y + dy),
                        &div_tokens,
                    );
                }),
            inner_clip_rect,
        );

        let vertical = vertical_thumb.map(|(id, (offset, length))| {
            let track = metrics.scrollbar_track_rect;
            (
                id,
                Rect {
                    y: track.y + offset,
                    height: length,
                    ..track
                },
                Orientation::Vertical,
                config.scrollbar_dragging,
                model.offset_y(),
                model.max_scroll_y(),
                "Scroll data grid",
            )
        });
        let horizontal = config.horizontal_scrollbar_id.and_then(|id| {
            let track = metrics.horizontal_scrollbar_track_rect;
            model
                .horizontal_thumb(track.width, DATA_GRID_SCROLLBAR_MIN_THUMB)
                .map(|(offset, length)| {
                    (
                        id,
                        Rect {
                            x: track.x + offset,
                            width: length,
                            ..track
                        },
                        Orientation::Horizontal,
                        config.horizontal_scrollbar_dragging,
                        model.offset_x(),
                        model.max_scroll_x(),
                        "Scroll data grid horizontally",
                    )
                })
        });
        if vertical.is_none() && horizontal.is_none() {
            return;
        }
        let rest_thumb = contrast_border(tokens, Some(tokens.border_active), tokens.surface);
        let hover_thumb = contrast_border(tokens, Some(tokens.fg_muted), tokens.surface);
        let active_thumb = verified_fg(tokens.fg_muted, tokens.surface, tokens);
        let ring = contrast_ring(tokens, tokens.surface);
        let thumb_style = Style::new()
            .base(BoxStyle::new().bg(rest_thumb).radius(3.0))
            .when(PartStateFlags::HOVER, BoxStyle::new().bg(hover_thumb))
            .when(PartStateFlags::PRESSED, BoxStyle::new().bg(active_thumb))
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 1.0, ring),
            );
        for (id, rect, orientation, dragging, offset, max_offset, label) in
            vertical.into_iter().chain(horizontal)
        {
            let pointer_inside = config.scrollbar_pointer_inside;
            let style = thumb_style.clone();
            let thumb_spec = PartSpec::new(id)
                .z_index(z + 4)
                .interactive(true)
                .cursor(if dragging {
                    CursorIcon::Grabbing
                } else {
                    CursorIcon::Grab
                })
                .state(PartState::new().with_flag(PartStateFlags::PRESSED, dragging))
                .semantics(
                    SemanticsNode::new(id, Role::ScrollBar, label)
                        .with_numeric(offset, 0.0, max_offset, grid.row_height())
                        .with_orientation(orientation)
                        .with_controls([grid.id()]),
                )
                .render_slot(move |cx, rect, state| {
                    if pointer_inside || state.is_pressed() || state.is_focused() {
                        style.resolve(state).paint(cx, rect, None);
                    }
                });
            tree.add_overlay_child(grid.id(), thumb_spec, rect);
        }
    });

    if let Some(color) = container_resolved.border_color
        && border_width > 0.0
    {
        // Draw the outer frame above the clipped contents, including at antialiased corners.
        tree.add_overlay_child(
            grid.id(),
            PartSpec::new(NodeId(grid.id().0 ^ 0x4447_5244_0000_0002))
                .z_index(z + 5)
                .render_slot(move |cx, rect, _| {
                    cx.stroke_rounded_rect(rect, outer_radius, border_width, color);
                }),
            outer_rect,
        );
    }

    metrics
}
