//! Neutral Timeline recipe — ordered activity and milestone rows.
//! Installed via `uicraft add timeline`. Override `[parts.timeline]` in the theme.

use std::cell::RefCell;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

const DOT_SIZE: f64 = 8.0;

thread_local! {
    static MEASURE_TEXT: RefCell<TextEngine> = RefCell::new(TextEngine::with_cache_limits(32, 128));
}

pub fn timeline_item_part(
    item: &TimelineItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let style = timeline_style(tokens);
    let resolved = style.resolve(&PartState::new());
    let text = text_style(&resolved, tokens);
    let align = resolved.text_align.unwrap_or(TextAlign::Left);
    let height = match layout.size.height.expand() {
        taffy::style::ExpandedDimension::Length(height) => height,
        _ => tokens.ctrl_height,
    };
    let pad = row_padding(text, height);
    PartSpec::new(item.id)
        .layout(layout)
        .semantics(item.semantics_node(Rect::default()))
        .style(style)
        .text_part(
            TextPart::selectable(item_text(item), text, align, selection_color(tokens))
                .with_insets(pad, 0.0, pad, 0.0),
        )
}

fn item_text(item: &TimelineItem) -> String {
    let status = item.status.label();
    match &item.timestamp {
        Some(timestamp) => format!("{} · {status} · {timestamp}", item.title),
        None => format!("{} · {status}", item.title),
    }
}

fn timeline_style(tokens: &GeistTokens) -> Style {
    tokens.themed_only("timeline", Style::new())
}

fn text_style(resolved: &BoxStyle, tokens: &GeistTokens) -> TextStyle {
    let size = resolved.font_size.unwrap_or(tokens.font_size).max(1.0);
    TextStyle {
        size,
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        underline: resolved.text_underline.unwrap_or(false),
        strikethrough: resolved.text_strikethrough.unwrap_or(false),
        rgb: resolved
            .text_color
            .unwrap_or_else(|| GeistTokens::rgb(tokens.fg)),
        line_height: Some(tokens.line_height / tokens.font_size.max(1.0)),
        subpixel: resolved.subpixel.unwrap_or_default(),
        ..TextStyle::default()
    }
}

fn selection_color(tokens: &GeistTokens) -> Color {
    Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92)
}

fn line_height(text: TextStyle) -> f64 {
    f64::from(text.size * text.line_height.unwrap_or(1.45))
}

fn row_padding(text: TextStyle, row_height: f32) -> f64 {
    ((f64::from(row_height) - line_height(text)) * 0.5).max(0.0)
}

/// Minimum height of a list of single-line milestones. Use [`TimelineLayout`] for
/// the actual height at a given width and scale, including any wrapped lines.
pub fn timeline_height(timeline: &Timeline, tokens: &GeistTokens) -> f64 {
    timeline.items().len() as f64 * f64::from(tokens.ctrl_height)
}

struct Row {
    text: String,
    top: f64,
    height: f64,
    marker_y: f64,
    color: Color,
}

/// A measured Timeline. Use its intrinsic height to place it in a layout or
/// to size the content of a scrollable viewport.
pub struct TimelineLayout<'a> {
    timeline: &'a Timeline,
    rows: Vec<Row>,
    width: f64,
    height: f64,
    text_inset: f64,
    row_padding: f64,
    marker_size: f64,
    rail: Color,
    style: Style,
    text_style: TextStyle,
    align: TextAlign,
    selection: Color,
}

impl<'a> TimelineLayout<'a> {
    pub fn measure(
        timeline: &'a Timeline,
        width: f64,
        tokens: &GeistTokens,
        engine: &mut TextEngine,
        scale: f32,
    ) -> Self {
        let width = width.max(0.0);
        let text_inset = (DOT_SIZE + f64::from(tokens.gap)).min(width * 0.5);
        let style = timeline_style(tokens);
        let resolved = style.resolve(&PartState::new());
        let text_style = text_style(&resolved, tokens);
        let align = resolved.text_align.unwrap_or(TextAlign::Left);
        let line_height = line_height(text_style);
        let row_padding = row_padding(text_style, tokens.ctrl_height);
        let mut height = 0.0;
        let rows = timeline
            .items()
            .iter()
            .map(|item| {
                let text = item_text(item);
                let metrics = engine.measure_text_aligned(
                    &text,
                    text_style,
                    align,
                    Some((width - text_inset) as f32),
                    scale,
                );
                let text_height = f64::from(metrics.height);
                let row_height =
                    (text_height + row_padding * 2.0).max(f64::from(tokens.ctrl_height));
                let row = Row {
                    text,
                    top: height,
                    height: row_height,
                    marker_y: height + row_padding + line_height * 0.5,
                    color: match item.status {
                        TimelineStatus::Completed => tokens.success,
                        TimelineStatus::Active => tokens.accent,
                        TimelineStatus::Pending => tokens.fg_muted,
                        TimelineStatus::Error => tokens.danger,
                    },
                };
                height += row_height;
                row
            })
            .collect();
        Self {
            timeline,
            rows,
            width,
            height,
            text_inset,
            row_padding,
            marker_size: DOT_SIZE.min(text_inset),
            rail: tokens.border,
            style,
            text_style,
            align,
            selection: selection_color(tokens),
        }
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    /// Mount the milestones in caller-provided order with native list semantics.
    pub fn mount(self, tree: &mut UnstyledTree, label: &str, origin: Point) {
        if self.rows.is_empty() || self.width <= 0.0 {
            return;
        }

        let bounds = Rect {
            x: origin.x,
            y: origin.y,
            width: self.width,
            height: self.height,
        };
        let mut nodes = self
            .timeline
            .semantics_nodes(label.to_owned(), bounds, |_| Rect::default())
            .into_iter();
        let list = nodes.next().expect("timeline list semantics");
        let markers: Vec<_> = self
            .rows
            .iter()
            .map(|row| (row.marker_y, row.color))
            .collect();
        let dot = self.marker_size;
        let rail = self.rail;
        tree.add_overlay(
            PartSpec::new(self.timeline.root_id())
                .z_index(1)
                .semantics(list)
                .render_slot(move |cx, rect, _| {
                    let center = rect.x + dot * 0.5;
                    let first = markers[0].0;
                    if let Some((last, _)) = markers.last().filter(|_| markers.len() > 1) {
                        let rail_width = 1.0_f64.min(dot);
                        cx.fill_rounded_rect(
                            Rect {
                                x: center - rail_width * 0.5,
                                y: rect.y + first,
                                width: rail_width,
                                height: last - first,
                            },
                            0.0,
                            rail,
                        );
                    }
                    for &(y, color) in &markers {
                        cx.fill_rounded_rect(
                            Rect {
                                x: rect.x,
                                y: rect.y + y - dot * 0.5,
                                width: dot,
                                height: dot,
                            },
                            (dot * 0.5) as f32,
                            color,
                        );
                    }
                }),
            bounds,
        );
        for (row, node) in self.rows.into_iter().zip(nodes) {
            tree.add_overlay_child(
                self.timeline.root_id(),
                PartSpec::new(node.id)
                    .style(self.style.clone())
                    .semantics(node)
                    .text_part(
                        TextPart::selectable(row.text, self.text_style, self.align, self.selection)
                            .with_insets(self.row_padding, 0.0, self.row_padding, 0.0),
                    ),
                Rect {
                    x: bounds.x + self.text_inset,
                    y: bounds.y + row.top,
                    width: bounds.width - self.text_inset,
                    height: row.height,
                },
            );
        }
    }
}

/// Mount an intrinsically sized Timeline at `bounds`'s origin and width at scale 1.
/// Use [`TimelineLayout::measure`] to measure at the window's current scale.
pub fn mount_timeline(
    tree: &mut UnstyledTree,
    timeline: &Timeline,
    label: &str,
    bounds: Rect,
    tokens: &GeistTokens,
) {
    let layout = MEASURE_TEXT.with_borrow_mut(|engine| {
        TimelineLayout::measure(timeline, bounds.width, tokens, engine, 1.0)
    });
    layout.mount(
        tree,
        label,
        Point {
            x: bounds.x,
            y: bounds.y,
        },
    );
}
