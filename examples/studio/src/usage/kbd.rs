use uicraft::prelude::*;
use uicraft_components::{
    kbd::{KbdChord, kbd_part_with_label, kbd_size},
    tokens::GeistTokens,
};

const DISMISS: &str = "Dismiss dialog";
const COMMAND: &str = "Command palette";

pub const CHORD: ([&str; 2], &str, &str) = if cfg!(target_os = "macos") {
    (["⌘", "K"], "", "Command plus K")
} else {
    (["Ctrl", "K"], "+", "Control plus K")
};

pub struct KbdPreviewMetrics {
    escape: Size,
    chord: KbdChord,
    label_width: f64,
}

pub fn measure_preview(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> KbdPreviewMetrics {
    let style = tokens.control_text(tokens.fg);
    let label_width = [DISMISS, COMMAND]
        .into_iter()
        .map(|label| engine.measure_text(label, style, None, scale).width)
        .fold(0.0, f32::max);
    KbdPreviewMetrics {
        escape: kbd_size("Esc", tokens, engine, scale),
        chord: KbdChord::measure(&CHORD.0, CHORD.1, tokens, engine, scale),
        label_width: f64::from(label_width.ceil()),
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    [dismiss, escape, command, chord]: [NodeId; 4],
    area: Rect,
    metrics: &KbdPreviewMetrics,
    tokens: &GeistTokens,
) {
    let height = metrics.escape.height;
    let gap = f64::from(tokens.gap);
    let shortcut_width = metrics.escape.width.max(metrics.chord.size().width);
    let row_width = metrics.label_width + gap + shortcut_width;
    let stacked = area.width < row_width;
    let label_height = if stacked {
        f64::from(tokens.line_height)
    } else {
        height
    };
    let key_top = if stacked {
        label_height + gap * 0.5
    } else {
        0.0
    };
    let row_height = height + key_top;
    let width = if stacked {
        area.width.min(metrics.label_width.max(shortcut_width))
    } else {
        row_width
    };
    let x = area.x + (area.width - width) * 0.5;
    let mut y = area.y + ((area.height - 2.0 * row_height - gap) * 0.5).max(0.0);
    let style = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    for (label_id, label, shortcut, key_width) in [
        (
            dismiss,
            DISMISS,
            kbd_part_with_label(escape, "Esc", "Escape", metrics.escape.width as f32, tokens),
            metrics.escape.width,
        ),
        (
            command,
            COMMAND,
            metrics.chord.part(chord, CHORD.2, tokens),
            metrics.chord.size().width,
        ),
    ] {
        let key_width = key_width.min(width);
        tree.add_overlay(
            PartSpec::new(label_id)
                .z_index(1)
                .semantics(SemanticsNode::new(label_id, Role::Label, label))
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, label, style)),
            Rect {
                x,
                y,
                width: if stacked { width } else { metrics.label_width },
                height: label_height,
            },
        );
        tree.add_overlay(
            shortcut.z_index(1),
            Rect {
                x: if stacked { x } else { x + width - key_width },
                y: y + key_top,
                width: key_width,
                height,
            },
        );
        y += row_height + gap;
    }
}
