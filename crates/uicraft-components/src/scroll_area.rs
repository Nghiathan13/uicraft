//! Neutral ScrollArea recipe — focusable `Role::Region` clipped viewport + slim WCAG-verified
//! vertical scrollbar track & draggable `Role::ScrollBar` thumb (`r=8 · font=12`).
//! Installed via `uicraft add scroll-area`. Override `[parts.scroll_area]`, `[parts.scroll_area_track]`,
//! or `[parts.scroll_area_thumb]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub const SCROLLBAR_MIN_THUMB: f64 = 24.0;
const SCROLLBAR_RESERVE: f64 = 10.0;
const SCROLLBAR_TRACK_END_INSET: f64 = 2.0;
const SCROLLBAR_WIDTH: f64 = 6.0;

/// Configuration for [`mount_scroll_area`].
#[derive(Debug, Clone)]
pub struct ScrollAreaRenderConfig {
    pub label: Cow<'static, str>,
    pub labelled_by: Option<NodeId>,
    pub v_scrollbar_label: Cow<'static, str>,
    pub v_track_id: Option<NodeId>,
    pub z_index: i32,
    pub children: Vec<NodeId>,
}

impl Default for ScrollAreaRenderConfig {
    fn default() -> Self {
        Self {
            label: Cow::Borrowed("Scrollable region"),
            labelled_by: None,
            v_scrollbar_label: Cow::Borrowed("Vertical Scrollbar"),
            v_track_id: None,
            z_index: 1,
            children: Vec::new(),
        }
    }
}

impl ScrollAreaRenderConfig {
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

    pub fn with_vertical_scrollbar_label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.v_scrollbar_label = label.into();
        self
    }

    pub const fn with_vertical_track(mut self, track_id: Option<NodeId>) -> Self {
        self.v_track_id = track_id;
        self
    }

    pub const fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = NodeId>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// Computed layout regions of a mounted `ScrollArea` inside `bounds`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollAreaMetrics {
    pub container_rect: Rect,
    pub viewport_rect: Rect,
    pub content_rect: Rect,
    pub v_track_rect: Rect,
    pub v_thumb_rect: Option<Rect>,
}

/// Compute the clipped viewport, scrolled content origin, and vertical scrollbar track/thumb
/// rectangles for `bounds`.
pub fn scroll_area_metrics(bounds: Rect, area: &ScrollArea) -> ScrollAreaMetrics {
    let inner_rect = inner_rect(bounds);
    let v_track_rect = Rect {
        x: (inner_rect.x + inner_rect.width - SCROLLBAR_WIDTH - 2.0).max(inner_rect.x),
        y: inner_rect.y + SCROLLBAR_TRACK_END_INSET,
        width: inner_rect.width.min(SCROLLBAR_WIDTH),
        height: (inner_rect.height - 2.0 * SCROLLBAR_TRACK_END_INSET).max(0.0),
    };
    let v_thumb_rect = area
        .vertical_thumb(v_track_rect.height)
        .map(|(thumb_y, thumb_h)| Rect {
            x: v_track_rect.x,
            y: v_track_rect.y + thumb_y,
            width: v_track_rect.width,
            height: thumb_h,
        });
    let sb_reserve = if v_thumb_rect.is_some() {
        SCROLLBAR_RESERVE
    } else {
        0.0
    };
    let viewport_rect = Rect {
        x: inner_rect.x,
        y: inner_rect.y,
        width: (inner_rect.width - sb_reserve).max(0.0),
        height: inner_rect.height,
    };
    let content_rect = Rect {
        x: viewport_rect.x - area.offset_x(),
        y: viewport_rect.y - area.offset_y(),
        width: area.content().width.max(viewport_rect.width),
        height: area.content().height.max(viewport_rect.height),
    };
    ScrollAreaMetrics {
        container_rect: bounds,
        viewport_rect,
        content_rect,
        v_track_rect,
        v_thumb_rect,
    }
}

fn inner_rect(bounds: Rect) -> Rect {
    Rect {
        x: bounds.x + 1.0,
        y: bounds.y + 1.0,
        width: (bounds.width - 2.0).max(0.0),
        height: (bounds.height - 2.0).max(0.0),
    }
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

/// Neutral container style (`[parts.scroll_area]` -> `[parts.card]`) with the shared surface
/// border and keyboard `FOCUS_VISIBLE` focus ring.
pub fn scroll_area_container_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("scroll_area") {
        return custom;
    }
    let base = tokens.themed("scroll_area", ThemeRole::Surface);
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

/// Neutral vertical scrollbar track style (`[parts.scroll_area_track]`).
pub fn scroll_area_track_style(tokens: &GeistTokens) -> Style {
    let default = Style::new().base(BoxStyle::new().bg(tokens.surface_elevated).radius(3.0));
    tokens.themed_only("scroll_area_track", default)
}

/// Neutral scrollbar thumb style (`[parts.scroll_area_thumb]`) with WCAG 2.2 AA `>= 3.0:1` UI
/// contrast across resting, hover, pressed, and focus-visible states.
pub fn scroll_area_thumb_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("scroll_area_thumb") {
        return custom;
    }
    let track_resolved = scroll_area_track_style(tokens).resolve(&PartState::new());
    let track_bg = match track_resolved.background {
        Some(Background::Solid(color)) if color.a > 0 => color,
        _ => tokens.surface,
    };
    let bgs = [tokens.surface, track_bg];
    let rest_thumb = contrast_ui_on(
        &[
            tokens.border_strong,
            tokens.border_active,
            tokens.fg_muted,
            tokens.fg,
        ],
        &bgs,
        tokens.fg,
    );
    let hover_thumb = contrast_ui_on(
        &[tokens.fg_muted, tokens.primary_hover, tokens.fg],
        &bgs,
        tokens.fg,
    );
    let hover_thumb = if hover_thumb == rest_thumb {
        contrast_ui_on(&[tokens.primary_hover, tokens.fg], &bgs, tokens.fg)
    } else {
        hover_thumb
    };
    let active_thumb = contrast_ui_on(&[tokens.fg, tokens.primary_bg], &bgs, tokens.fg);
    let ring = contrast_ring(tokens, track_bg);

    Style::new()
        .base(BoxStyle::new().bg(rest_thumb).radius(3.0))
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(hover_thumb))
        .when(PartStateFlags::PRESSED, BoxStyle::new().bg(active_thumb))
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 1.0, ring),
        )
}

/// Jump `area`'s vertical scroll offset so the thumb centers on `pointer_y` inside `track_rect`.
pub fn scroll_area_track_jump(
    area: &mut ScrollArea,
    track_rect: Rect,
    pointer_y: f64,
) -> Vec<Effect> {
    let Some((_, thumb_h)) = area.vertical_thumb(track_rect.height) else {
        return Vec::new();
    };
    let target_top = pointer_y - track_rect.y - thumb_h * 0.5;
    area.scroll_vertical_thumb_to(target_top, track_rect.height)
}

/// Dispatch a mounted area's wheel, track, thumb, keyboard and accessibility input.
/// The optional track is registered on [`ScrollArea::with_vertical_track`].
/// `None` allows the host to continue routing unrelated input.
pub fn handle_scroll_area_event(
    tree: &UnstyledTree,
    area: &mut ScrollArea,
    event: &InputEvent,
) -> Option<Vec<Effect>> {
    if matches!(event, InputEvent::WindowFocused(false)) && area.is_dragging() {
        return Some(area.handle_event(event, 0.0));
    }
    let bounds = tree.bounds_of(area.area_id())?;
    let metrics = scroll_area_metrics(bounds, area);
    let track = metrics.v_track_rect;
    let thumb_is_mounted = tree.bounds_of(area.v_thumb_id()).is_some();
    let owns_thumb = |id| thumb_is_mounted && id == area.v_thumb_id();
    let owns_track = |id| Some(id) == area.v_track_id() && tree.bounds_of(id).is_some();
    let owns_view = |id| id == area.area_id() || owns_thumb(id) || owns_track(id);

    match event {
        InputEvent::PointerDown {
            button: PointerButton::Primary,
            target: Some(id),
            position,
        } if owns_track(*id) && !area.vertical_track_drag_enabled() => {
            let mut effects = scroll_area_track_jump(area, track, position.y);
            effects.extend(area.handle_event_on_tracks(event, track, Rect::default()));
            return Some(effects);
        }
        InputEvent::PointerDown {
            button: PointerButton::Primary,
            target,
            ..
        } => {
            if !target.is_some_and(owns_view) {
                if area.is_focused() {
                    area.set_focused(false);
                    return Some(vec![Effect::ClearFocus, Effect::RequestRedraw]);
                }
                return None;
            }
        }
        InputEvent::PointerMoved { .. }
        | InputEvent::PointerUp {
            button: PointerButton::Primary,
            ..
        } if area.is_dragging() => {}
        InputEvent::PointerWheel {
            target: Some(id), ..
        } if owns_view(*id) || tree.is_descendant_of(*id, area.area_id()) => {}
        InputEvent::KeyDown { key, modifiers, .. }
            if !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.meta
                && (area.is_focused()
                    && matches!(
                        key,
                        Key::ArrowUp
                            | Key::ArrowDown
                            | Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::PageUp
                            | Key::PageDown
                            | Key::Space
                            | Key::Home
                            | Key::End
                    )
                    || area.is_dragging() && *key == Key::Escape) => {}
        InputEvent::SemanticAction { target, .. }
            if *target == area.area_id() || owns_thumb(*target) => {}
        _ => return None,
    }
    Some(area.handle_event_on_tracks(event, track, Rect::default()))
}

/// Cursor override for the duration of a captured scrollbar drag, including outside the area.
pub fn scroll_area_drag_cursor(area: &ScrollArea) -> Option<CursorIcon> {
    area.is_dragging().then_some(CursorIcon::Grabbing)
}

/// Mount selectable or interactive content in the same clipped, translated viewport as the canvas.
pub fn with_scroll_area_content(
    tree: &mut UnstyledTree,
    metrics: ScrollAreaMetrics,
    tokens: &GeistTokens,
    mount: impl FnOnce(&mut UnstyledTree, Rect),
) {
    let inner = inner_rect(metrics.container_rect);
    let radius = scroll_area_inner_radius(tokens);
    tree.with_rounded_overlay_clip(inner, radius, |tree| {
        tree.with_rounded_overlay_clip(metrics.viewport_rect, 0.0, |tree| {
            mount(tree, metrics.content_rect);
        });
    });
}

fn scroll_area_inner_radius(tokens: &GeistTokens) -> f32 {
    (scroll_area_container_style(tokens)
        .resolve(&PartState::new())
        .radius
        .unwrap_or(tokens.radius_ctrl)
        - 1.0)
        .max(0.0)
}

/// Mount a complete accessible `ScrollArea` into `tree` with:
/// - Focusable `Role::Region` container (`area.area_id()`, `scroll_area_container_style`)
/// - Clipped inner viewport translating `render_content` by `(-area.offset_x(), -area.offset_y())`
/// - Optional clickable vertical track + draggable `Role::ScrollBar` thumb (`area.v_thumb_id()`,
///   `controls = [area.area_id()]`, `Orientation::Vertical`, live value & `value_text`)
pub fn mount_scroll_area(
    tree: &mut UnstyledTree,
    area: &ScrollArea,
    bounds: Rect,
    config: &ScrollAreaRenderConfig,
    tokens: &GeistTokens,
    render_content: impl FnMut(&mut PaintCx<'_>, Rect) + 'static,
) -> ScrollAreaMetrics {
    mount_scroll_area_with_visibility(tree, area, bounds, config, tokens, true, render_content)
}

/// Mount a viewport with hover-revealed scrollbars and synchronize its size before painting.
pub fn mount_interactive_scroll_area(
    tree: &mut UnstyledTree,
    area: &mut ScrollArea,
    bounds: Rect,
    config: &ScrollAreaRenderConfig,
    tokens: &GeistTokens,
    pointer: Option<Point>,
    render_content: impl FnMut(&mut PaintCx<'_>, Rect) + 'static,
) -> ScrollAreaMetrics {
    let inner = inner_rect(bounds);
    let content = area.content();
    let overflow = content.height > inner.height && inner.height > 2.0 * SCROLLBAR_TRACK_END_INSET;
    let width = if overflow {
        (inner.width - SCROLLBAR_RESERVE).max(0.0)
    } else {
        inner.width
    };
    let _ = area.set_sizes(
        Size {
            width,
            height: inner.height,
        },
        content,
    );
    let visible = area.is_dragging() || pointer.is_some_and(|point| bounds.contains(point));
    mount_scroll_area_with_visibility(tree, area, bounds, config, tokens, visible, render_content)
}

fn mount_scroll_area_with_visibility(
    tree: &mut UnstyledTree,
    area: &ScrollArea,
    bounds: Rect,
    config: &ScrollAreaRenderConfig,
    tokens: &GeistTokens,
    scrollbar_visible: bool,
    mut render_content: impl FnMut(&mut PaintCx<'_>, Rect) + 'static,
) -> ScrollAreaMetrics {
    let metrics = scroll_area_metrics(bounds, area);
    let z = config.z_index.max(1);
    let container_style = scroll_area_container_style(tokens);
    let inner_radius = scroll_area_inner_radius(tokens);
    let inner_clip_rect = inner_rect(bounds);
    let viewport_clip = metrics.viewport_rect;
    let content_rect = metrics.content_rect;

    let mut sem_children = config.children.clone();
    if metrics.v_thumb_rect.is_some()
        && !sem_children.is_empty()
        && !sem_children.contains(&area.v_thumb_id())
    {
        sem_children.push(area.v_thumb_id());
    }
    let mut container_sem = area
        .area_semantics(config.label.clone(), bounds, sem_children)
        .with_focusable(true);
    if let Some(label_id) = config.labelled_by {
        container_sem = container_sem.with_labelled_by([label_id]);
    }

    let container_spec = PartSpec::new(area.area_id())
        .z_index(z)
        .interactive(true)
        .cursor(CursorIcon::Default)
        .semantics(container_sem)
        .style(container_style)
        .render_slot(move |cx, _, _| {
            cx.push_rounded_clip(inner_clip_rect, inner_radius);
            cx.push_clip(viewport_clip);
            render_content(cx, content_rect);
            cx.pop_clip();
            cx.pop_clip();
        });
    tree.add_overlay(container_spec, bounds);

    if let Some(thumb_rect) = metrics.v_thumb_rect {
        if let Some(track_id) = config.v_track_id.or_else(|| area.v_track_id()) {
            let track_style = scroll_area_track_style(tokens);
            tree.add_overlay_child(
                area.area_id(),
                PartSpec::new(track_id)
                    .z_index(z + 1)
                    .interactive(true)
                    .cursor(
                        if area.vertical_track_drag_enabled() && area.v_track_id() == Some(track_id)
                        {
                            CursorIcon::Grab
                        } else {
                            CursorIcon::Default
                        },
                    )
                    .render_slot(move |cx, rect, state| {
                        if scrollbar_visible || state.is_hovered() {
                            track_style.resolve(state).paint(cx, rect, None);
                        }
                    }),
                metrics.v_track_rect,
            );
        }
        let thumb_spec = thumb_part(
            area.v_thumb_id(),
            scrollbar_visible,
            area.is_dragging_vertical(),
            tokens,
        )
        .z_index(z + 2)
        .semantics(
            area.vertical_scrollbar_semantics(config.v_scrollbar_label.clone(), thumb_rect)
                .with_focusable(true),
        );
        tree.add_overlay_child(area.area_id(), thumb_spec, thumb_rect);
    }

    metrics
}

pub fn scrollbar_thumb_part(
    area: &ScrollArea,
    thumb_id: NodeId,
    viewport_rect: Rect,
    tokens: &GeistTokens,
) -> Option<(PartSpec, Rect)> {
    let thumb = area.vertical_thumb(viewport_rect.height)?;
    let (spec, rect) = vertical_thumb_part(thumb_id, viewport_rect, thumb, true, tokens);
    let mut semantics = area.vertical_scrollbar_semantics("Vertical Scrollbar", rect);
    semantics.id = thumb_id;
    let dragging = area.is_dragging_vertical();
    Some((
        spec.cursor(if dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        })
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, dragging))
        .semantics(semantics),
        rect,
    ))
}

pub fn scroll_model_thumb_part(
    model: &ScrollModel,
    thumb_id: NodeId,
    viewport_rect: Rect,
    tokens: &GeistTokens,
) -> Option<(PartSpec, Rect)> {
    let thumb = model.vertical_thumb(viewport_rect.height, SCROLLBAR_MIN_THUMB)?;
    Some(vertical_thumb_part(
        thumb_id,
        viewport_rect,
        thumb,
        true,
        tokens,
    ))
}

/// An overlay thumb flush with the viewport edge. It appears on viewport hover,
/// while pressed, or while focused. Its hit area supports direct pointer entry.
pub fn scroll_model_overlay_thumb_part(
    model: &ScrollModel,
    thumb_id: NodeId,
    viewport_rect: Rect,
    pointer_inside: bool,
    tokens: &GeistTokens,
) -> Option<(PartSpec, Rect)> {
    let thumb = model.vertical_thumb(viewport_rect.height, SCROLLBAR_MIN_THUMB)?;
    let (part, mut rect) =
        vertical_thumb_part(thumb_id, viewport_rect, thumb, pointer_inside, tokens);
    rect.x = viewport_rect.x + viewport_rect.width - rect.width;
    Some((part, rect))
}

fn vertical_thumb_part(
    thumb_id: NodeId,
    viewport_rect: Rect,
    (thumb_y, thumb_h): (f64, f64),
    visible: bool,
    tokens: &GeistTokens,
) -> (PartSpec, Rect) {
    let rect = Rect {
        x: viewport_rect.x + viewport_rect.width - 8.0,
        y: viewport_rect.y + thumb_y,
        width: SCROLLBAR_WIDTH,
        height: thumb_h,
    };
    (thumb_part(thumb_id, visible, false, tokens), rect)
}

fn thumb_part(thumb_id: NodeId, visible: bool, dragging: bool, tokens: &GeistTokens) -> PartSpec {
    let style = scroll_area_thumb_style(tokens);
    let spec = PartSpec::new(thumb_id)
        .z_index(10)
        .interactive(true)
        .cursor(if dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        })
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, dragging));
    if visible {
        spec.style(style)
    } else {
        spec.render_slot(move |cx, rect, state| {
            if state.is_pressed() || state.is_focus_visible() {
                style.resolve(state).paint(cx, rect, None);
            }
        })
    }
}
