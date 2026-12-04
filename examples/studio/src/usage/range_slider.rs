use uicraft::prelude::*;
use uicraft_components::{
    range_slider::{
        range_slider_thumb_parts_with_value_text, range_slider_thumb_rects,
        range_slider_track_part, range_slider_track_rect,
    },
    tokens::GeistTokens,
};

pub const ENABLED_LABEL: &str = "Price range";
pub const ENABLED_LOW_LABEL: &str = "Minimum price";
pub const ENABLED_HIGH_LABEL: &str = "Maximum price";
pub const DISABLED_LABEL: &str = "Locked budget";
pub const DISABLED_LOW_LABEL: &str = "Locked minimum budget";
pub const DISABLED_HIGH_LABEL: &str = "Locked maximum budget";

pub fn create_range_sliders(
    enabled_ids: [NodeId; 3],
    disabled_ids: [NodeId; 3],
) -> [RangeSlider; 2] {
    let [track_id, low_id, high_id] = enabled_ids;
    let [disabled_track_id, disabled_low_id, disabled_high_id] = disabled_ids;
    [
        RangeSlider::new(low_id, high_id, 0.0, 100.0, 5.0, 25.0, 75.0)
            .with_min_gap(10.0)
            .with_track_id(track_id),
        RangeSlider::new(
            disabled_low_id,
            disabled_high_id,
            0.0,
            100.0,
            5.0,
            20.0,
            80.0,
        )
        .with_min_gap(10.0)
        .with_track_id(disabled_track_id)
        .with_disabled(true),
    ]
}

pub fn format_dollars(value: f64) -> String {
    format!("${:.0}", value.round() + 0.0)
}

pub fn format_range(low: f64, high: f64) -> String {
    format!("{} – {}", format_dollars(low), format_dollars(high))
}

#[derive(Clone, Copy)]
pub struct RangeSliderMeasurements {
    label_width: f64,
    value_width: f64,
}

pub fn measure_range_slider(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> RangeSliderMeasurements {
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let text = tokens.control_text(tokens.fg);
    let mut measure = |s: &str| {
        let metrics = engine.measure_text_aligned(s, text, TextAlign::Left, None, scale);
        ((f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale).ceil()
    };
    RangeSliderMeasurements {
        label_width: measure(ENABLED_LABEL).max(measure(DISABLED_LABEL)),
        value_width: measure("$100 – $100"),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_range_sliders(
    tree: &mut UnstyledTree,
    slider: &RangeSlider,
    disabled_slider: &RangeSlider,
    track_ids: [NodeId; 2],
    header_ids: [NodeId; 4],
    area: Rect,
    measurements: RangeSliderMeasurements,
    tokens: &GeistTokens,
) {
    let [enabled_track_id, disabled_track_id] = track_ids;
    let [
        enabled_label_id,
        enabled_value_id,
        disabled_label_id,
        disabled_value_id,
    ] = header_ids;
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let label_gap = (f64::from(tokens.gap) * 0.5).max(4.0);
    let group_gap = f64::from(tokens.gap) * 2.0;
    let header_width = measurements.label_width + f64::from(tokens.gap) + measurements.value_width;
    let row_w = header_width.max(260.0).min(area.width);
    let compact = row_w < header_width
        && (2.0 * line_h + label_gap + ctrl_h) * 2.0 + group_gap <= area.height;
    let header_height = if compact { 2.0 * line_h } else { line_h };
    let block_h = header_height + label_gap + ctrl_h;
    let total_h = block_h * 2.0 + group_gap;
    let start_x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(row_w as f32),
            height: taffy::Dimension::length(ctrl_h as f32),
        },
        ..Default::default()
    };

    for (index, (control, track_id, group_label, low_label, high_label, label_id, value_id)) in [
        (
            slider,
            enabled_track_id,
            ENABLED_LABEL,
            ENABLED_LOW_LABEL,
            ENABLED_HIGH_LABEL,
            enabled_label_id,
            enabled_value_id,
        ),
        (
            disabled_slider,
            disabled_track_id,
            DISABLED_LABEL,
            DISABLED_LOW_LABEL,
            DISABLED_HIGH_LABEL,
            disabled_label_id,
            disabled_value_id,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let disabled = control.is_disabled();
        let top = start_y + index as f64 * (block_h + group_gap);
        let low_text = format_dollars(control.low());
        let high_text = format_dollars(control.high());
        let readout = format_range(control.low(), control.high());
        let label_style = TextStyle {
            overflow: TextOverflow::Ellipsis,
            ..tokens.control_text(if disabled {
                tokens.fg_disabled
            } else {
                tokens.fg
            })
        };
        let value_style = TextStyle {
            overflow: TextOverflow::Ellipsis,
            ..tokens.control_text(if disabled {
                tokens.fg_disabled
            } else {
                tokens.fg_muted
            })
        };
        let readout_w = if compact {
            row_w
        } else {
            measurements.value_width.min(row_w)
        };
        let label_rect = Rect {
            x: start_x,
            y: top,
            width: if compact {
                row_w
            } else {
                (row_w - readout_w - f64::from(tokens.gap)).max(0.0)
            },
            height: line_h,
        };
        let readout_rect = Rect {
            x: start_x + row_w - readout_w,
            y: if compact { top + line_h } else { top },
            width: readout_w,
            height: line_h,
        };
        tree.add_overlay(
            PartSpec::new(label_id)
                .z_index(1)
                .render_slot(move |cx, rect, _| {
                    cx.draw_text_left_cow(rect, group_label, label_style)
                }),
            label_rect,
        );
        tree.add_overlay(
            PartSpec::new(value_id)
                .z_index(1)
                .render_slot(move |cx, rect, _| cx.draw_text_right(rect, &readout, value_style)),
            readout_rect,
        );

        let slider_rect = Rect {
            x: start_x,
            y: top + header_height + label_gap,
            width: row_w,
            height: ctrl_h,
        };
        let track_part = range_slider_track_part(control, track_id, layout.clone(), tokens)
            .semantics(
                SemanticsNode::new(track_id, Role::Group, group_label).with_disabled(disabled),
            )
            .z_index(1);
        tree.add_overlay(track_part, slider_rect);

        let thumb_rects = range_slider_thumb_rects(control, slider_rect, tokens);
        let [low_part, high_part] = range_slider_thumb_parts_with_value_text(
            control, low_label, low_text, high_label, high_text, tokens,
        );
        let active_thumb = (!disabled)
            .then(|| control.dragging_thumb().or_else(|| control.focused_thumb()))
            .flatten();
        let low_z = if active_thumb == Some(RangeThumb::Low) {
            3
        } else {
            2
        };
        let high_z = if active_thumb == Some(RangeThumb::High) {
            3
        } else {
            2
        };
        tree.add_overlay_child(track_id, low_part.z_index(low_z), thumb_rects[0]);
        tree.add_overlay_child(track_id, high_part.z_index(high_z), thumb_rects[1]);
    }
}

pub fn handle_event(
    slider: &mut RangeSlider,
    disabled_slider: &mut RangeSlider,
    event: &InputEvent,
    [bounds, disabled_bounds]: [Rect; 2],
    tokens: &GeistTokens,
) -> Vec<Effect> {
    let track = range_slider_track_rect(bounds, slider.orientation(), tokens);
    let disabled_track =
        range_slider_track_rect(disabled_bounds, disabled_slider.orientation(), tokens);
    let mut effects = slider.handle_event_with_bounds(event, track, bounds);
    effects.extend(disabled_slider.handle_event_with_bounds(
        event,
        disabled_track,
        disabled_bounds,
    ));
    effects
}
