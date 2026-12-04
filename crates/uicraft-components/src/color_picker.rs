//! Neutral ColorPicker recipe — 2D Saturation×Brightness area, Hue & Alpha sliders, checkerboard swatch & HEX/HSL readout (`r=12 · gap=8`).
//! Installed via `uicraft add color-picker`. Override `[parts.color_picker]` / `[parts.color_area]` freely whenever needed.

use std::borrow::Cow;

use uicraft::behaviors::HsvColor;
use uicraft::prelude::*;

use super::slider::{slider_style, slider_track_rect};
use super::tokens::{GeistTokens, ThemeRole};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPickerIds {
    pub group_id: NodeId,
    pub swatch_id: NodeId,
    pub readout_id: NodeId,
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

fn contrast_pair(tokens: &GeistTokens) -> (Color, Color) {
    let candidates = [
        tokens.primary_fg,
        tokens.primary_bg,
        tokens.fg,
        tokens.canvas,
    ];
    let dark = candidates
        .into_iter()
        .min_by(|a, b| relative_luminance(*a).total_cmp(&relative_luminance(*b)))
        .unwrap_or(tokens.fg);
    let light = candidates
        .into_iter()
        .max_by(|a, b| relative_luminance(*a).total_cmp(&relative_luminance(*b)))
        .unwrap_or(tokens.primary_fg);
    (dark, light)
}

fn color_picker_metrics(tokens: &GeistTokens) -> (f64, f64, f64, f64, f64, f64) {
    let panel_pad = (f64::from(tokens.pad_x) * 1.5).max(12.0);
    let gap = f64::from(tokens.gap);
    let content_w = (f64::from(tokens.font_size) * 21.0)
        .max(f64::from(tokens.ctrl_height) * 8.0)
        .max(256.0);
    let area_h = (f64::from(tokens.ctrl_height) * 4.25).max(128.0);
    let slider_h = (f64::from(tokens.ctrl_height) * 0.75).max(f64::from(tokens.icon_size) + 8.0);
    let footer_h = f64::from(tokens.ctrl_height);
    (panel_pad, gap, content_w, area_h, slider_h, footer_h)
}

pub fn color_picker_panel_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("color_picker", ThemeRole::Surface);
    if tokens.part("color_picker").is_some() {
        return base;
    }
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    resolved = resolved
        .bg(bg)
        .radius(resolved.radius.unwrap_or(tokens.radius_card))
        .text(
            resolved.font_size.unwrap_or(tokens.font_size),
            resolved.font_bold.unwrap_or(false),
            resolved
                .text_color
                .unwrap_or_else(|| GeistTokens::rgb(verified_fg(tokens.fg, bg, tokens))),
        );
    base.base(resolved)
}

pub fn color_area_style(tokens: &GeistTokens) -> Style {
    tokens.part("color_area").unwrap_or_else(|| {
        let ring = contrast_ring(tokens, tokens.surface);
        Style::new()
            .base(BoxStyle::new().radius(tokens.radius_ctrl))
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, ring),
            )
            .when(
                PartStateFlags::DISABLED,
                BoxStyle::new().focus_ring(0.0, 0.0, Color::TRANSPARENT),
            )
    })
}

fn hsv_area_image(hue: f64) -> Option<ImageData> {
    const SIZE: u32 = 32;
    let (hr, hg, hb) = HsvColor::new(hue, 1.0, 1.0, 1.0).to_rgb8();
    let max_idx = (SIZE - 1) as f64;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for row in 0..SIZE {
        let v = 1.0 - (f64::from(row) / max_idx);
        for col in 0..SIZE {
            let s = f64::from(col) / max_idx;
            let r = (v * ((1.0 - s) * 255.0 + s * f64::from(hr)))
                .round()
                .clamp(0.0, 255.0) as u8;
            let g = (v * ((1.0 - s) * 255.0 + s * f64::from(hg)))
                .round()
                .clamp(0.0, 255.0) as u8;
            let b = (v * ((1.0 - s) * 255.0 + s * f64::from(hb)))
                .round()
                .clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    ImageData::from_rgba8(SIZE, SIZE, rgba)
}

fn hue_spectrum_image() -> Option<ImageData> {
    const COLS: u32 = 73;
    const ROWS: u32 = 2;
    let max_col = (COLS - 1) as f64;
    let mut row_rgba = Vec::with_capacity((COLS * 4) as usize);
    for col in 0..COLS {
        let hue = (f64::from(col) / max_col) * 360.0;
        let (r, g, b) = HsvColor::new(hue, 1.0, 1.0, 1.0).to_rgb8();
        row_rgba.extend_from_slice(&[r, g, b, 255]);
    }
    let mut rgba = Vec::with_capacity((COLS * ROWS * 4) as usize);
    for _ in 0..ROWS {
        rgba.extend_from_slice(&row_rgba);
    }
    ImageData::from_rgba8(COLS, ROWS, rgba)
}

fn paint_checkerboard(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    radius: f32,
    cell: f64,
    light: Color,
    dark: Color,
) {
    cx.fill_rounded_rect(rect, radius, light);
    if cell <= 0.5 || rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let cols = (rect.width / cell).ceil() as usize;
    let rows = (rect.height / cell).ceil() as usize;
    for row in 0..rows {
        for col in 0..cols {
            if (row + col) % 2 == 1 {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + col as f64 * cell,
                        y: rect.y + row as f64 * cell,
                        width: cell,
                        height: cell,
                    },
                    0.0,
                    dark,
                );
            }
        }
    }
}

fn paint_swatch_box(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    radius: f32,
    color: Color,
    border: Color,
    is_disabled: bool,
    tokens: &GeistTokens,
) {
    let (checker_a, checker_b) = if is_disabled {
        (tokens.surface_disabled, tokens.border_disabled)
    } else {
        (tokens.surface_elevated, tokens.surface_active)
    };
    let cell = (rect.height * 0.5).clamp(4.0, 8.0);
    cx.push_rounded_clip(rect, radius);
    paint_checkerboard(cx, rect, radius, cell, checker_a, checker_b);
    cx.fill_rounded_rect(rect, radius, color);
    cx.pop_clip();
    cx.stroke_rounded_rect(rect, radius, 1.0, border);
}

fn paint_slider_thumb(
    cx: &mut PaintCx<'_>,
    thumb_rect: Rect,
    is_disabled: bool,
    is_pressed: bool,
    is_hovered: bool,
    tokens: &GeistTokens,
) {
    let thumb_rad = (thumb_rect.width.min(thumb_rect.height) * 0.5) as f32;
    let (thumb_bg, thumb_border, thumb_border_w) = if is_disabled {
        (tokens.surface_disabled, tokens.fg_disabled, 1.5)
    } else if is_pressed {
        (tokens.surface_pressed, tokens.primary_bg, 2.0)
    } else if is_hovered {
        (tokens.surface_hover, tokens.primary_bg, 2.0)
    } else {
        (tokens.surface_elevated, tokens.primary_bg, 1.5)
    };
    cx.fill_rounded_rect(thumb_rect, thumb_rad, thumb_bg);
    cx.stroke_rounded_rect(thumb_rect, thumb_rad, thumb_border_w, thumb_border);
}

pub fn color_area_part(
    picker: &ColorPicker,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let hsv = picker.color();
    let dragging = picker.is_area_dragging();
    let disabled = picker.is_disabled();
    let style = color_area_style(tokens);
    let style_for_paint = style.clone();
    let t = tokens.clone();

    PartSpec::new(picker.area_id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Crosshair
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, dragging && !disabled)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(picker.area_semantics_node(Rect::default()))
        .style(style)
        .render_slot(move |cx, r, state| {
            let is_disabled = disabled || state.is_disabled();
            let resolved = style_for_paint.resolve(state);
            let area_rad = resolved.radius.unwrap_or(t.radius_ctrl);

            if let Some(img) = hsv_area_image(hsv.h) {
                cx.draw_image(r, img, area_rad, Color::from_rgb8(255, 255, 255));
            }
            if is_disabled {
                cx.fill_rounded_rect(
                    r,
                    area_rad,
                    Color::from_rgba8(
                        t.surface_disabled.r,
                        t.surface_disabled.g,
                        t.surface_disabled.b,
                        140,
                    ),
                );
            }

            let border = if is_disabled {
                t.border_disabled
            } else {
                contrast_border(&t, Some(t.border_strong), t.surface)
            };
            cx.stroke_rounded_rect(r, area_rad, 1.0, border);

            let thumb_cx = r.x + hsv.s.clamp(0.0, 1.0) * r.width;
            let thumb_cy = r.y + (1.0 - hsv.v.clamp(0.0, 1.0)) * r.height;
            let outer_sz = f64::from(t.icon_size).max(12.0);
            let inner_sz = (outer_sz - 4.0).max(6.0);
            let outer_rect = Rect {
                x: thumb_cx - outer_sz * 0.5,
                y: thumb_cy - outer_sz * 0.5,
                width: outer_sz,
                height: outer_sz,
            };
            let inner_rect = Rect {
                x: thumb_cx - inner_sz * 0.5,
                y: thumb_cy - inner_sz * 0.5,
                width: inner_sz,
                height: inner_sz,
            };
            let outer_rad = (outer_sz * 0.5) as f32;
            let inner_rad = (inner_sz * 0.5) as f32;
            let (dark_ring, light_ring) = contrast_pair(&t);

            if is_disabled {
                cx.fill_rounded_rect(inner_rect, inner_rad, t.surface_disabled);
                cx.stroke_rounded_rect(outer_rect, outer_rad, 1.5, t.border_disabled);
                cx.stroke_rounded_rect(inner_rect, inner_rad, 1.5, t.fg_disabled);
            } else {
                let (cr, cg, cb) = hsv.to_rgb8();
                cx.fill_rounded_rect(inner_rect, inner_rad, Color::from_rgb8(cr, cg, cb));
                cx.stroke_rounded_rect(outer_rect, outer_rad, 2.0, dark_ring);
                cx.stroke_rounded_rect(inner_rect, inner_rad, 2.0, light_ring);
            }
        })
}

fn build_color_slider_part(
    slider: &Slider,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
    paint_track: impl Fn(&mut PaintCx<'_>, Rect, f32, bool, Color, &GeistTokens) + Send + Sync + 'static,
) -> PartSpec {
    let frac = slider.fraction().clamp(0.0, 1.0);
    let dragging = slider.is_dragging();
    let disabled = slider.is_disabled();
    let orientation = slider.orientation();
    let t = tokens.clone();

    PartSpec::new(slider.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        })
        .state(
            PartState::new()
                .with_orientation(orientation)
                .with_flag(PartStateFlags::PRESSED, dragging && !disabled)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .style(slider_style(tokens))
        .render_slot(move |cx, r, state| {
            let is_disabled = disabled || state.is_disabled();
            let is_pressed =
                !is_disabled && (dragging || state.flags.contains(PartStateFlags::PRESSED));
            let is_hovered = !is_disabled && state.flags.contains(PartStateFlags::HOVER);

            let aligned = slider_track_rect(r, Orientation::Horizontal, &t);
            let bar_h = 10.0_f64.min(r.height.max(1.0));
            let track = Rect {
                x: aligned.x,
                y: r.y + (r.height - bar_h) * 0.5,
                width: aligned.width,
                height: bar_h,
            };
            let track_rad = (bar_h * 0.5) as f32;
            let track_border = if is_disabled {
                t.border_disabled
            } else {
                contrast_border(&t, Some(t.fg_muted), t.surface)
            };

            paint_track(cx, track, track_rad, is_disabled, track_border, &t);

            let thumb_sz = f64::from(t.icon_size);
            let thumb_center = Point {
                x: aligned.x + aligned.width * frac,
                y: r.y + r.height * 0.5,
            };
            let thumb_rect = Rect {
                x: thumb_center.x - thumb_sz * 0.5,
                y: thumb_center.y - thumb_sz * 0.5,
                width: thumb_sz,
                height: thumb_sz,
            };
            paint_slider_thumb(cx, thumb_rect, is_disabled, is_pressed, is_hovered, &t);
        })
}

pub fn color_hue_slider_part(
    picker: &ColorPicker,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    build_color_slider_part(
        picker.hue_slider(),
        picker.hue_semantics_node(Rect::default()),
        layout,
        tokens,
        |cx, track, track_rad, is_disabled, track_border, t| {
            if let Some(img) = hue_spectrum_image() {
                cx.draw_image(track, img, track_rad, Color::from_rgb8(255, 255, 255));
            }
            if is_disabled {
                cx.fill_rounded_rect(
                    track,
                    track_rad,
                    Color::from_rgba8(
                        t.surface_disabled.r,
                        t.surface_disabled.g,
                        t.surface_disabled.b,
                        160,
                    ),
                );
            }
            cx.stroke_rounded_rect(track, track_rad, 1.0, track_border);
        },
    )
}

pub fn color_alpha_slider_part(
    picker: &ColorPicker,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (r8, g8, b8) = picker.rgb8();
    build_color_slider_part(
        picker.alpha_slider(),
        picker.alpha_semantics_node(Rect::default()),
        layout,
        tokens,
        move |cx, track, track_rad, is_disabled, track_border, t| {
            let (checker_a, checker_b) = if is_disabled {
                (t.surface_disabled, t.border_disabled)
            } else {
                (t.surface_elevated, t.surface_active)
            };
            let end_alpha = if is_disabled { 110 } else { 255 };
            let cell = (track.height * 0.5).clamp(4.0, 6.0);
            cx.push_rounded_clip(track, track_rad);
            paint_checkerboard(cx, track, track_rad, cell, checker_a, checker_b);
            cx.fill_linear_gradient(
                track,
                track_rad,
                0.0,
                Color::from_rgba8(r8, g8, b8, 0),
                Color::from_rgba8(r8, g8, b8, end_alpha),
            );
            cx.pop_clip();
            cx.stroke_rounded_rect(track, track_rad, 1.0, track_border);
        },
    )
}

pub fn color_swatch_part(
    picker: &ColorPicker,
    id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (r, g, b) = picker.rgb8();
    let alpha_u8 = (picker.color().a.clamp(0.0, 1.0) * 255.0).round() as u8;
    let hex = picker.hex();
    let disabled = picker.is_disabled();
    let style = tokens.themed("color_picker", ThemeRole::Control);
    let style_for_paint = style.clone();
    let t = tokens.clone();

    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Default
        })
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
        .style(style)
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let resolved = style_for_paint.resolve(state);
            let bg = match resolved.background {
                Some(Background::Solid(color)) => color,
                _ => t.surface_elevated,
            };
            let sw = f64::from(t.icon_size).min(rect.height);
            let sx = rect.x + f64::from(t.pad_x);
            let sy = rect.y + (rect.height - sw) * 0.5;
            let swatch_rect = Rect {
                x: sx,
                y: sy,
                width: sw,
                height: sw,
            };
            let swatch_color = if is_disabled {
                Color::from_rgba8(r, g, b, alpha_u8.min(120))
            } else {
                Color::from_rgba8(r, g, b, alpha_u8)
            };
            let swatch_border = if is_disabled {
                t.border_disabled
            } else {
                contrast_border(&t, Some(t.border_strong), bg)
            };
            paint_swatch_box(
                cx,
                swatch_rect,
                4.0,
                swatch_color,
                swatch_border,
                is_disabled,
                &t,
            );

            let tx = sx + sw + f64::from(t.gap);
            let lh = f64::from(t.line_height).min(rect.height);
            let text_color = if is_disabled {
                t.fg_disabled
            } else {
                verified_fg(t.fg, bg, &t)
            };
            let text_style = TextStyle {
                overflow: TextOverflow::Ellipsis,
                ..t.control_text(text_color)
            };
            cx.draw_text_aligned(
                Rect {
                    x: tx,
                    y: rect.y + (rect.height - lh) * 0.5,
                    width: (rect.x + rect.width - tx - f64::from(t.pad_x)).max(0.0),
                    height: lh,
                },
                Cow::Owned(hex.clone()),
                text_style,
                TextAlign::Left,
            );
        })
}

pub fn color_picker_size(tokens: &GeistTokens) -> Size {
    let (panel_pad, gap, content_w, area_h, slider_h, footer_h) = color_picker_metrics(tokens);
    Size {
        width: content_w + 2.0 * panel_pad,
        height: panel_pad + area_h + gap + slider_h + gap + slider_h + gap + footer_h + panel_pad,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_color_picker(
    tree: &mut UnstyledTree,
    picker: &ColorPicker,
    group_id: NodeId,
    group_label: impl Into<Cow<'static, str>>,
    labelled_by: Option<NodeId>,
    swatch_id: NodeId,
    origin: Point,
    tokens: &GeistTokens,
) -> Rect {
    mount_color_picker_with_ids(
        tree,
        picker,
        ColorPickerIds {
            group_id,
            swatch_id,
            readout_id: swatch_id,
        },
        group_label,
        labelled_by,
        origin,
        tokens,
    )
}

pub fn mount_color_picker_with_ids(
    tree: &mut UnstyledTree,
    picker: &ColorPicker,
    ids: ColorPickerIds,
    group_label: impl Into<Cow<'static, str>>,
    labelled_by: Option<NodeId>,
    origin: Point,
    tokens: &GeistTokens,
) -> Rect {
    let (panel_pad, gap, content_w, area_h, slider_h, footer_h) = color_picker_metrics(tokens);
    let size = color_picker_size(tokens);
    let panel_rect = Rect {
        x: origin.x,
        y: origin.y,
        width: size.width,
        height: size.height,
    };
    let disabled = picker.is_disabled();

    let mut group_sem = picker.group_semantics_node(ids.group_id, group_label, Rect::default());
    if let Some(label_id) = labelled_by {
        group_sem = group_sem.with_labelled_by([label_id]);
    }
    let panel_style = color_picker_panel_style(tokens);
    let resolved_panel =
        panel_style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, disabled));
    let panel_bg = match resolved_panel.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };

    tree.add_overlay(
        PartSpec::new(ids.group_id)
            .z_index(1)
            .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
            .semantics(group_sem)
            .style(panel_style),
        panel_rect,
    );

    let make_layout = |w: f64, h: f64| taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(w as f32),
            height: taffy::Dimension::length(h as f32),
        },
        ..Default::default()
    };

    let area_rect = Rect {
        x: origin.x + panel_pad,
        y: origin.y + panel_pad,
        width: content_w,
        height: area_h,
    };
    tree.add_overlay_child(
        ids.group_id,
        color_area_part(picker, make_layout(content_w, area_h), tokens),
        area_rect,
    );

    let hue_rect = Rect {
        x: area_rect.x,
        y: area_rect.y + area_h + gap,
        width: content_w,
        height: slider_h,
    };
    tree.add_overlay_child(
        ids.group_id,
        color_hue_slider_part(picker, make_layout(content_w, slider_h), tokens),
        hue_rect,
    );

    let alpha_rect = Rect {
        x: area_rect.x,
        y: hue_rect.y + slider_h + gap,
        width: content_w,
        height: slider_h,
    };
    tree.add_overlay_child(
        ids.group_id,
        color_alpha_slider_part(picker, make_layout(content_w, slider_h), tokens),
        alpha_rect,
    );

    let footer_rect = Rect {
        x: area_rect.x,
        y: alpha_rect.y + slider_h + gap,
        width: content_w,
        height: footer_h,
    };
    let (r, g, b) = picker.rgb8();
    let alpha_u8 = (picker.color().a.clamp(0.0, 1.0) * 255.0).round() as u8;
    let swatch_color = if disabled {
        Color::from_rgba8(r, g, b, alpha_u8.min(120))
    } else {
        Color::from_rgba8(r, g, b, alpha_u8)
    };
    let swatch_border = if disabled {
        tokens.border_disabled
    } else {
        contrast_border(tokens, Some(tokens.border_strong), panel_bg)
    };
    let hex_text = picker.hex();
    let (h_hsl, s_hsl, l_hsl) = picker.hsl();
    let hsl_text = format!(
        "hsl({:.0}° {:.0}% {:.0}%)",
        h_hsl.round() + 0.0,
        (s_hsl * 100.0).round() + 0.0,
        (l_hsl * 100.0).round() + 0.0,
    );
    let hex_color = if disabled {
        tokens.fg_disabled
    } else {
        verified_fg(tokens.fg, panel_bg, tokens)
    };
    let hsl_color = if disabled {
        tokens.fg_disabled
    } else {
        verified_fg(tokens.fg_muted, panel_bg, tokens)
    };
    let hex_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(hex_color)
    };
    let hsl_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(hsl_color)
    };

    let sw = (f64::from(tokens.icon_size) + 4.0).min(footer_h);
    let hex_w = (f64::from(tokens.font_size) * 5.8).min((content_w - sw - gap).max(0.0));
    let lh = f64::from(tokens.line_height).min(footer_h);
    let t_swatch = tokens.clone();

    let paint_left_swatch_hex = move |cx: &mut PaintCx<'_>, rect: Rect, hex: &str| {
        let swatch_rect = Rect {
            x: rect.x,
            y: rect.y + (rect.height - sw) * 0.5,
            width: sw,
            height: sw,
        };
        paint_swatch_box(
            cx,
            swatch_rect,
            4.0,
            swatch_color,
            swatch_border,
            disabled,
            &t_swatch,
        );
        let text_x = rect.x + sw + gap;
        let text_w = (rect.x + rect.width - text_x).min(hex_w).max(0.0);
        cx.draw_text_aligned(
            Rect {
                x: text_x,
                y: rect.y + (rect.height - lh) * 0.5,
                width: text_w,
                height: lh,
            },
            Cow::Owned(hex.to_owned()),
            hex_style,
            TextAlign::Left,
        );
    };

    if ids.readout_id == ids.swatch_id {
        tree.add_overlay_child(
            ids.group_id,
            PartSpec::new(ids.swatch_id)
                .layout(make_layout(content_w, footer_h))
                .render_slot(move |cx, rect, _| {
                    paint_left_swatch_hex(cx, rect, &hex_text);
                    let hsl_x = rect.x + sw + gap + hex_w + gap;
                    let hsl_w = (rect.x + rect.width - hsl_x).max(0.0);
                    cx.draw_text_aligned(
                        Rect {
                            x: hsl_x,
                            y: rect.y + (rect.height - lh) * 0.5,
                            width: hsl_w,
                            height: lh,
                        },
                        Cow::Owned(hsl_text.clone()),
                        hsl_style,
                        TextAlign::Right,
                    );
                }),
            footer_rect,
        );
    } else {
        let swatch_w = (sw + gap + hex_w).min(content_w);
        let swatch_rect = Rect {
            x: footer_rect.x,
            y: footer_rect.y,
            width: swatch_w,
            height: footer_h,
        };
        let readout_x = footer_rect.x + swatch_w + gap;
        let readout_w = (footer_rect.x + footer_rect.width - readout_x).max(0.0);
        let readout_rect = Rect {
            x: readout_x,
            y: footer_rect.y,
            width: readout_w,
            height: footer_h,
        };
        tree.add_overlay_child(
            ids.group_id,
            PartSpec::new(ids.swatch_id)
                .layout(make_layout(swatch_w, footer_h))
                .render_slot(move |cx, rect, _| {
                    paint_left_swatch_hex(cx, rect, &hex_text);
                }),
            swatch_rect,
        );
        tree.add_overlay_child(
            ids.group_id,
            PartSpec::new(ids.readout_id)
                .layout(make_layout(readout_w, footer_h))
                .render_slot(move |cx, rect, _| {
                    cx.draw_text_aligned(
                        Rect {
                            x: rect.x,
                            y: rect.y + (rect.height - lh) * 0.5,
                            width: rect.width,
                            height: lh,
                        },
                        Cow::Owned(hsl_text.clone()),
                        hsl_style,
                        TextAlign::Right,
                    );
                }),
            readout_rect,
        );
    }

    panel_rect
}
