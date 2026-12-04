//! Neutral Resizable recipe — accessible WAI-ARIA Window Splitter split-pane container & drag
//! handle (24 logical px overlay hit target, one device pixel line, themed interaction states).
//! Installed via `uicraft add resizable`. Override `[parts.resizable]`, `[parts.resizable_pane]`,
//! or `[parts.resizable_handle]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft::runtime::unstyled::OverlayBorder;

use super::tokens::{GeistTokens, RESIZE_POINTER_TARGET_SIZE, ThemeRole};

/// Thickness reserved by the legacy in-flow handle builder, in logical pixels.
pub const RESIZABLE_HIT_SIZE: f32 = 6.0;

/// Pointer target thickness for a splitter overlaid on two adjacent panes.
pub const RESIZABLE_OVERLAY_HIT_SIZE: f64 = RESIZE_POINTER_TARGET_SIZE;

/// Returns the matching OS resize cursor (`ColResize` for vertical divider / `RowResize` for horizontal).
#[inline]
pub const fn resizable_cursor(orientation: Orientation) -> CursorIcon {
    match orientation {
        Orientation::Horizontal => CursorIcon::ColResize,
        Orientation::Vertical => CursorIcon::RowResize,
    }
}

/// Configuration for [`mount_resizable`].
#[derive(Debug, Clone)]
pub struct ResizableRenderConfig {
    pub container_id: NodeId,
    pub primary_pane_id: NodeId,
    pub secondary_pane_id: NodeId,
    pub container_label: Cow<'static, str>,
    pub labelled_by: Option<NodeId>,
    pub primary_label: Cow<'static, str>,
    pub secondary_label: Cow<'static, str>,
    pub handle_label: Cow<'static, str>,
    pub primary_children: Vec<NodeId>,
    pub secondary_children: Vec<NodeId>,
    pub z_index: i32,
    pub scale_factor: f64,
}

impl ResizableRenderConfig {
    pub fn new(container_id: NodeId, primary_pane_id: NodeId, secondary_pane_id: NodeId) -> Self {
        Self {
            container_id,
            primary_pane_id,
            secondary_pane_id,
            container_label: Cow::Borrowed("Split workspace"),
            labelled_by: None,
            primary_label: Cow::Borrowed("Primary pane"),
            secondary_label: Cow::Borrowed("Secondary pane"),
            handle_label: Cow::Borrowed("Resize split pane"),
            primary_children: Vec::new(),
            secondary_children: Vec::new(),
            z_index: 1,
            scale_factor: 1.0,
        }
    }

    pub fn with_container_label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.container_label = label.into();
        self
    }

    pub const fn with_labelled_by(mut self, labelled_by: Option<NodeId>) -> Self {
        self.labelled_by = labelled_by;
        self
    }

    pub fn with_primary_label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.primary_label = label.into();
        self
    }

    pub fn with_secondary_label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.secondary_label = label.into();
        self
    }

    pub fn with_handle_label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.handle_label = label.into();
        self
    }

    pub fn with_primary_children(mut self, children: impl IntoIterator<Item = NodeId>) -> Self {
        self.primary_children = children.into_iter().collect();
        self
    }

    pub fn with_secondary_children(mut self, children: impl IntoIterator<Item = NodeId>) -> Self {
        self.secondary_children = children.into_iter().collect();
        self
    }

    pub const fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    /// Use the window's device-pixel scale to align the frame and pane clips.
    pub const fn with_scale_factor(mut self, scale_factor: f64) -> Self {
        self.scale_factor = scale_factor;
        self
    }

    /// Size the primitive against the same inner edge used to mount the panes.
    pub fn available_size(
        &self,
        tree: &UnstyledTree,
        bounds: Rect,
        orientation: Orientation,
        tokens: &GeistTokens,
    ) -> f64 {
        let style = resizable_container_style(tokens).resolve(&PartState::new());
        axis_size(
            frame_geometry(tree, bounds, &style, self.scale_factor).inner,
            orientation,
        )
    }
}

/// Computed layout regions of a mounted `Resizable` split workspace inside `bounds`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResizableMetrics {
    pub container_rect: Rect,
    pub inner_rect: Rect,
    pub primary_rect: Rect,
    pub handle_rect: Rect,
    pub secondary_rect: Rect,
}

fn inner_bounds(bounds: Rect) -> Rect {
    let inset = 1.0;
    Rect {
        x: bounds.x + inset,
        y: bounds.y + inset,
        width: (bounds.width - 2.0 * inset).max(0.0),
        height: (bounds.height - 2.0 * inset).max(0.0),
    }
}

/// Return the pane space for the nominal 1 px logical border.
/// Use [`ResizableRenderConfig::available_size`] for a themed, pixel-aligned frame.
pub fn resizable_available_size(bounds: Rect, orientation: Orientation) -> f64 {
    axis_size(inner_bounds(bounds), orientation)
}

fn axis_size(rect: Rect, orientation: Orientation) -> f64 {
    match orientation {
        Orientation::Horizontal => rect.width,
        Orientation::Vertical => rect.height,
    }
}

fn hit_span(origin: f64, length: f64, seam: f64) -> (f64, f64) {
    let hit = RESIZABLE_OVERLAY_HIT_SIZE.min(length);
    let start = (seam - hit * 0.5).clamp(origin, origin + (length - hit));
    (start, hit)
}

/// Compute contiguous pane rectangles and the pointer target over their shared edge.
pub fn resizable_metrics(bounds: Rect, resizable: &Resizable) -> ResizableMetrics {
    metrics_for_inner(bounds, inner_bounds(bounds), resizable)
}

fn metrics_for_inner(bounds: Rect, inner_rect: Rect, resizable: &Resizable) -> ResizableMetrics {
    let primary_at_end = resizable.is_primary_at_end();
    let (primary_rect, handle_rect, secondary_rect) = match resizable.orientation() {
        Orientation::Horizontal => {
            let primary = resizable.primary_size().clamp(0.0, inner_rect.width);
            let secondary = inner_rect.width - primary;
            let leading = if primary_at_end { secondary } else { primary };
            let seam = inner_rect.x + leading;
            let (hit_x, hit_width) = hit_span(inner_rect.x, inner_rect.width, seam);
            let first = Rect {
                width: leading,
                ..inner_rect
            };
            let second = Rect {
                x: seam,
                width: inner_rect.width - leading,
                ..inner_rect
            };
            let handle = Rect {
                x: hit_x,
                width: hit_width,
                ..inner_rect
            };
            if primary_at_end {
                (second, handle, first)
            } else {
                (first, handle, second)
            }
        }
        Orientation::Vertical => {
            let primary = resizable.primary_size().clamp(0.0, inner_rect.height);
            let secondary = inner_rect.height - primary;
            let leading = if primary_at_end { secondary } else { primary };
            let seam = inner_rect.y + leading;
            let (hit_y, hit_height) = hit_span(inner_rect.y, inner_rect.height, seam);
            let first = Rect {
                height: leading,
                ..inner_rect
            };
            let second = Rect {
                y: seam,
                height: inner_rect.height - leading,
                ..inner_rect
            };
            let handle = Rect {
                y: hit_y,
                height: hit_height,
                ..inner_rect
            };
            if primary_at_end {
                (second, handle, first)
            } else {
                (first, handle, second)
            }
        }
    };

    ResizableMetrics {
        container_rect: bounds,
        inner_rect,
        primary_rect,
        handle_rect,
        secondary_rect,
    }
}

fn frame_geometry(
    tree: &UnstyledTree,
    bounds: Rect,
    style: &BoxStyle,
    scale: f64,
) -> OverlayBorder {
    let radius = style.radius.unwrap_or_default().max(0.0);
    let stroke = style
        .border_width
        .filter(|_| style.border_color.is_some())
        .unwrap_or_default();
    let radius_without_border = radius.min(bounds.width.min(bounds.height).max(0.0) as f32 * 0.5);
    tree.align_overlay_border(bounds, radius, stroke, scale.max(0.01))
        .unwrap_or(OverlayBorder {
            outer: bounds,
            outer_radius: radius_without_border,
            inner: bounds,
            inner_radius: radius_without_border,
        })
}

fn contrast_ui_on(candidates: &[Color], bgs: &[Color], fallback: Color) -> Color {
    candidates
        .iter()
        .copied()
        .find(|&candidate| {
            bgs.iter()
                .all(|&bg| meets_wcag(candidate, bg, WcagLevel::UiComponent))
        })
        .unwrap_or(fallback)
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

/// Neutral split container style (`[parts.resizable]` -> `[parts.card]`) with the shared
/// surface border and `radius_ctrl` corners.
pub fn resizable_container_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("resizable") {
        return custom;
    }
    let base = tokens.themed("resizable", ThemeRole::Surface);
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    let fg = verified_fg(tokens.fg, bg, tokens);
    resolved = resolved.bg(bg).radius(tokens.radius_ctrl).text(
        resolved.font_size.unwrap_or(tokens.font_size),
        resolved.font_bold.unwrap_or(false),
        resolved.text_color.unwrap_or_else(|| GeistTokens::rgb(fg)),
    );
    base.base(resolved)
}

/// Neutral split pane style (`[parts.resizable_pane]`) with theme surface background and
/// AA-verified foreground text color.
pub fn resizable_pane_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("resizable_pane") {
        return custom;
    }
    let bg = tokens.surface;
    let fg = verified_fg(tokens.fg, bg, tokens);
    Style::new().base(
        BoxStyle::new()
            .bg(bg)
            .text(tokens.font_size, false, GeistTokens::rgb(fg)),
    )
}

/// Focus-ring & override style for a `Resizable` splitter handle (`[parts.resizable_handle]`).
pub fn resizable_handle_style(tokens: &GeistTokens) -> Style {
    let ring = contrast_ring(tokens, tokens.surface);
    let default = Style::new().when(
        PartStateFlags::FOCUS_VISIBLE,
        BoxStyle::new().focus_ring(2.0, 1.0, ring),
    );
    tokens.themed_only("resizable_handle", default)
}

#[derive(Clone, Copy)]
struct HandlePalette {
    rest_line: Color,
    rest_grip: Color,
    hover: Color,
    active: Color,
    disabled: Color,
}

fn handle_palette(tokens: &GeistTokens) -> HandlePalette {
    let bgs = [tokens.canvas, tokens.surface, tokens.surface_elevated];
    let rest_grip = contrast_ui_on(
        &[
            tokens.border_strong,
            tokens.border_active,
            tokens.fg_muted,
            tokens.fg,
        ],
        &bgs,
        tokens.fg,
    );
    let hover = contrast_ui_on(
        &[
            tokens.border_hover,
            tokens.border_active,
            tokens.fg_muted,
            tokens.fg,
        ],
        &bgs,
        tokens.fg,
    );
    let hover = if hover == rest_grip {
        contrast_ui_on(
            &[tokens.fg_muted, tokens.primary_hover, tokens.fg],
            &bgs,
            tokens.fg,
        )
    } else {
        hover
    };
    let active = contrast_ui_on(&[tokens.ring, tokens.accent, tokens.fg], &bgs, tokens.fg);
    HandlePalette {
        rest_line: tokens.border,
        rest_grip,
        hover,
        active,
        disabled: tokens.border_disabled,
    }
}

fn handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    cursor: CursorIcon,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = resizable.is_disabled();
    PartSpec::new(handle_id)
        .layout(layout)
        .interactive(!disabled)
        .cursor(if disabled {
            CursorIcon::Default
        } else {
            cursor
        })
        .state(
            PartState::new()
                .with_orientation(resizable.separator_orientation())
                .with_flag(
                    PartStateFlags::PRESSED,
                    resizable.is_dragging() && !disabled,
                )
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .style(resizable_handle_style(tokens))
}

fn build_handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    cursor: CursorIcon,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let palette = handle_palette(tokens);
    let disabled = resizable.is_disabled();
    let dragging = resizable.is_dragging() && !disabled;
    handle_part(resizable, handle_id, cursor, semantics, layout, tokens).render_slot(
        move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let active =
                !is_disabled && (dragging || state.flags.contains(PartStateFlags::PRESSED));
            let hovered = !is_disabled && state.flags.contains(PartStateFlags::HOVER);
            let focus_vis = !is_disabled && state.flags.contains(PartStateFlags::FOCUS_VISIBLE);

            let (thickness, line_color, grip_color) = if is_disabled {
                (1.0, palette.disabled, palette.disabled)
            } else if active {
                (2.0, palette.active, palette.active)
            } else if hovered || focus_vis {
                (2.0, palette.hover, palette.hover)
            } else {
                (1.0, palette.rest_line, palette.rest_grip)
            };

            let vertical_divider = cursor == CursorIcon::ColResize;
            let bar = if vertical_divider {
                Rect {
                    x: rect.x + ((rect.width - thickness) * 0.5).floor(),
                    y: rect.y,
                    width: thickness,
                    height: rect.height,
                }
            } else {
                Rect {
                    x: rect.x,
                    y: rect.y + ((rect.height - thickness) * 0.5).floor(),
                    width: rect.width,
                    height: thickness,
                }
            };
            cx.fill_rounded_rect(bar, 0.0, line_color);

            let long_axis = if vertical_divider {
                rect.height
            } else {
                rect.width
            };
            if !is_disabled && long_axis >= 28.0 {
                let (pill_thick, pill_len) = if active || hovered || focus_vis {
                    (3.0, 24.0)
                } else {
                    (2.0, 20.0)
                };
                let pill = if vertical_divider {
                    Rect {
                        x: rect.x + (rect.width - pill_thick) * 0.5,
                        y: rect.y + (rect.height - pill_len) * 0.5,
                        width: pill_thick,
                        height: pill_len,
                    }
                } else {
                    Rect {
                        x: rect.x + (rect.width - pill_len) * 0.5,
                        y: rect.y + (rect.height - pill_thick) * 0.5,
                        width: pill_len,
                        height: pill_thick,
                    }
                };
                cx.fill_rounded_rect(pill, (pill_thick * 0.5) as f32, grip_color);
            }
        },
    )
}

pub fn resizable_handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut semantics = resizable.semantics_node(label, Rect::default());
    semantics.id = handle_id;
    build_handle_part(
        resizable,
        handle_id,
        resizable_cursor(resizable.orientation()),
        semantics,
        layout,
        tokens,
    )
}

/// Ergonomic split-pane handle builder with automatic `RESIZABLE_HIT_SIZE` (`6px`) grab zone.
/// - `Orientation::Horizontal`: vertical divider between left/right panes (`width = 6px, height = span`).
/// - `Orientation::Vertical`: horizontal divider between top/bottom panes (`width = span, height = 6px`).
pub fn resizable_split_handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    orientation: Orientation,
    span: f32,
    label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let size = match orientation {
        Orientation::Horizontal => taffy::Size {
            width: taffy::Dimension::length(RESIZABLE_HIT_SIZE),
            height: taffy::Dimension::length(span),
        },
        Orientation::Vertical => taffy::Size {
            width: taffy::Dimension::length(span),
            height: taffy::Dimension::length(RESIZABLE_HIT_SIZE),
        },
    };
    resizable_handle_part(
        resizable,
        handle_id,
        label,
        taffy::Style {
            size,
            ..Default::default()
        },
        tokens,
    )
    .cursor(if resizable.is_disabled() {
        CursorIcon::Default
    } else {
        resizable_cursor(orientation)
    })
}

/// Absolute drag handle over a seam in a Taffy layout. The hit target straddles `seam_offset`
/// by 12 logical px on each side. Its visible line is 1 device pixel wide in all states.
pub fn resizable_overlay_handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    orientation: Orientation,
    seam_offset: f32,
    span: f32,
    label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let leading_hit = RESIZABLE_OVERLAY_HIT_SIZE * 0.5;
    let offset = f64::from(seam_offset).max(leading_hit);
    let seam = match orientation {
        Orientation::Horizontal => Point { x: offset, y: 0.0 },
        Orientation::Vertical => Point { x: 0.0, y: offset },
    };
    let bounds = overlay_handle_bounds(orientation, seam, f64::from(span), leading_hit);
    let mut semantics = resizable.semantics_node(label, Rect::default());
    semantics.id = handle_id;
    overlay_handle_part(
        resizable,
        orientation,
        bounds,
        leading_hit,
        semantics,
        tokens,
    )
}

/// Mount an overlay handle between already positioned panes. `seam` is the top of a vertical
/// line or the left end of a horizontal line, and `span` is its length in logical px.
pub fn mount_resizable_overlay_handle(
    tree: &mut UnstyledTree,
    resizable: &Resizable,
    seam: Point,
    span: f64,
    label: &'static str,
    tokens: &GeistTokens,
) -> NodeId {
    let (part, bounds) = resizable_overlay_handle_at(
        resizable,
        seam,
        span,
        RESIZABLE_OVERLAY_HIT_SIZE * 0.5,
        label,
        tokens,
    );
    tree.add_overlay(part, bounds)
}

/// Build a positioned splitter with `leading_hit` logical px of its hit target above or to the
/// left of the seam. The rest of the 24px target lies below or to the right of it.
pub fn resizable_overlay_handle_at(
    resizable: &Resizable,
    seam: Point,
    span: f64,
    leading_hit: f64,
    label: &'static str,
    tokens: &GeistTokens,
) -> (PartSpec, Rect) {
    let orientation = resizable.orientation();
    let leading_hit = leading_hit.clamp(0.0, RESIZABLE_OVERLAY_HIT_SIZE);
    let bounds = overlay_handle_bounds(orientation, seam, span, leading_hit);
    let part = overlay_handle_part(
        resizable,
        orientation,
        bounds,
        leading_hit,
        resizable.semantics_node(label, Rect::default()),
        tokens,
    );
    (part, bounds)
}

fn overlay_handle_bounds(
    orientation: Orientation,
    seam: Point,
    span: f64,
    leading_hit: f64,
) -> Rect {
    match orientation {
        Orientation::Horizontal => Rect {
            x: seam.x - leading_hit,
            y: seam.y,
            width: RESIZABLE_OVERLAY_HIT_SIZE,
            height: span,
        },
        Orientation::Vertical => Rect {
            x: seam.x,
            y: seam.y - leading_hit,
            width: span,
            height: RESIZABLE_OVERLAY_HIT_SIZE,
        },
    }
}

fn overlay_handle_part(
    resizable: &Resizable,
    orientation: Orientation,
    bounds: Rect,
    leading_hit: f64,
    semantics: SemanticsNode,
    tokens: &GeistTokens,
) -> PartSpec {
    let layout = taffy::Style {
        position: taffy::Position::Absolute,
        inset: taffy::Rect {
            left: taffy::LengthPercentageAuto::length(bounds.x as f32),
            top: taffy::LengthPercentageAuto::length(bounds.y as f32),
            right: taffy::LengthPercentageAuto::auto(),
            bottom: taffy::LengthPercentageAuto::auto(),
        },
        size: taffy::Size {
            width: taffy::Dimension::length(bounds.width as f32),
            height: taffy::Dimension::length(bounds.height as f32),
        },
        ..Default::default()
    };
    let border = tokens.border;
    let disabled = tokens.border_disabled;
    let hover = tokens.border_hover;
    let active = tokens.ring;

    handle_part(
        resizable,
        semantics.id,
        resizable_cursor(orientation),
        semantics,
        layout,
        tokens,
    )
    .z_index(10)
    .render_slot(move |cx, rect, state| {
        let color = if state.is_disabled() {
            disabled
        } else if state.is_pressed() {
            active
        } else if state.flags.contains(PartStateFlags::HOVER) {
            hover
        } else {
            border
        };
        let scale = cx.scale_factor();
        let pixel = scale.recip();
        let snap = |edge: f64| (edge * scale).round() / scale;
        let leading_pixel = if leading_hit >= pixel { pixel } else { 0.0 };
        let line = match orientation {
            Orientation::Horizontal => Rect {
                x: snap(rect.x + leading_hit) - leading_pixel,
                y: snap(rect.y),
                width: pixel,
                height: snap(rect.y + rect.height) - snap(rect.y),
            },
            Orientation::Vertical => Rect {
                x: snap(rect.x),
                y: snap(rect.y + leading_hit) - leading_pixel,
                width: snap(rect.x + rect.width) - snap(rect.x),
                height: pixel,
            },
        };
        cx.fill_rounded_rect(line, 0.0, color);
    })
}

/// Mount a complete accessible 2-pane `Resizable` split workspace into `tree` with:
/// - Outer `Role::Group` container (`resizable_container_style`)
/// - Primary `Role::Region` pane (`primary_pane_id`) sized to `resizable.primary_size()` (or `0` when collapsed)
/// - Interactive `Role::Splitter` handle (`resizable.handle_id()`, `controls = [primary_pane_id]`,
///   `aria-orientation = separator_orientation()`, `aria-valuetext`, `FOCUS_VISIBLE` focus ring)
/// - Secondary `Role::Region` pane (`secondary_pane_id`, `flex_grow = 1.0`, `min_size = 0`)
pub fn mount_resizable(
    tree: &mut UnstyledTree,
    resizable: &Resizable,
    bounds: Rect,
    config: &ResizableRenderConfig,
    tokens: &GeistTokens,
    mut render_primary: impl FnMut(&mut PaintCx<'_>, Rect) + 'static,
    mut render_secondary: impl FnMut(&mut PaintCx<'_>, Rect) + 'static,
) -> ResizableMetrics {
    let z = config.z_index.max(1);
    let mut surface = resizable_container_style(tokens).resolve(&PartState::new());
    let frame = frame_geometry(tree, bounds, &surface, config.scale_factor);
    let metrics = metrics_for_inner(bounds, frame.inner, resizable);
    let stroke = surface.border_width.take().zip(surface.border_color);
    surface.radius = Some(frame.outer_radius);
    let pane_style = resizable_pane_style(tokens).resolve(&PartState::new());

    let sem_children = if resizable.is_primary_at_end() {
        [
            config.secondary_pane_id,
            resizable.handle_id(),
            config.primary_pane_id,
        ]
    } else {
        [
            config.primary_pane_id,
            resizable.handle_id(),
            config.secondary_pane_id,
        ]
    };
    let mut container_sem = SemanticsNode::new(
        config.container_id,
        Role::Group,
        config.container_label.clone(),
    )
    .with_bounds(bounds)
    .with_children(sem_children);
    if let Some(label_id) = config.labelled_by {
        container_sem = container_sem.with_labelled_by([label_id]);
    }
    tree.add_overlay(
        PartSpec::new(config.container_id)
            .z_index(z)
            .interactive(false)
            .semantics(container_sem)
            .render_slot(move |cx, rect, _| {
                // The mounted overlay may be inside a local viewport, while PaintCx uses window coordinates.
                let to_window = |local: Rect| Rect {
                    x: rect.x + (local.x - frame.outer.x),
                    y: rect.y + (local.y - frame.outer.y),
                    ..local
                };
                surface.paint(cx, rect, None);
                if frame.inner.width > 0.0 && frame.inner.height > 0.0 {
                    cx.push_rounded_clip(to_window(frame.inner), frame.inner_radius);
                    let primary = to_window(metrics.primary_rect);
                    if primary.width > 0.0 && primary.height > 0.0 {
                        cx.push_clip(primary);
                        pane_style.paint(cx, primary, None);
                        render_primary(cx, primary);
                        cx.pop_clip();
                    }
                    let secondary = to_window(metrics.secondary_rect);
                    if secondary.width > 0.0 && secondary.height > 0.0 {
                        cx.push_clip(secondary);
                        pane_style.paint(cx, secondary, None);
                        render_secondary(cx, secondary);
                        cx.pop_clip();
                    }
                    cx.pop_clip();
                }
                if let Some((width, color)) = stroke
                    && width > 0.0
                {
                    cx.stroke_rounded_rect(rect, frame.outer_radius, width, color);
                }
            }),
        frame.outer,
    );

    let mut primary_sem = SemanticsNode::new(
        config.primary_pane_id,
        Role::Region,
        config.primary_label.clone(),
    )
    .with_bounds(metrics.primary_rect);
    if !config.primary_children.is_empty() {
        primary_sem = primary_sem.with_children(config.primary_children.clone());
    }
    let zero_min = taffy::Size {
        width: taffy::LengthPercentageAuto::length(0.0),
        height: taffy::LengthPercentageAuto::length(0.0),
    };
    let primary_layout = match resizable.orientation() {
        Orientation::Horizontal => taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(metrics.primary_rect.width as f32),
                height: taffy::Dimension::percent(1.0),
            },
            min_size: zero_min,
            ..Default::default()
        },
        Orientation::Vertical => taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::length(metrics.primary_rect.height as f32),
            },
            min_size: zero_min,
            ..Default::default()
        },
    };
    tree.add_overlay_child(
        config.container_id,
        PartSpec::new(config.primary_pane_id)
            .z_index(z + 1)
            .layout(primary_layout)
            .interactive(false)
            .semantics(primary_sem),
        metrics.primary_rect,
    );

    let mut secondary_sem = SemanticsNode::new(
        config.secondary_pane_id,
        Role::Region,
        config.secondary_label.clone(),
    )
    .with_bounds(metrics.secondary_rect);
    if !config.secondary_children.is_empty() {
        secondary_sem = secondary_sem.with_children(config.secondary_children.clone());
    }
    let secondary_layout = taffy::Style {
        flex_grow: 1.0,
        min_size: zero_min,
        ..Default::default()
    };
    tree.add_overlay_child(
        config.container_id,
        PartSpec::new(config.secondary_pane_id)
            .z_index(z + 1)
            .layout(secondary_layout)
            .interactive(false)
            .semantics(secondary_sem),
        metrics.secondary_rect,
    );

    let handle_sem = resizable.semantics_node_controlling(
        config.handle_label.clone(),
        metrics.handle_rect,
        config.primary_pane_id,
    );
    let trailing = if resizable.is_primary_at_end() {
        metrics.primary_rect
    } else {
        metrics.secondary_rect
    };
    let leading_hit = match resizable.orientation() {
        Orientation::Horizontal => trailing.x - metrics.handle_rect.x,
        Orientation::Vertical => trailing.y - metrics.handle_rect.y,
    };
    let handle_spec = overlay_handle_part(
        resizable,
        resizable.orientation(),
        metrics.handle_rect,
        leading_hit,
        handle_sem,
        tokens,
    )
    .z_index(z + 2);
    tree.with_rounded_overlay_clip(frame.inner, frame.inner_radius, |tree| {
        tree.add_overlay_child(config.container_id, handle_spec, metrics.handle_rect);
    });

    metrics
}
