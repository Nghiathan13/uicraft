//! Neutral VirtualList recipe — O(log N) Fenwick variable-height rows (`font=12 · r=8`).
//! Installed via `uicraft add virtual-list`. Override `[parts.virtual_list]` / `[parts.virtual_list_row]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

/// Default minimum scrollbar thumb length (logical px) used by [`mount_virtual_list`].
pub const VIRTUAL_LIST_SCROLLBAR_MIN_THUMB: f64 = 24.0;

const ROW_GUTTER_X: f64 = 4.0;
const SCROLLBAR_RESERVE: f64 = 10.0;

/// Configuration for [`mount_virtual_list`].
#[derive(Debug, Clone)]
pub struct VirtualListRenderConfig {
    pub label: Cow<'static, str>,
    pub labelled_by: Option<NodeId>,
    pub scrollbar_id: Option<NodeId>,
    pub scrollbar_dragging: bool,
    pub scale_factor: f64,
    pub z_index: i32,
    pub focused_node: Option<NodeId>,
}

impl Default for VirtualListRenderConfig {
    fn default() -> Self {
        Self {
            label: Cow::Borrowed("Virtual list"),
            labelled_by: None,
            scrollbar_id: None,
            scrollbar_dragging: false,
            scale_factor: 1.0,
            z_index: 1,
            focused_node: None,
        }
    }
}

impl VirtualListRenderConfig {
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

    pub const fn with_scrollbar(mut self, scrollbar_id: Option<NodeId>, dragging: bool) -> Self {
        self.scrollbar_id = scrollbar_id;
        self.scrollbar_dragging = dragging;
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
}

/// Structured content for a variable-height `VirtualList` row mounted by [`mount_virtual_list`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualListRowContent {
    pub title: Cow<'static, str>,
    pub subtitle: Option<Cow<'static, str>>,
    pub badge: Option<Cow<'static, str>>,
}

impl VirtualListRowContent {
    pub fn new(title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            badge: None,
        }
    }

    pub fn with_subtitle(mut self, subtitle: impl Into<Cow<'static, str>>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn with_badge(mut self, badge: impl Into<Cow<'static, str>>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Accessible label combining title, optional subtitle, and optional badge.
    pub fn accessible_label(&self) -> String {
        let mut label = self.title.as_ref().to_owned();
        if let Some(sub) = &self.subtitle
            && !sub.is_empty()
        {
            label.push_str(" — ");
            label.push_str(sub);
        }
        if let Some(badge) = &self.badge
            && !badge.is_empty()
        {
            label.push_str(" [");
            label.push_str(badge);
            label.push(']');
        }
        label
    }
}

impl From<&'static str> for VirtualListRowContent {
    fn from(title: &'static str) -> Self {
        Self::new(title)
    }
}

impl From<String> for VirtualListRowContent {
    fn from(title: String) -> Self {
        Self::new(title)
    }
}

impl From<Cow<'static, str>> for VirtualListRowContent {
    fn from(title: Cow<'static, str>) -> Self {
        Self::new(title)
    }
}

/// Computed regions of a mounted `VirtualList` inside `bounds`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualListMetrics {
    pub container_rect: Rect,
    pub viewport_rect: Rect,
    pub scrollbar_track_rect: Rect,
}

/// Compute the inner clipped viewport and vertical scrollbar track rectangles for `bounds`.
pub fn virtual_list_metrics(bounds: Rect) -> VirtualListMetrics {
    let inset = 1.0;
    let viewport_rect = Rect {
        x: bounds.x + inset,
        y: bounds.y + inset,
        width: (bounds.width - 2.0 * inset).max(0.0),
        height: (bounds.height - 2.0 * inset).max(0.0),
    };
    let scrollbar_track_rect = Rect {
        x: (viewport_rect.x + viewport_rect.width - 8.0).max(viewport_rect.x),
        y: viewport_rect.y + 2.0,
        width: 6.0,
        height: (viewport_rect.height - 4.0).max(0.0),
    };
    VirtualListMetrics {
        container_rect: bounds,
        viewport_rect,
        scrollbar_track_rect,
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

/// Neutral container style (`[parts.virtual_list]` -> `[parts.card]`) with the shared surface border
/// and keyboard `FOCUS_VISIBLE` ring.
pub fn virtual_list_container_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("virtual_list", ThemeRole::Surface);
    if tokens.part("virtual_list").is_some() {
        return base;
    }
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    let fg = verified_fg(tokens.fg, bg, tokens);
    let ring = contrast_ring(tokens, bg);
    resolved = resolved.bg(bg).radius(tokens.radius_ctrl).text(
        resolved.font_size.unwrap_or(tokens.font_size),
        resolved.font_bold.unwrap_or(false),
        resolved.text_color.unwrap_or_else(|| GeistTokens::rgb(fg)),
    );
    base.base(resolved).when(
        PartStateFlags::FOCUS_VISIBLE,
        BoxStyle::new().focus_ring(2.0, 2.0, ring),
    )
}

pub fn virtual_list_row_style(tokens: &GeistTokens) -> Style {
    let rest_fg = verified_fg(tokens.fg, tokens.surface, tokens);
    let hover_fg = verified_fg(tokens.fg, tokens.surface_hover, tokens);
    let active_fg = verified_fg(tokens.fg, tokens.surface_active, tokens);
    let ring = contrast_ring(tokens, tokens.surface_active);

    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(rest_fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(hover_fg),
            ),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(active_fg),
            ),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .text_color(GeistTokens::rgb(active_fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, ring),
        );
    tokens.themed_only("virtual_list_row", default)
}

pub fn virtual_list_row_part(
    list: &VirtualList,
    item: &VirtualListVisibleItem,
    id: NodeId,
    label: impl Into<String>,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = item.selected || list.selected_index() == Some(item.index);
    let focused = item.focused || list.focused_index() == Some(item.index);
    let label_str = label.into();
    PartSpec::new(id)
        .interactive(true)
        .cursor(CursorIcon::Pointer)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::FOCUSED, focused),
        )
        .text(label_str.clone())
        .semantics(
            SemanticsNode::new(id, Role::ListboxOption, label_str)
                .with_selected(selected)
                .with_pos_in_set(item.index + 1)
                .with_set_size(list.len()),
        )
        .style(virtual_list_row_style(tokens))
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

fn estimate_badge_text_width(text: &str, font_size: f32) -> f64 {
    let units: f32 = text
        .chars()
        .map(|ch| {
            if ch == ' ' {
                0.32
            } else if matches!(ch, 'i' | 'l' | 'I' | 'j' | 't' | '.' | ',' | ':' | ';') {
                0.40
            } else if matches!(ch, 'm' | 'w' | 'M' | 'W' | '@' | '%') {
                0.86
            } else if ch.is_ascii_uppercase() {
                0.72
            } else if ch.is_ascii() {
                0.60
            } else {
                0.92
            }
        })
        .sum();
    f64::from(units * font_size) + 6.0
}

#[allow(clippy::too_many_arguments)]
fn paint_virtual_row(
    cx: &mut PaintCx<'_>,
    raw_row: Rect,
    state: &PartState,
    row_style: &Style,
    container_bg: Color,
    content: &VirtualListRowContent,
    selected: bool,
    focused: bool,
    checkmark: Option<&SvgIcon>,
    scale_factor: f64,
    tokens: &GeistTokens,
) {
    let resolved = row_style.resolve(state);
    resolved.paint(cx, raw_row, None);

    let bg = match resolved.background {
        Some(Background::Solid(c)) if c.a > 0 => c,
        _ => container_bg,
    };
    let fg = verified_fg(
        resolved
            .text_color
            .map_or(tokens.fg, |(r, g, b)| Color::from_rgb8(r, g, b)),
        bg,
        tokens,
    );
    let sub_fg = verified_fg(tokens.fg_muted, bg, tokens);

    let pad_x = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let lh = f64::from(tokens.line_height).min(raw_row.height.max(1.0));
    let lh_ratio = tokens.line_height / tokens.font_size.max(1.0);
    let avail_w = (raw_row.width - 2.0 * pad_x).max(0.0);
    let icon_sz = f64::from(tokens.icon_size).min(raw_row.height).min(avail_w);
    let advance = if avail_w > 0.0 {
        (icon_sz + gap).min(avail_w)
    } else {
        0.0
    };
    let content_x = raw_row.x + pad_x + advance;
    let content_w = (avail_w - advance).max(0.0);

    let has_subtitle = content.subtitle.as_deref().is_some_and(|s| !s.is_empty());
    let is_multiline = has_subtitle && raw_row.height >= lh * 2.0 + 10.0;
    let pad_y = if is_multiline {
        ((raw_row.height - lh * 2.0) * 0.35).clamp(4.0, f64::from(tokens.pad_y))
    } else {
        ((raw_row.height - lh) * 0.5).max(0.0)
    };
    let title_y = if is_multiline {
        raw_row.y + pad_y
    } else {
        raw_row.y + ((raw_row.height - lh) * 0.5).round()
    };
    let icon_y = if is_multiline {
        title_y + ((lh - icon_sz) * 0.5).round()
    } else {
        raw_row.y + ((raw_row.height - icon_sz) * 0.5).round()
    };

    if selected
        && icon_sz > 0.0
        && let Some(icon) = checkmark
    {
        cx.draw_svg(
            Rect {
                x: raw_row.x + pad_x,
                y: icon_y,
                width: icon_sz,
                height: icon_sz,
            },
            icon.clone(),
            fg,
        );
    }

    let badge_reserve = if let Some(badge) = content.badge.as_deref().filter(|b| !b.is_empty())
        && content_w > 32.0
    {
        let badge_font = (tokens.font_size - 1.0).max(10.0);
        let badge_pad_x = 6.0;
        let max_badge_w = (content_w * 0.45).max(0.0);
        let badge_w =
            (estimate_badge_text_width(badge, badge_font) + badge_pad_x * 2.0).min(max_badge_w);
        let badge_h = (lh + 2.0).min((raw_row.height - 4.0).max(lh));
        if badge_w > badge_pad_x * 2.0 && badge_h > 0.0 {
            let badge_rect = Rect {
                x: content_x + content_w - badge_w,
                y: title_y + ((lh - badge_h) * 0.5).round(),
                width: badge_w,
                height: badge_h,
            };
            let pill_bg = tokens.surface_elevated;
            let pill_border = tokens.border;
            let pill_fg = verified_fg(tokens.fg_muted, pill_bg, tokens);
            cx.fill_rounded_rect(badge_rect, 999.0, pill_bg);
            cx.stroke_rounded_rect(badge_rect, 999.0, 1.0, pill_border);
            let pill_text = TextStyle::new(badge_font, GeistTokens::rgb(pill_fg))
                .weight(500)
                .overflow(TextOverflow::Ellipsis);
            cx.push_clip(badge_rect);
            cx.draw_text_centered_cow(badge_rect, Cow::Owned(badge.to_owned()), pill_text);
            cx.pop_clip();
            (badge_w + gap).min(content_w)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let title_w = (content_w - badge_reserve).max(0.0);
    if title_w > 0.0 && lh > 0.0 && !content.title.is_empty() {
        let title_rect = Rect {
            x: content_x,
            y: title_y,
            width: title_w,
            height: lh,
        };
        let mut title_style = TextStyle::new(
            resolved.font_size.unwrap_or(tokens.font_size),
            GeistTokens::rgb(fg),
        )
        .line_height(lh_ratio)
        .overflow(TextOverflow::Ellipsis);
        title_style = title_style.weight(resolved.font_weight.unwrap_or(500));
        if resolved.font_bold.unwrap_or(false) {
            title_style = title_style.bold(true);
        }
        cx.push_clip(title_rect);
        cx.draw_text_aligned(
            title_rect,
            content.title.clone(),
            title_style,
            TextAlign::Left,
        );
        cx.pop_clip();
    }

    if is_multiline && let Some(subtitle) = &content.subtitle {
        let sub_y = title_y + lh + 2.0;
        let sub_h = (raw_row.y + raw_row.height - sub_y - pad_y.min(4.0)).max(0.0);
        if content_w > 0.0 && sub_h >= lh * 0.8 {
            let sub_rect = Rect {
                x: content_x,
                y: sub_y,
                width: content_w,
                height: sub_h,
            };
            let mut sub_style =
                TextStyle::new(tokens.font_size, GeistTokens::rgb(sub_fg)).line_height(lh_ratio);
            if sub_h < lh * 1.75 {
                sub_style = sub_style.overflow(TextOverflow::Ellipsis);
            }
            cx.push_clip(sub_rect);
            cx.draw_text_left(sub_rect, subtitle, sub_style);
            cx.pop_clip();
        }
    }

    if !selected && !focused && !state.is_focused() {
        let scale = scale_factor.max(0.01);
        let pixel = scale.recip();
        let line_y = ((raw_row.y + raw_row.height - pixel) * scale).round() * pixel;
        let line_w = (raw_row.width - 2.0 * pad_x).max(0.0);
        if line_w > 0.0 {
            cx.fill_rounded_rect(
                Rect {
                    x: raw_row.x + pad_x,
                    y: line_y,
                    width: line_w,
                    height: pixel,
                },
                0.0,
                tokens.border_disabled,
            );
        }
    }
}

/// Mount a complete virtualized `VirtualList` into `tree` with:
/// - `Role::Listbox` container (`set_size`, `active_descendant` only when focused item is visible)
/// - Clipped O(log N) visible `Role::ListboxOption` rows (`pos_in_set`, `set_size`, `selected`,
///   multi-line variable-height content, vector checkmark on selected row, focus indicator)
/// - Synced vertical `Role::ScrollBar` track + draggable thumb (`CursorIcon::Grab` / `Grabbing`)
pub fn mount_virtual_list(
    tree: &mut UnstyledTree,
    list: &VirtualList,
    bounds: Rect,
    config: &VirtualListRenderConfig,
    row_node_id: impl Fn(usize) -> NodeId,
    row_content: impl Fn(usize) -> VirtualListRowContent,
    tokens: &GeistTokens,
) -> VirtualListMetrics {
    let metrics = virtual_list_metrics(bounds);
    let z = config.z_index.max(1);
    let total = list.len();
    let scroll_y = list.scroll_y();
    let visible: Vec<VirtualListVisibleItem> = list
        .virtualizer()
        .visible_items(scroll_y, metrics.viewport_rect.height, list.overscan())
        .into_iter()
        .map(|layout| VirtualListVisibleItem {
            index: layout.index,
            offset: layout.offset,
            height: layout.height,
            viewport_y: layout.offset - scroll_y,
            focused: list.focused_index() == Some(layout.index),
            selected: list.selected_index() == Some(layout.index),
        })
        .collect();
    let thumb = config.scrollbar_id.and_then(|sb_id| {
        list.vertical_thumb(
            metrics.scrollbar_track_rect.height,
            VIRTUAL_LIST_SCROLLBAR_MIN_THUMB,
        )
        .map(|dim| (sb_id, dim))
    });

    let container_style = virtual_list_container_style(tokens);
    let container_resolved = container_style.resolve(&PartState::new());
    let container_bg = match container_resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let container_radius = container_resolved.radius.unwrap_or(tokens.radius_ctrl);
    let inner_radius = (container_radius - 1.0).max(0.0);
    let inner_clip_rect = metrics.viewport_rect;

    let sb_reserve = if thumb.is_some() {
        SCROLLBAR_RESERVE
    } else {
        0.0
    };
    let row_x = metrics.viewport_rect.x + ROW_GUTTER_X;
    let row_w = (metrics.viewport_rect.width - ROW_GUTTER_X * 2.0 - sb_reserve).max(0.0);

    let mut mounted_rows = Vec::with_capacity(visible.len());
    let mut child_ids = Vec::with_capacity(visible.len());
    let mut active_descendant = None;

    for item in visible {
        let raw_row = Rect {
            x: row_x,
            y: metrics.viewport_rect.y + item.viewport_y,
            width: row_w,
            height: item.height,
        };
        let Some(vis_row) = intersect_rect(raw_row, metrics.viewport_rect) else {
            continue;
        };
        let id = row_node_id(item.index);
        if item.focused {
            active_descendant = Some(id);
        }
        child_ids.push(id);
        mounted_rows.push((item, id, raw_row, vis_row));
    }

    let mut container_sem = SemanticsNode::new(list.id(), Role::Listbox, config.label.clone())
        .with_set_size(total)
        .with_children(child_ids);
    if let Some(label_id) = config.labelled_by {
        container_sem = container_sem.with_labelled_by([label_id]);
    }
    if let Some(active_id) = active_descendant {
        container_sem = container_sem.with_active_descendant(active_id);
    }

    tree.add_overlay(
        PartSpec::new(list.id())
            .z_index(z)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(container_sem)
            .style(container_style),
        bounds,
    );

    let row_style = virtual_list_row_style(tokens);
    let checkmark = Some(LucideIcon::Check.icon());
    let container_focused = config.focused_node == Some(list.id());
    let scale_factor = config.scale_factor;

    for (item, id, raw_row, vis_row) in mounted_rows {
        let content = row_content(item.index);
        let label = content.accessible_label();
        let row_sem = SemanticsNode::new(id, Role::ListboxOption, label)
            .with_selected(item.selected)
            .with_pos_in_set(item.index + 1)
            .with_set_size(total);

        let is_focused = item.focused && (container_focused || config.focused_node == Some(id));
        let style_for_paint = row_style.clone();
        let icon_for_paint = checkmark.clone();
        let t = tokens.clone();
        let vp_clip = metrics.viewport_rect;

        let spec = PartSpec::new(id)
            .z_index(z + 1)
            .interactive(true)
            .cursor(CursorIcon::Pointer)
            .state(
                PartState::new()
                    .with_flag(PartStateFlags::SELECTED, item.selected)
                    .with_flag(PartStateFlags::FOCUSED, is_focused),
            )
            .semantics(row_sem)
            .render_slot(move |cx, _, state| {
                cx.push_rounded_clip(inner_clip_rect, inner_radius);
                cx.push_clip(vp_clip);
                paint_virtual_row(
                    cx,
                    raw_row,
                    state,
                    &style_for_paint,
                    container_bg,
                    &content,
                    item.selected,
                    is_focused,
                    icon_for_paint.as_ref(),
                    scale_factor,
                    &t,
                );
                cx.pop_clip();
                cx.pop_clip();
            });
        tree.add_overlay_child(list.id(), spec, vis_row);
        tree.keep_focus_visible_on_press(id);
    }

    if let Some((sb_id, (thumb_y, thumb_h))) = thumb {
        let track_id = NodeId(sb_id.0 ^ 0x564C_5452_0000_0001);
        let track_bg = tokens.surface_elevated;
        tree.add_overlay_child(
            list.id(),
            PartSpec::new(track_id)
                .z_index(z + 2)
                .style(Style::new().base(BoxStyle::new().bg(track_bg).radius(3.0))),
            metrics.scrollbar_track_rect,
        );

        let thumb_rect = Rect {
            x: metrics.scrollbar_track_rect.x,
            y: metrics.scrollbar_track_rect.y + thumb_y,
            width: metrics.scrollbar_track_rect.width,
            height: thumb_h,
        };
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
        let thumb_spec = PartSpec::new(sb_id)
            .z_index(z + 3)
            .interactive(true)
            .cursor(if config.scrollbar_dragging {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            })
            .state(PartState::new().with_flag(PartStateFlags::PRESSED, config.scrollbar_dragging))
            .semantics(
                SemanticsNode::new(sb_id, Role::ScrollBar, "Scroll virtual list")
                    .with_numeric(
                        list.scroll_y(),
                        0.0,
                        list.max_scroll_y(),
                        f64::from(tokens.ctrl_height),
                    )
                    .with_orientation(Orientation::Vertical)
                    .with_controls([list.id()]),
            )
            .style(thumb_style);
        tree.add_overlay(thumb_spec, thumb_rect);
    }

    metrics
}
