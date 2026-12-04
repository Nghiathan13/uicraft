use uicraft::prelude::*;
use uicraft_components::{meter::meter_part, tokens::GeistTokens};

pub const LABEL: &str = "GPU memory usage";
const CAPACITY: f64 = 8.0;
const PREFERRED_LIMIT: f64 = 4.0;
const CRITICAL_LIMIT: f64 = 7.0;

pub fn create_meter(id: NodeId) -> Meter {
    Meter::new(id, 0.0, CAPACITY, 6.0).with_thresholds(
        Some(PREFERRED_LIMIT),
        Some(CRITICAL_LIMIT),
        Some(0.0),
    )
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    meter: &Meter,
    [label_id, detail_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(328.0);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let bar_height = 8.0;
    let height = 2.0 * line + 2.0 * gap + bar_height;
    let header = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height: line,
    };
    let value = meter.value();
    let status = match meter.status() {
        MeterStatus::Optimal => "Preferred",
        MeterStatus::Suboptimal => "Elevated",
        MeterStatus::Critical => "Critical",
    };
    let measured = format!("{value} / {CAPACITY} GiB");
    let text = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .render_slot(move |cx, rect, _| {
                cx.draw_text_left_cow(rect, LABEL, text);
                cx.draw_text_right(rect, &measured, text);
            }),
        header,
    );
    let bar = Rect {
        y: header.y + line + gap,
        height: bar_height,
        ..header
    };
    let accessible = meter
        .clone()
        .with_value_text(format!("{value} of {CAPACITY} GiB used, {status}"));
    let mut part = meter_part(&accessible, LABEL, Default::default(), tokens).z_index(1);
    if let Some(node) = &mut part.semantics {
        node.labelled_by.push(label_id);
        node.described_by.push(detail_id);
    }
    tree.add_overlay(part, bar);
    let detail =
        format!("{status} · Preferred ≤ {PREFERRED_LIMIT} GiB · Critical > {CRITICAL_LIMIT} GiB");
    let muted = tokens.control_text(tokens.fg_muted);
    tree.add_overlay(
        PartSpec::new(detail_id)
            .z_index(1)
            .semantics(SemanticsNode::new(detail_id, Role::Label, detail.clone()))
            .render_slot(move |cx, rect, _| cx.draw_text_left(rect, &detail, muted)),
        Rect {
            y: bar.y + bar_height + gap,
            ..header
        },
    );
}
