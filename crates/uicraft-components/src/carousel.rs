//! Neutral Carousel recipe — WAI-ARIA APG Region + Header Controls (Pause/Play, Prev, Next) +
//! Active Slide TabPanel Stage + TabList Dots + Live Status Footer (`font=12 · r=8`).
//! Installed via `uicraft add carousel`. Override `[parts.carousel]`, `[parts.carousel_stage]`,
//! `[parts.carousel_nav]`, or `[parts.carousel_dot]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

const PREV_CHEVRON_SVG: &str = LucideIcon::ChevronLeft.svg();
const NEXT_CHEVRON_SVG: &str = LucideIcon::ChevronRight.svg();
const PAUSE_SVG: &str = LucideIcon::Pause.svg();
const PLAY_SVG: &str = LucideIcon::Play.svg();
const PICKER_SIZE: f64 = 24.0;

/// Vector chevron icon for the previous-slide button.
#[inline]
pub const fn carousel_prev_svg() -> &'static str {
    PREV_CHEVRON_SVG
}

/// Vector chevron icon for the next-slide button.
#[inline]
pub const fn carousel_next_svg() -> &'static str {
    NEXT_CHEVRON_SVG
}

/// Vector pause icon shown while automatic slide rotation is active.
#[inline]
pub const fn carousel_pause_svg() -> &'static str {
    PAUSE_SVG
}

/// Vector play icon shown while automatic slide rotation is paused by the user.
#[inline]
pub const fn carousel_play_svg() -> &'static str {
    PLAY_SVG
}

/// Content model for a single rendered slide in [`mount_carousel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarouselSlide {
    pub eyebrow: Cow<'static, str>,
    pub title: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub meta: Cow<'static, str>,
}

impl CarouselSlide {
    pub fn new(
        eyebrow: impl Into<Cow<'static, str>>,
        title: impl Into<Cow<'static, str>>,
        description: impl Into<Cow<'static, str>>,
        meta: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            eyebrow: eyebrow.into(),
            title: title.into(),
            description: description.into(),
            meta: meta.into(),
        }
    }
}

/// Configuration for [`mount_carousel`].
#[derive(Debug, Clone)]
pub struct CarouselRenderConfig {
    pub label: Cow<'static, str>,
    pub heading: Cow<'static, str>,
    pub heading_id: Option<NodeId>,
    pub stage_id: Option<NodeId>,
    pub slide_content_ids: Option<[NodeId; 4]>,
    pub status_detail: Option<Cow<'static, str>>,
    pub z_index: i32,
}

impl CarouselRenderConfig {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        let label = label.into();
        Self {
            heading: label.clone(),
            label,
            heading_id: None,
            stage_id: None,
            slide_content_ids: None,
            status_detail: None,
            z_index: 1,
        }
    }

    pub fn with_heading(mut self, heading: impl Into<Cow<'static, str>>) -> Self {
        self.heading = heading.into();
        self
    }

    pub const fn with_heading_id(mut self, id: NodeId) -> Self {
        self.heading_id = Some(id);
        self
    }

    pub const fn with_stage_id(mut self, id: NodeId) -> Self {
        self.stage_id = Some(id);
        self
    }

    /// Mount accessible text inside the active slide in eyebrow, title, description, meta order.
    pub const fn with_slide_content_ids(mut self, ids: [NodeId; 4]) -> Self {
        self.slide_content_ids = Some(ids);
        self
    }

    pub fn with_status_detail(mut self, detail: impl Into<Cow<'static, str>>) -> Self {
        self.status_detail = Some(detail.into());
        self
    }

    pub const fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }
}

/// Computed layout regions of a mounted `Carousel` inside `bounds`.
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselMetrics {
    pub container_rect: Rect,
    pub header_rect: Rect,
    pub heading_rect: Rect,
    pub pause_rect: Option<Rect>,
    pub prev_rect: Rect,
    pub next_rect: Rect,
    pub stage_rect: Rect,
    pub footer_rect: Rect,
    pub tablist_rect: Rect,
    pub status_rect: Rect,
    pub dot_rects: Vec<Rect>,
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

fn contrast_border(tokens: &GeistTokens, preferred: Option<Color>, bg: Color) -> Color {
    if let Some(color) = preferred
        && meets_wcag(color, tokens.canvas, WcagLevel::UiComponent)
        && meets_wcag(color, tokens.surface, WcagLevel::UiComponent)
        && meets_wcag(color, bg, WcagLevel::UiComponent)
    {
        return color;
    }
    contrast_ui_on(
        &[
            tokens.border_strong,
            tokens.border_active,
            tokens.fg_muted,
            tokens.fg,
        ],
        &[tokens.canvas, tokens.surface, bg],
        tokens.fg,
    )
}

/// Outer carousel region style (`[parts.carousel]` -> `[parts.card]`), using `tokens.surface`,
/// WCAG-verified outer border, and `tokens.radius_ctrl`.
pub fn carousel_container_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("carousel") {
        return custom;
    }
    let base = tokens.themed("carousel", ThemeRole::Surface);
    let mut resolved = base.resolve(&PartState::new());
    let bg = tokens.surface;
    let fg = verified_fg(tokens.fg, bg, tokens);
    resolved = resolved.bg(bg).radius(tokens.radius_ctrl).text(
        resolved.font_size.unwrap_or(tokens.font_size),
        resolved.font_bold.unwrap_or(false),
        resolved.text_color.unwrap_or_else(|| GeistTokens::rgb(fg)),
    );
    base.base(resolved)
}

/// Inner active-slide stage style (`[parts.carousel_stage]`) with an elevated surface and the shared neutral border.
pub fn carousel_stage_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("carousel_stage") {
        return custom;
    }
    let bg = tokens.surface_elevated;
    let fg = verified_fg(tokens.fg, bg, tokens);
    let ring = contrast_ring(tokens, bg);
    let radius = (tokens.radius_ctrl - 2.0).max(4.0);
    Style::new()
        .base(
            BoxStyle::new()
                .bg(bg)
                .border(1.0, tokens.border)
                .radius(radius)
                .text(tokens.font_size, false, GeistTokens::rgb(fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, ring),
        )
}

/// Interactive button style for Carousel header controls (`[parts.carousel_nav]` -> `[parts.button]`).
pub fn carousel_nav_button_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("carousel_nav") {
        return custom;
    }
    let base = tokens.themed("carousel_nav", ThemeRole::Control);
    let mut resting = base.resolve(&PartState::new());
    let resting_bg = match resting.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface_elevated,
    };
    let resting_fg = verified_fg(
        resting
            .text_color
            .map_or(tokens.fg, |(r, g, b)| Color::from_rgb8(r, g, b)),
        resting_bg,
        tokens,
    );
    resting = resting
        .bg(resting_bg)
        .radius(resting.radius.unwrap_or(tokens.radius_ctrl))
        .text(tokens.font_size, false, GeistTokens::rgb(resting_fg));

    let hover_bg = tokens.surface_hover;
    let pressed_bg = tokens.surface_pressed;
    let ring = contrast_ring(tokens, pressed_bg);

    base.base(resting)
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(hover_bg).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(verified_fg(tokens.fg, hover_bg, tokens)),
            ),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(pressed_bg).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(verified_fg(tokens.fg, pressed_bg, tokens)),
            ),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(tokens.surface_disabled)
                .border(1.0, tokens.border_disabled)
                .text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_disabled),
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        )
}

pub fn carousel_dot_style(active: bool, tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("carousel_dot") {
        return custom;
    }
    let bgs = [tokens.canvas, tokens.surface, tokens.surface_elevated];
    let rest_fill = if active {
        contrast_ui_on(&[tokens.fg, tokens.primary_bg], &bgs, tokens.fg)
    } else {
        contrast_ui_on(
            &[
                tokens.border_strong,
                tokens.border_active,
                tokens.fg_muted,
                tokens.fg,
            ],
            &bgs,
            tokens.fg_muted,
        )
    };
    let hover_fill = if active {
        contrast_ui_on(&[tokens.primary_hover, tokens.fg], &bgs, rest_fill)
    } else {
        let candidate = contrast_ui_on(
            &[tokens.fg_muted, tokens.primary_hover, tokens.fg],
            &bgs,
            tokens.fg,
        );
        if candidate == rest_fill {
            contrast_ui_on(&[tokens.primary_hover, tokens.fg], &bgs, tokens.fg)
        } else {
            candidate
        }
    };
    let ring = contrast_ring(tokens, tokens.surface);

    Style::new()
        .base(BoxStyle::new().bg(rest_fill).radius(4.0))
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(hover_fill))
        .when(PartStateFlags::PRESSED, BoxStyle::new().bg(tokens.fg))
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, ring),
        )
}

pub fn carousel_nav_button_part(
    id: NodeId,
    symbol: &'static str,
    aria_label: &'static str,
    disabled: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(!disabled)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
        .text(symbol)
        .semantics(SemanticsNode::new(id, Role::Button, aria_label).with_disabled(disabled))
        .style(carousel_nav_button_style(tokens))
}

/// Vector icon navigation button part (`Previous slide` / `Next slide`) for mounted carousels.
fn carousel_vector_button_part(
    semantics: SemanticsNode,
    svg: &'static str,
    pressed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let id = semantics.id;
    let disabled = semantics.disabled;
    let style = carousel_nav_button_style(tokens);
    let style_for_paint = style.clone();
    let icon = SvgIcon::parse(svg).ok();
    let icon_size = f64::from(tokens.icon_size);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;

    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, !disabled && pressed)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let resolved = style_for_paint.resolve(state);
            let color = if is_disabled {
                fg_disabled
            } else {
                resolved
                    .text_color
                    .map_or(fg, |(r, g, b)| Color::from_rgb8(r, g, b))
            };
            let sz = icon_size.min(rect.width).min(rect.height);
            if sz > 0.0
                && let Some(svg_icon) = &icon
            {
                cx.draw_svg(
                    Rect {
                        x: rect.x + ((rect.width - sz) * 0.5).round(),
                        y: rect.y + ((rect.height - sz) * 0.5).round(),
                        width: sz,
                        height: sz,
                    },
                    svg_icon.clone(),
                    color,
                );
            }
        })
}

/// Rotation control (`WCAG 2.2.2`) with an icon and accessible name matching the next action.
pub fn carousel_pause_button_part(
    carousel: &Carousel,
    id: NodeId,
    tokens: &GeistTokens,
) -> PartSpec {
    let paused = !carousel.is_rotation_requested();
    let mut sem = carousel
        .pause_button_semantics(Rect::default())
        .unwrap_or_else(|| {
            SemanticsNode::new(
                id,
                Role::Button,
                if paused {
                    "Start automatic slide rotation"
                } else {
                    "Pause automatic slide rotation"
                },
            )
        });
    sem.id = id;
    let svg = if paused {
        carousel_play_svg()
    } else {
        carousel_pause_svg()
    };
    carousel_vector_button_part(sem, svg, carousel.is_pressed(id), tokens)
}

pub fn carousel_dot_part(id: NodeId, active: bool, index: usize, tokens: &GeistTokens) -> PartSpec {
    build_dot_part(
        SemanticsNode::new(id, Role::Tab, format!("Slide {}", index + 1)).with_selected(active),
        active,
        false,
        tokens,
    )
}

fn build_dot_part(
    semantics: SemanticsNode,
    active: bool,
    pressed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let id = semantics.id;
    let style = carousel_dot_style(active, tokens);
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(PICKER_SIZE as f32),
                height: taffy::Dimension::length(PICKER_SIZE as f32),
            },
            ..Default::default()
        })
        .interactive(true)
        .cursor(CursorIcon::Pointer)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, active)
                .with_flag(PartStateFlags::PRESSED, pressed),
        )
        .semantics(semantics)
        .render_slot(move |cx, rect, state| {
            let width = (if active { PICKER_SIZE } else { 8.0 }).min(rect.width);
            let height = 8.0_f64.min(rect.height);
            if width > 0.0 && height > 0.0 {
                style.resolve(state).paint(
                    cx,
                    Rect {
                        x: rect.x + (rect.width - width) * 0.5,
                        y: rect.y + (rect.height - height) * 0.5,
                        width,
                        height,
                    },
                    None,
                );
            }
        })
}

fn char_width_em(ch: char) -> f32 {
    if ch == ' ' {
        0.30
    } else if matches!(
        ch,
        'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '|' | '\''
    ) {
        0.38
    } else if matches!(
        ch,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | 'G' | 'O' | 'Q' | 'D'
    ) {
        0.84
    } else if ch.is_ascii_uppercase() {
        0.70
    } else if ch.is_ascii() {
        0.58
    } else if (ch as u32) >= 0x2E80 {
        1.0
    } else {
        0.65
    }
}

fn estimate_badge_width(text: &str, font_size: f32) -> f64 {
    let raw: f32 = text.chars().map(char_width_em).sum::<f32>() * font_size;
    (f64::from(raw) * 1.2 + 20.0).ceil().max(48.0)
}

/// Compute the layout rectangles for a mounted [`Carousel`] within `bounds`.
pub fn carousel_metrics(
    bounds: Rect,
    carousel: &Carousel,
    tokens: &GeistTokens,
) -> CarouselMetrics {
    let pad = (f64::from(tokens.pad_x) * 2.0).max(12.0);
    let gap = f64::from(tokens.gap);
    let section_gap = (gap * 1.5).max(8.0);
    let ctrl_h = f64::from(tokens.ctrl_height);
    let footer_h = f64::from(tokens.line_height).max(24.0);

    let inner_x = bounds.x + pad;
    let inner_w = (bounds.width - pad * 2.0).max(0.0);
    let inner_top = bounds.y + pad;
    let inner_h = (bounds.height - pad * 2.0).max(0.0);

    let header_h = ctrl_h.min(inner_h);
    let header_rect = Rect {
        x: inner_x,
        y: inner_top,
        width: inner_w,
        height: header_h,
    };

    let has_pause = carousel.pause_button_id().is_some();
    let btn_sz = ctrl_h.min(inner_w * 0.25).max(0.0);
    let controls_w = if has_pause {
        btn_sz * 3.0 + gap * 2.0
    } else {
        btn_sz * 2.0 + gap
    };
    let next_rect = Rect {
        x: header_rect.x + (header_rect.width - btn_sz).max(0.0),
        y: header_rect.y,
        width: btn_sz,
        height: header_h,
    };
    let prev_rect = Rect {
        x: (next_rect.x - gap - btn_sz).max(header_rect.x),
        y: header_rect.y,
        width: btn_sz,
        height: header_h,
    };
    let pause_rect = has_pause.then(|| Rect {
        x: (prev_rect.x - gap - btn_sz).max(header_rect.x),
        y: header_rect.y,
        width: btn_sz,
        height: header_h,
    });
    let heading_rect = Rect {
        x: header_rect.x,
        y: header_rect.y,
        width: (header_rect.width - controls_w - gap).max(0.0),
        height: header_h,
    };

    let actual_footer_h = footer_h.min((inner_h - header_h).max(0.0));
    let footer_y = bounds.y + bounds.height - pad - actual_footer_h;
    let footer_rect = Rect {
        x: inner_x,
        y: footer_y.max(header_rect.y + header_h),
        width: inner_w,
        height: actual_footer_h,
    };

    let stage_top = header_rect.y + header_rect.height + section_gap;
    let stage_bottom = (footer_rect.y - section_gap).max(stage_top);
    let stage_rect = Rect {
        x: inner_x,
        y: stage_top,
        width: inner_w,
        height: (stage_bottom - stage_top).max(0.0),
    };

    let dot_gap = 8.0;
    let dot_h = PICKER_SIZE.min(actual_footer_h);
    let dot_y = footer_rect.y + (actual_footer_h - dot_h) * 0.5;
    let count = carousel.slide_count();
    let mut dot_rects = Vec::with_capacity(count);
    let mut cur_x = footer_rect.x;
    for _ in 0..count {
        let width = PICKER_SIZE.min((footer_rect.x + footer_rect.width - cur_x).max(0.0));
        dot_rects.push(Rect {
            x: cur_x,
            y: dot_y,
            width,
            height: dot_h,
        });
        cur_x += PICKER_SIZE + dot_gap;
    }
    let tablist_w = if count == 0 {
        0.0
    } else {
        (cur_x - dot_gap - footer_rect.x).max(0.0)
    };
    let tablist_rect = Rect {
        x: footer_rect.x,
        y: footer_rect.y,
        width: tablist_w.min(footer_rect.width),
        height: actual_footer_h,
    };
    let status_x =
        (tablist_rect.x + tablist_rect.width + gap).min(footer_rect.x + footer_rect.width);
    let status_rect = Rect {
        x: status_x,
        y: footer_rect.y,
        width: (footer_rect.x + footer_rect.width - status_x).max(0.0),
        height: actual_footer_h,
    };

    CarouselMetrics {
        container_rect: bounds,
        header_rect,
        heading_rect,
        pause_rect,
        prev_rect,
        next_rect,
        stage_rect,
        footer_rect,
        tablist_rect,
        status_rect,
        dot_rects,
    }
}

/// Mount a complete accessible `Carousel` into `tree` following WAI-ARIA APG & WCAG 2.2:
/// - `Role::Region` container (`carousel_container_style`)
/// - Header bar with heading, optional `Pause/Play` button (`WCAG 2.2.2`), and vector `Prev`/`Next` buttons
/// - Active slide stage (`Role::TabPanel` when `slide_panel_id` is set, else `Role::Group`) rendering ONLY the active slide
/// - Footer bar with `Role::TabList` pill/dot pickers (`Role::Tab`) and live `Role::Status` (`Off` during rotation, `Polite` when paused)
pub fn mount_carousel(
    tree: &mut UnstyledTree,
    carousel: &Carousel,
    slides: &[CarouselSlide],
    bounds: Rect,
    config: &CarouselRenderConfig,
    tokens: &GeistTokens,
) -> CarouselMetrics {
    let metrics = carousel_metrics(bounds, carousel, tokens);
    let z = config.z_index.max(1);
    let region_id = carousel.region_id();
    let active_slide = slides
        .get(carousel.active_index())
        .or_else(|| slides.first())
        .cloned();
    let stage_id = carousel.slide_panel_id().or(config.stage_id);

    let mut region_children = Vec::with_capacity(7);
    if let Some(hid) = config.heading_id {
        region_children.push(hid);
    }
    if let Some(pid) = carousel.pause_button_id() {
        region_children.push(pid);
    }
    region_children.push(carousel.prev_id());
    region_children.push(carousel.next_id());
    region_children.push(carousel.tablist_id());
    if let Some(sid) = stage_id {
        region_children.push(sid);
    }
    region_children.push(carousel.status_id());

    let container_style = carousel_container_style(tokens);
    let container_resolved = container_style.resolve(&PartState::new());
    let container_bg = match container_resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let heading_fg = verified_fg(tokens.fg, container_bg, tokens);
    let heading_size = (tokens.font_size + 2.0).max(14.0);
    let heading_style = TextStyle::new(heading_size, GeistTokens::rgb(heading_fg))
        .weight(600)
        .line_height(1.3)
        .overflow(TextOverflow::Ellipsis);
    let heading_text = config.heading.clone();
    let heading_rect = metrics.heading_rect;
    let draw_heading_on_container = config.heading_id.is_none();
    let stage_style = carousel_stage_style(tokens);
    let draw_stage_on_container = stage_id.is_none();

    let mut region_sem = carousel.region_semantics(config.label.clone(), bounds, region_children);
    if let Some(heading_id) = config.heading_id {
        region_sem = region_sem.with_labelled_by([heading_id]);
    }
    let mut region_spec = PartSpec::new(region_id)
        .z_index(z)
        .interactive(false)
        .semantics(region_sem)
        .style(container_style);

    if draw_heading_on_container || draw_stage_on_container {
        let slide_for_bg = active_slide.clone();
        let t_bg = tokens.clone();
        let stage_rect = metrics.stage_rect;
        let stage_style_bg = stage_style.clone();
        region_spec = region_spec.render_slot(move |cx, _, _| {
            if draw_heading_on_container && heading_rect.width > 0.0 && heading_rect.height > 0.0 {
                let lh = f64::from(t_bg.line_height + 2.0).min(heading_rect.height);
                let text_rect = Rect {
                    y: heading_rect.y + (heading_rect.height - lh) * 0.5,
                    height: lh,
                    ..heading_rect
                };
                cx.draw_text_left_cow(text_rect, heading_text.clone(), heading_style);
            }
            if draw_stage_on_container && stage_rect.width > 0.0 && stage_rect.height > 0.0 {
                stage_style_bg
                    .resolve(&PartState::new())
                    .paint(cx, stage_rect, None);
                paint_slide_content(
                    cx,
                    stage_rect,
                    slide_for_bg.as_ref(),
                    &stage_style_bg,
                    &t_bg,
                );
            }
        });
    }
    tree.add_overlay(region_spec, bounds);

    if let Some(heading_id) = config.heading_id {
        let heading = config.heading.clone();
        tree.add_overlay_child(
            region_id,
            PartSpec::new(heading_id)
                .z_index(z + 1)
                .interactive(false)
                .semantics(
                    SemanticsNode::new(heading_id, Role::Heading, heading.clone())
                        .with_level(2)
                        .with_bounds(metrics.heading_rect),
                )
                .render_slot(move |cx, rect, _| {
                    if rect.width > 0.0 && rect.height > 0.0 {
                        let lh = f64::from(heading_size * 1.3).min(rect.height);
                        let text_rect = Rect {
                            y: rect.y + (rect.height - lh) * 0.5,
                            height: lh,
                            ..rect
                        };
                        cx.draw_text_left_cow(text_rect, heading.clone(), heading_style);
                    }
                }),
            metrics.heading_rect,
        );
    }

    if let (Some(pause_id), Some(pause_rect)) = (carousel.pause_button_id(), metrics.pause_rect) {
        tree.add_overlay_child(
            region_id,
            carousel_pause_button_part(carousel, pause_id, tokens).z_index(z + 2),
            pause_rect,
        );
    }

    tree.add_overlay_child(
        region_id,
        carousel_vector_button_part(
            carousel.prev_button_semantics(metrics.prev_rect),
            carousel_prev_svg(),
            carousel.is_pressed(carousel.prev_id()),
            tokens,
        )
        .z_index(z + 2),
        metrics.prev_rect,
    );

    tree.add_overlay_child(
        region_id,
        carousel_vector_button_part(
            carousel.next_button_semantics(metrics.next_rect),
            carousel_next_svg(),
            carousel.is_pressed(carousel.next_id()),
            tokens,
        )
        .z_index(z + 2),
        metrics.next_rect,
    );

    if let Some(sid) = stage_id {
        let stage_title: Cow<'static, str> = active_slide
            .as_ref()
            .map_or_else(|| Cow::Borrowed("Slide"), |s| s.title.clone());
        let content_nodes = config
            .slide_content_ids
            .zip(active_slide.as_ref())
            .map_or_else(Vec::new, |(ids, slide)| {
                slide_content_nodes(ids, slide, metrics.stage_rect, tokens)
            });
        let child_ids = content_nodes.iter().map(|node| node.id);
        let stage_sem = carousel
            .slide_panel_semantics(stage_title.clone(), metrics.stage_rect, child_ids.clone())
            .unwrap_or_else(|| {
                SemanticsNode::new(sid, Role::Group, stage_title)
                    .with_bounds(metrics.stage_rect)
                    .with_children(child_ids)
            });
        let slide_owned = active_slide.clone();
        let stage_style_for_paint = stage_style.clone();
        let t_stage = tokens.clone();
        tree.add_overlay_child(
            region_id,
            PartSpec::new(sid)
                .z_index(z + 1)
                .interactive(false)
                .semantics(stage_sem)
                .style(stage_style)
                .render_slot(move |cx, rect, _| {
                    paint_slide_content(
                        cx,
                        rect,
                        slide_owned.as_ref(),
                        &stage_style_for_paint,
                        &t_stage,
                    );
                }),
            metrics.stage_rect,
        );
        for node in content_nodes {
            let bounds = node.bounds;
            tree.add_overlay_child(sid, PartSpec::new(node.id).semantics(node), bounds);
        }
    }

    let tablist_id = carousel.tablist_id();
    tree.add_overlay_child(
        region_id,
        PartSpec::new(tablist_id)
            .z_index(z + 1)
            .interactive(false)
            .semantics(carousel.tablist_semantics(metrics.tablist_rect)),
        metrics.tablist_rect,
    );

    for (i, &dot_rect) in metrics.dot_rects.iter().enumerate() {
        if let Some(mut dot_sem) = carousel.dot_semantics(i, dot_rect) {
            if let Some(slide) = slides.get(i).filter(|slide| !slide.title.is_empty()) {
                dot_sem.label = slide.title.clone();
            }
            let dot_id = dot_sem.id;
            let active = i == carousel.active_index();
            let pressed = carousel.is_pressed(dot_id);
            tree.add_overlay_child(
                tablist_id,
                build_dot_part(dot_sem, active, pressed, tokens).z_index(z + 2),
                dot_rect,
            );
        }
    }

    let status_sem = carousel.status_semantics(metrics.status_rect);
    let status_display: Cow<'static, str> = match &config.status_detail {
        Some(detail) if !detail.is_empty() => {
            Cow::Owned(format!("{} · {detail}", status_sem.label))
        }
        _ => status_sem.label.clone(),
    };
    let status_fg = verified_fg(tokens.fg_muted, container_bg, tokens);
    let status_line_height = f64::from(tokens.line_height);
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(status_fg))
        .weight(500)
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay_child(
        region_id,
        PartSpec::new(carousel.status_id())
            .z_index(z + 1)
            .interactive(false)
            .semantics(status_sem)
            .render_slot(move |cx, rect, _| {
                if rect.width > 0.0 && rect.height > 0.0 {
                    let lh = status_line_height.min(rect.height);
                    let r = Rect {
                        y: rect.y + (rect.height - lh) * 0.5,
                        height: lh,
                        ..rect
                    };
                    cx.draw_text_right(r, &status_display, status_style);
                }
            }),
        metrics.status_rect,
    );

    metrics
}

fn slide_content_bounds(
    slide: &CarouselSlide,
    rect: Rect,
    tokens: &GeistTokens,
) -> [Option<Rect>; 4] {
    let pad_x = (f64::from(tokens.pad_x) * 2.0).max(12.0);
    let pad_y = (f64::from(tokens.pad_y) * 1.75).max(12.0);
    let inner_x = rect.x + pad_x;
    let inner_w = rect.width - pad_x * 2.0;
    let bottom = rect.y + rect.height - pad_y;
    let mut y = rect.y + pad_y;
    if inner_w <= 0.0 || y >= bottom {
        return [None; 4];
    }

    let eyebrow = (!slide.eyebrow.is_empty()).then(|| {
        let font_size = (tokens.font_size - 1.0).max(11.0);
        let height = (f64::from(tokens.line_height) + 4.0).min(bottom - y);
        let bounds = Rect {
            x: inner_x,
            y,
            width: estimate_badge_width(&slide.eyebrow, font_size).min(inner_w),
            height,
        };
        y += height + 8.0;
        bounds
    });

    let title = (!slide.title.is_empty() && y < bottom).then(|| {
        let font_size = (tokens.font_size + 4.0).max(15.0);
        let height = (f64::from(tokens.line_height) + 6.0)
            .max(f64::from(font_size) * 1.35)
            .min(bottom - y);
        let bounds = Rect {
            x: inner_x,
            y,
            width: inner_w,
            height,
        };
        y += height + 6.0;
        bounds
    });

    let meta_height = f64::from(tokens.line_height);
    let meta = (!slide.meta.is_empty() && y + meta_height <= bottom).then_some(Rect {
        x: inner_x,
        y: bottom - meta_height,
        width: inner_w,
        height: meta_height,
    });
    let description_bottom = meta.map_or(bottom, |r| r.y - 6.0);
    let description = (!slide.description.is_empty() && description_bottom > y).then_some(Rect {
        x: inner_x,
        y,
        width: inner_w,
        height: description_bottom - y,
    });

    [eyebrow, title, description, meta]
}

fn slide_content_nodes(
    ids: [NodeId; 4],
    slide: &CarouselSlide,
    rect: Rect,
    tokens: &GeistTokens,
) -> Vec<SemanticsNode> {
    let labels = [
        &slide.eyebrow,
        &slide.title,
        &slide.description,
        &slide.meta,
    ];
    ids.into_iter()
        .zip(labels)
        .zip(slide_content_bounds(slide, rect, tokens))
        .enumerate()
        .filter_map(|(index, ((id, label), bounds))| {
            let bounds = bounds?;
            let node = if index == 1 {
                SemanticsNode::new(id, Role::Heading, label.clone()).with_level(3)
            } else {
                SemanticsNode::new(id, Role::Label, label.clone())
            };
            Some(node.with_bounds(bounds))
        })
        .collect()
}

fn paint_slide_content(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    slide: Option<&CarouselSlide>,
    stage_style: &Style,
    tokens: &GeistTokens,
) {
    let Some(slide) = slide else {
        return;
    };
    let [eyebrow, title, description, meta] = slide_content_bounds(slide, rect, tokens);
    let resolved = stage_style.resolve(&PartState::new());
    let stage_bg = match resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface_elevated,
    };
    let title_fg = resolved.text_color.map_or_else(
        || verified_fg(tokens.fg, stage_bg, tokens),
        |(r, g, b)| Color::from_rgb8(r, g, b),
    );
    let desc_fg = verified_fg(tokens.fg_muted, stage_bg, tokens);

    if let Some(bounds) = eyebrow {
        let badge_font = (tokens.font_size - 1.0).max(11.0);
        let badge_bg = tokens.surface;
        let badge_border = contrast_border(tokens, Some(tokens.border_strong), badge_bg);
        let badge_fg = verified_fg(tokens.fg_muted, badge_bg, tokens);
        cx.fill_rounded_rect(bounds, (bounds.height * 0.5) as f32, badge_bg);
        cx.stroke_rounded_rect(bounds, (bounds.height * 0.5) as f32, 1.0, badge_border);
        let style = TextStyle::new(badge_font, GeistTokens::rgb(badge_fg))
            .weight(600)
            .line_height(1.2)
            .overflow(TextOverflow::Ellipsis);
        cx.draw_text_centered_cow(bounds, slide.eyebrow.clone(), style);
    }

    if let Some(bounds) = title {
        let font_size = (tokens.font_size + 4.0).max(15.0);
        let style = TextStyle::new(font_size, GeistTokens::rgb(title_fg))
            .weight(600)
            .line_height(bounds.height as f32 / font_size)
            .overflow(TextOverflow::Ellipsis);
        cx.draw_text_left_cow(bounds, slide.title.clone(), style);
    }

    if let Some(bounds) = description {
        let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(desc_fg)).line_height(1.45);
        cx.push_clip(bounds);
        cx.draw_text_left_cow(bounds, slide.description.clone(), style);
        cx.pop_clip();
    }

    if let Some(bounds) = meta {
        let font_size = (tokens.font_size - 1.0).max(11.0);
        let style = TextStyle::new(font_size, GeistTokens::rgb(desc_fg))
            .weight(500)
            .line_height(1.3)
            .overflow(TextOverflow::Ellipsis);
        cx.draw_text_left_cow(bounds, slide.meta.clone(), style);
    }
}
