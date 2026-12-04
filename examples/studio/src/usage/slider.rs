use uicraft::prelude::*;
use uicraft_components::{
    slider::{handle_slider_event, slider_part_with_value_text},
    tokens::GeistTokens,
};

pub const ENABLED_LABEL: &str = "Volume";
pub const DISABLED_LABEL: &str = "Locked limit";

pub fn create_sliders(enabled_id: NodeId, disabled_id: NodeId) -> [Slider; 2] {
    [
        Slider::new(enabled_id, 0.0, 100.0, 5.0, 50.0),
        Slider::new(disabled_id, 0.0, 100.0, 5.0, 75.0).with_disabled(true),
    ]
}

pub fn format_percent(value: f64) -> String {
    format!("{:.0}%", value.round() + 0.0)
}

pub fn measure_slider_width(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> f64 {
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let text = tokens.control_text(tokens.fg);
    let mut measure = |s: &str| {
        let metrics = engine.measure_text_aligned(s, text, TextAlign::Left, None, scale);
        ((f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale).ceil()
    };
    let max_label = measure(ENABLED_LABEL).max(measure(DISABLED_LABEL));
    let max_value = measure("100%");
    (max_label + f64::from(tokens.gap) + max_value)
        .max(260.0)
        .ceil()
}

pub fn mount_sliders(
    tree: &mut UnstyledTree,
    slider: &Slider,
    disabled_slider: &Slider,
    header_ids: [NodeId; 4],
    area: Rect,
    width: f64,
    tokens: &GeistTokens,
) {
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
    let row_w = width.min(area.width);
    let block_h = line_h + label_gap + ctrl_h;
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

    for (index, (control, label, label_id, value_id)) in [
        (slider, ENABLED_LABEL, enabled_label_id, enabled_value_id),
        (
            disabled_slider,
            DISABLED_LABEL,
            disabled_label_id,
            disabled_value_id,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let disabled = control.is_disabled();
        let top = start_y + index as f64 * (block_h + group_gap);
        let value_text = format_percent(control.value());
        let label_style = TextStyle {
            overflow: TextOverflow::Ellipsis,
            ..tokens.control_text(if disabled {
                tokens.fg_disabled
            } else {
                tokens.fg
            })
        };
        let value_style = tokens.control_text(if disabled {
            tokens.fg_disabled
        } else {
            tokens.fg_muted
        });
        let readout_w = (row_w * 0.35).min(56.0);
        let label_rect = Rect {
            x: start_x,
            y: top,
            width: (row_w - readout_w - f64::from(tokens.gap)).max(0.0),
            height: line_h,
        };
        let readout_rect = Rect {
            x: start_x + row_w - readout_w,
            y: top,
            width: readout_w,
            height: line_h,
        };
        tree.add_overlay(
            PartSpec::new(label_id)
                .z_index(1)
                .semantics(SemanticsNode::new(label_id, Role::Label, label))
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, label, label_style)),
            label_rect,
        );
        let readout = value_text.clone();
        tree.add_overlay(
            PartSpec::new(value_id)
                .z_index(1)
                .render_slot(move |cx, rect, _| cx.draw_text_right(rect, &readout, value_style)),
            readout_rect,
        );
        let slider_rect = Rect {
            x: start_x,
            y: top + line_h + label_gap,
            width: row_w,
            height: ctrl_h,
        };
        let mut part =
            slider_part_with_value_text(control, label, value_text, layout.clone(), tokens)
                .z_index(1);
        if let Some(semantics) = &mut part.semantics {
            semantics.labelled_by.push(label_id);
        }
        tree.add_overlay(part, slider_rect);
    }
}

pub fn handle_event(
    slider: &mut Slider,
    disabled_slider: &mut Slider,
    event: &InputEvent,
    bounds: Rect,
    disabled_bounds: Rect,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    let mut effects = handle_slider_event(slider, event, bounds, tokens);
    effects.extend(handle_slider_event(
        disabled_slider,
        event,
        disabled_bounds,
        tokens,
    ));
    effects
}
