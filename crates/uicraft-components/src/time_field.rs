//! Neutral TimeField recipe — segmented HH:MM:SS input (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add time-field`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn time_field_style(tokens: &GeistTokens) -> Style {
    tokens.themed("time_field", ThemeRole::Input)
}

pub fn time_field_segment_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg))
                .font_family(FontFamily::Monospace),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .text_color(GeistTokens::rgb(tokens.fg_disabled))
                .focus_ring(0.0, 0.0, tokens.border_disabled),
        )
}

pub fn time_field_part(
    field: &TimeField,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let part = PartSpec::new(field.id())
        .layout(layout)
        .interactive(true)
        .text_input(!field.is_read_only() && !field.is_disabled())
        .cursor(time_field_cursor(field))
        .state(time_field_state(field))
        .semantics(field.semantics_node(label, Rect::default()))
        .style(time_field_style(tokens));
    let segment = field.active_segment();
    let mut display = field.formatted();
    if let Some(draft) = field.segment_editor(segment) {
        let offset = match segment {
            TimeSegment::Hour => 0,
            TimeSegment::Minute => 3,
            TimeSegment::Second => 6,
            TimeSegment::DayPeriod => display.len() - 2,
        };
        display.replace_range(offset..offset + 2, draft.text());
        part.text_part(time_editor_part(
            draft,
            display,
            offset,
            field.is_caret_visible(),
            tokens.control_text(tokens.fg),
            tokens,
        ))
    } else {
        part.text(display)
    }
}

fn time_field_cursor(field: &TimeField) -> CursorIcon {
    if field.is_disabled() {
        CursorIcon::NotAllowed
    } else if field.is_read_only() {
        CursorIcon::Default
    } else {
        CursorIcon::Text
    }
}

fn time_field_state(field: &TimeField) -> PartState {
    PartState::new()
        .with_flag(PartStateFlags::DISABLED, field.is_disabled())
        .with_flag(PartStateFlags::READ_ONLY, field.is_read_only())
        .with_flag(PartStateFlags::INVALID, field.error_segment().is_some())
}

fn time_editor_part(
    draft: &TextBuffer,
    display: String,
    offset: usize,
    caret_visible: bool,
    text: TextStyle,
    tokens: &GeistTokens,
) -> TextPart {
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    TextPart::editor(
        display,
        TextEditPaintStyle::new(text, selection, tokens.fg),
        draft
            .selection_range()
            .map(|(start, end)| (offset + start, offset + end)),
        TextPartEditor {
            cursor: offset + draft.cursor(),
            preedit: draft.preedit().map(str::to_owned),
            focused: true,
            caret_visible: caret_visible
                && (draft.selection_range().is_none() || draft.is_composing()),
            multiline: false,
            placeholder: "--".into(),
            placeholder_style: TextStyle {
                rgb: GeistTokens::rgb(tokens.fg_muted),
                ..text
            },
            scroll_offset: Point::default(),
        },
    )
}

pub fn time_field_size(field: &TimeField, tokens: &GeistTokens) -> Size {
    let count = field.segments().len() as f64;
    let height = f64::from(tokens.ctrl_height);
    Size {
        width: count * height + (count - 1.0) * f64::from(tokens.gap),
        height,
    }
}

struct SegmentLayout {
    size: Size,
    columns: usize,
    cell_width: f64,
    gap: f64,
}

fn segment_layout(field: &TimeField, width: f64, tokens: &GeistTokens) -> SegmentLayout {
    let count = field.segments().len();
    let preferred = time_field_size(field, tokens);
    let width = width.max(0.0);
    let gap = f64::from(tokens.gap);
    let min_cell = 24.0_f64.min(preferred.height);
    let columns = (((width + gap) / (min_cell + gap)) as usize).clamp(1, count);
    let rows = count.div_ceil(columns);
    SegmentLayout {
        size: Size {
            width,
            height: rows as f64 * preferred.height + (rows - 1) as f64 * gap,
        },
        columns,
        cell_width: (width - (columns - 1) as f64 * gap) / columns as f64,
        gap,
    }
}

/// Size the field for the available width, allowing whole segments to wrap.
pub fn time_field_size_for_width(field: &TimeField, width: f64, tokens: &GeistTokens) -> Size {
    segment_layout(
        field,
        width.min(time_field_size(field, tokens).width),
        tokens,
    )
    .size
}

/// Mount the visible segments and their shared appearance using one set of hit bounds.
pub fn mount_time_field_segments(
    tree: &mut UnstyledTree,
    field: &TimeField,
    ids: [NodeId; 4],
    label: &'static str,
    labelled_by: Option<NodeId>,
    bounds: Rect,
    tokens: &GeistTokens,
) {
    mount_time_field_segments_with_error(
        tree,
        field,
        ids,
        label,
        [labelled_by, None],
        bounds,
        tokens,
    );
}

/// Connect the field label and the optional feedback part to the mounted segments.
pub fn mount_time_field_segments_with_error(
    tree: &mut UnstyledTree,
    field: &TimeField,
    ids: [NodeId; 4],
    label: &'static str,
    [labelled_by, error_id]: [Option<NodeId>; 2],
    mut bounds: Rect,
    tokens: &GeistTokens,
) {
    let segments = field.segments();
    let SegmentLayout {
        size,
        columns,
        cell_width,
        gap,
    } = segment_layout(field, bounds.width, tokens);
    let rows = segments.len().div_ceil(columns);
    bounds.width = size.width;
    if rows > 1 {
        bounds.height = bounds.height.max(size.height);
    }
    let row_height = (bounds.height - (rows - 1) as f64 * gap) / rows as f64;
    let stride = cell_width + gap;
    let row_stride = row_height + gap;
    let separators = segments.len() - 1 - usize::from(field.has_segment(TimeSegment::DayPeriod));
    let colon_color = if field.is_disabled() {
        tokens.fg_disabled
    } else {
        tokens.fg_muted
    };
    let colon_style = tokens.control_text(colon_color);
    let line_height = f64::from(tokens.line_height).min(row_height);
    let line_inset = (row_height - line_height) * 0.5;
    let group = field.id();
    let mut semantics = field.group_semantics(ids, label, bounds);
    if let Some(id) = labelled_by {
        semantics.label = "".into();
        semantics.labelled_by.push(id);
    }
    let cursor = time_field_cursor(field);
    let state = time_field_state(field);
    tree.add_overlay(
        PartSpec::new(group)
            .z_index(1)
            .interactive(true)
            .cursor(cursor)
            .state(state)
            .semantics(semantics)
            .style(time_field_style(tokens))
            .render_slot(move |cx, rect, _| {
                for index in 0..separators {
                    let column = index % columns;
                    if column + 1 == columns {
                        continue;
                    }
                    let row = index / columns;
                    cx.draw_text_centered_cow(
                        Rect {
                            x: rect.x + stride * column as f64 + cell_width,
                            y: rect.y + row_stride * row as f64 + line_inset,
                            width: gap,
                            height: line_height,
                        },
                        ":",
                        colon_style,
                    );
                }
            }),
        bounds,
    );

    let style = time_field_segment_style(tokens);
    let text_input = !field.is_read_only() && !field.is_disabled();
    let foreground = if field.is_disabled() {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let text = TextStyle::new(tokens.font_size, GeistTokens::rgb(foreground))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .family(FontFamily::Monospace);
    for (index, segment) in segments.into_iter().enumerate() {
        let Some(id) = field.segment_node_id(ids, segment) else {
            continue;
        };
        let rect = Rect {
            x: bounds.x + stride * (index % columns) as f64,
            y: bounds.y + row_stride * (index / columns) as f64,
            width: cell_width,
            height: row_height,
        };
        let mut semantics = field.segment_semantics(id, segment, rect);
        if let Some(error_id) = error_id
            && semantics.invalid == Some(InvalidState::True)
        {
            semantics = semantics.with_error_message(error_id);
        }
        let part = PartSpec::new(id)
            .interactive(true)
            .text_input(text_input)
            .cursor(cursor)
            .state(state)
            .semantics(semantics)
            .style(style.clone());
        let part = if let Some(draft) = field.segment_editor(segment) {
            part.text_part(
                time_editor_part(
                    draft,
                    draft.text().to_owned(),
                    0,
                    field.is_caret_visible(),
                    text,
                    tokens,
                )
                .with_alignment(TextAlign::Center),
            )
        } else {
            let label = field.segment_text(segment);
            part.render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(
                    Rect {
                        y: rect.y + line_inset,
                        height: line_height,
                        ..rect
                    },
                    label.clone(),
                    text.overflow(TextOverflow::Ellipsis),
                );
            })
        };
        tree.add_overlay_child(group, part, rect);
    }
}

/// Show the committed time or explain the rejected entry. Mount alongside the field.
pub fn time_field_feedback_part(field: &TimeField, id: NodeId, tokens: &GeistTokens) -> PartSpec {
    let (message, text, color) = if let Some(error) = field.error_message() {
        (error.clone(), error, tokens.danger)
    } else {
        (String::new(), field.formatted(), tokens.fg_muted)
    };
    let style = tokens.control_text(color);
    PartSpec::new(id)
        .semantics(
            SemanticsNode::new(id, Role::Status, message)
                .with_live(LiveRegion::Polite)
                .with_live_atomic(true),
        )
        .static_text(tokens.selectable_text(text, style, TextAlign::Left))
}
