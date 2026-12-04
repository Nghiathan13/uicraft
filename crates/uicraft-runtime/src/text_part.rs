use std::borrow::Cow;
use std::ops::Range;

use uicraft_behaviors::{Point, Rect, Size, ensure_caret_visible};

use crate::{
    Color, PaintCx, Scene, ShapedLayout, TextAlign, TextEditPaintStyle, TextEngine, TextOverflow,
    TextStyle,
    text_metrics::{EditorComposition, paint_editor_content},
};

/// Editing state supplied by a text primitive when it builds its part.
#[derive(Clone, PartialEq)]
pub struct TextPartEditor {
    pub cursor: usize,
    pub preedit: Option<String>,
    pub focused: bool,
    pub caret_visible: bool,
    pub multiline: bool,
    pub placeholder: String,
    pub placeholder_style: TextStyle,
    /// Offset cuộn do app đặt (wheel/scrollbar). Runtime bắt đầu từ offset này rồi tự
    /// cuộn thêm để giữ caret trong khung.
    pub scroll_offset: Point,
}

/// Text content with shared layout for drawing, caret placement and pointer selection.
#[derive(Clone, PartialEq)]
pub struct TextPart {
    text: Cow<'static, str>,
    style: TextEditPaintStyle,
    align: TextAlign,
    insets: [f64; 4],
    layout_width: Option<f64>,
    selection: Option<(usize, usize)>,
    selection_separator: &'static str,
    editor: Option<TextPartEditor>,
}

impl TextPart {
    pub fn selectable(
        text: impl Into<Cow<'static, str>>,
        style: TextStyle,
        align: TextAlign,
        selection_color: Color,
    ) -> Self {
        Self {
            text: text.into(),
            style: TextEditPaintStyle::new(style, selection_color, selection_color),
            align,
            insets: [0.0; 4],
            layout_width: None,
            selection: None,
            selection_separator: "\n",
            editor: None,
        }
    }

    pub fn editor(
        text: impl Into<Cow<'static, str>>,
        style: TextEditPaintStyle,
        selection: Option<(usize, usize)>,
        editor: TextPartEditor,
    ) -> Self {
        Self {
            text: text.into(),
            style,
            align: TextAlign::Left,
            insets: [0.0; 4],
            layout_width: None,
            selection,
            selection_separator: "\n",
            editor: Some(editor),
        }
    }

    /// Insets from the part's edges in top, right, bottom, left order.
    pub fn with_insets(mut self, top: f64, right: f64, bottom: f64, left: f64) -> Self {
        self.insets = [top, right, bottom, left];
        self
    }

    /// Số dòng **trực quan** sau soft-wrap tại `width` (logical px).
    ///
    /// Dùng cho `field-sizing: content` — đếm theo `line_count` đã shape (không phải số `\n`).
    pub fn visual_line_count(&self, engine: &mut TextEngine, width: f64, scale: f32) -> usize {
        let [_, right, _, left] = self.insets;
        let content_width = (width - left - right).max(1.0);
        engine
            .measure_text(
                &self.text,
                self.style.text_style,
                Some(content_width as f32),
                scale,
            )
            .line_count
            .max(1)
    }

    /// Chiều cao ưu tiên của textarea tự giãn (CSS `field-sizing: content`).
    ///
    /// `lines` = [`Self::visual_line_count`] kẹp trong `[min_lines, max_lines]`, nhân với
    /// line-height và cộng insets. Vượt `max_lines` thì giữ nguyên chiều cao để phần cuộn xử lý.
    pub fn preferred_height(
        &self,
        engine: &mut TextEngine,
        width: f64,
        scale: f32,
        min_lines: usize,
        max_lines: Option<usize>,
    ) -> f64 {
        let min_lines = min_lines.max(1);
        let max_lines = max_lines.map_or(usize::MAX, |max| max.max(min_lines));
        let lines = self
            .visual_line_count(engine, width, scale)
            .clamp(min_lines, max_lines);
        let style = self.style.text_style;
        let line_height = f64::from(style.size * style.line_height.unwrap_or(1.45));
        let [top, _, bottom, _] = self.insets;
        lines as f64 * line_height + top + bottom
    }

    pub fn with_alignment(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Text inserted after this part when a selection continues into another part.
    /// Blocks use a newline by default. Table cells can use a tab.
    pub fn with_selection_separator(mut self, separator: &'static str) -> Self {
        self.selection_separator = separator;
        self
    }

    /// Shape text in a wider box while keeping paint and hit testing within the viewport.
    pub fn with_layout_width(mut self, width: f64) -> Self {
        self.layout_width = Some(width);
        self
    }

    fn content_rect(&self, viewport: Rect) -> Rect {
        Rect {
            width: self
                .layout_width
                .unwrap_or(viewport.width)
                .max(viewport.width),
            ..viewport
        }
    }

    pub(crate) fn selection_separator(&self) -> &'static str {
        self.selection_separator
    }

    pub(crate) fn selectable_value(&self) -> Option<&str> {
        self.editor.is_none().then_some(self.text.as_ref())
    }

    pub(crate) fn set_selection(&mut self, selection: Option<(usize, usize)>) {
        self.selection = selection;
    }

    pub(crate) fn viewport(&self, bounds: Rect) -> Rect {
        let [top, right, bottom, left] = self.insets;
        Rect {
            x: bounds.x + left,
            y: bounds.y + top,
            width: (bounds.width - left - right).max(0.0),
            height: (bounds.height - top - bottom).max(0.0),
        }
    }

    pub(crate) fn paint_unprepared(&self, cx: &mut PaintCx<'_>, bounds: Rect) {
        let viewport = self.viewport(bounds);
        let (text, style) = match &self.editor {
            Some(editor) if self.text.is_empty() => (
                Cow::Owned(editor.placeholder.clone()),
                editor.placeholder_style,
            ),
            _ => (self.text.clone(), self.style.text_style),
        };
        let content = if self.editor.as_ref().is_some_and(|editor| !editor.multiline) {
            single_line_rect(
                viewport,
                f64::from(style.size * style.line_height.unwrap_or(1.45)),
            )
        } else {
            self.content_rect(viewport)
        };
        cx.push_clip(viewport);
        cx.draw_text_aligned(content, text, style, self.align);
        cx.pop_clip();
    }
}

fn single_line_rect(viewport: Rect, height: f64) -> Rect {
    Rect {
        y: viewport.y + (viewport.height - height).max(0.0) * 0.5,
        height,
        ..viewport
    }
}

pub(crate) struct PreparedTextPart {
    part: TextPart,
    viewport: Rect,
    content: Rect,
    shape: ShapedLayout,
    preedit_range: Option<(Range<usize>, usize)>,
    scale: f32,
    offset: Point,
    /// Vị trí caret + độ dài text của lần prepare trước (để chỉ auto-scroll khi caret đổi).
    editor_cursor: Option<usize>,
    editor_len: usize,
    scene: Scene,
    pub(crate) ime_rect: Option<Rect>,
}

impl PreparedTextPart {
    pub(crate) fn matches(&self, part: &TextPart, viewport: Rect, scale: f32) -> bool {
        self.viewport == viewport && self.scale == scale && self.part == *part
    }

    pub(crate) fn offset(&self) -> Point {
        self.offset
    }

    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }

    pub(crate) fn new(
        part: &TextPart,
        viewport: Rect,
        scale: f32,
        engine: &mut TextEngine,
        previous: Option<&PreparedTextPart>,
    ) -> Self {
        let style = part.style.text_style;
        let mut content = viewport;
        // App (wheel/scrollbar) đặt mốc cuộn; runtime chỉ cuộn thêm để caret luôn thấy.
        let mut offset = part
            .editor
            .as_ref()
            .map_or(Point::default(), |editor| editor.scroll_offset);
        let composition = part.editor.as_ref().and_then(|editor| {
            EditorComposition::new(
                &part.text,
                editor.cursor,
                part.selection,
                editor.preedit.as_deref(),
                part.style,
            )
        });
        let preedit_range = composition
            .as_ref()
            .map(|draft| (draft.replaced.clone(), draft.caret));
        if let Some(editor) = &part.editor {
            let width = editor.multiline.then_some(viewport.width as f32);
            let metrics = if let Some(draft) = &composition {
                engine.measure_rich_text(&draft.runs, TextOverflow::Clip, width, scale)
            } else {
                engine.measure_text_aligned(&part.text, style, part.align, width, scale)
            };
            if !editor.multiline {
                content = single_line_rect(viewport, f64::from(metrics.height));
                content.width = content.width.max(f64::from(metrics.width).ceil() + 3.0);
            } else {
                content.height = content.height.max(f64::from(metrics.height));
            }
            let caret_moved = previous.is_none_or(|previous| {
                previous.editor_cursor != Some(editor.cursor)
                    || previous.editor_len != part.text.len()
            });
            if editor.focused && caret_moved {
                let caret = if let Some(draft) = &composition {
                    engine
                        .layout_rich(content, &draft.runs, part.align, TextOverflow::Clip, scale)
                        .caret_rect_for_index(&draft.text, content, draft.caret, part.align, scale)
                } else {
                    engine.caret_rect_for_index(
                        content,
                        &part.text,
                        style,
                        part.align,
                        editor.cursor,
                        scale,
                    )
                };
                let relative_caret = Rect {
                    x: caret.x - viewport.x,
                    y: caret.y - viewport.y,
                    ..caret
                };
                offset = ensure_caret_visible(
                    relative_caret,
                    Size {
                        width: viewport.width,
                        height: viewport.height,
                    },
                    offset,
                    1.0,
                );
                offset.x = if editor.multiline {
                    0.0
                } else {
                    offset.x.min((content.width - viewport.width).max(0.0))
                };
                offset.y = if editor.multiline {
                    offset.y.min((content.height - viewport.height).max(0.0))
                } else {
                    0.0
                };
            }
            content.x -= offset.x;
            content.y -= offset.y;
        } else {
            content = part.content_rect(viewport);
        }

        let shape = if let Some(draft) = &composition {
            engine.layout_rich(content, &draft.runs, part.align, TextOverflow::Clip, scale)
        } else {
            engine.layout_single(content, &part.text, style, part.align, scale)
        }
        .clone();
        let mut scene = Scene::default();
        let mut cx = PaintCx::new(
            Size {
                width: viewport.width,
                height: viewport.height,
            },
            &mut scene,
        );
        cx.push_clip(viewport);
        let ime_rect = if let Some(editor) = &part.editor {
            if part.text.is_empty() && composition.is_none() {
                cx.draw_text_aligned(
                    content,
                    editor.placeholder.clone(),
                    editor.placeholder_style,
                    part.align,
                );
            }
            let caret = paint_editor_content(
                &mut cx,
                &shape,
                content,
                &part.text,
                editor.cursor,
                editor.focused.then_some(part.selection).flatten(),
                composition,
                editor.caret_visible,
                part.align,
                part.style,
                scale,
            );
            editor.focused.then_some(caret)
        } else {
            if let Some((start, end)) = part.selection {
                for rect in
                    shape.selection_rects(&part.text, content, start..end, part.align, scale)
                {
                    cx.fill_rounded_rect(rect, 0.0, part.style.selection_color);
                }
            }
            cx.draw_text_aligned(content, part.text.clone(), style, part.align);
            None
        };
        cx.pop_clip();
        Self {
            part: part.clone(),
            viewport,
            content,
            shape,
            preedit_range,
            scale,
            offset,
            scene,
            ime_rect,
            editor_cursor: part.editor.as_ref().map(|editor| editor.cursor),
            editor_len: part.text.len(),
        }
    }

    pub(crate) fn index_at(&self, point: Point) -> usize {
        let index = self.shape.index_for_point(self.content, point, self.scale);
        // The displayed IME text occupies bytes that do not yet exist in the input buffer.
        match &self.preedit_range {
            Some((replaced, displayed_end)) if index >= *displayed_end => {
                replaced.end + (index - *displayed_end)
            }
            Some((replaced, _)) if index >= replaced.start => replaced.start,
            _ => index,
        }
    }

    pub(crate) fn contains_text(&self, point: Point) -> bool {
        if !self.viewport.contains(point) {
            return false;
        }
        let [origin_x, origin_y] =
            crate::text::text_origin_px(self.content, self.shape.align, self.scale);
        let scale = f64::from(self.scale);
        let x = (point.x * scale - f64::from(origin_x)) as f32;
        let y = (point.y * scale - f64::from(origin_y)) as f32;
        self.shape.lines.iter().any(|line| {
            y >= line.top
                && y < line.top + line.height
                && self.shape.clusters[line.cluster_range.clone()]
                    .iter()
                    .any(|cluster| x + 1.0 >= cluster.x && x < cluster.x + cluster.w + 1.0)
        })
    }

    pub(crate) fn paint(&self, cx: &mut PaintCx<'_>) {
        cx.append_scene(&self.scene);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_line_uses_the_drawn_origin_and_maps_ime_hits_to_committed_text() {
        let scale = 1.25;
        let viewport = Rect {
            x: 17.3,
            y: 13.4,
            width: 143.8,
            height: 33.0,
        };
        let style = TextStyle::new(12.0, (255, 255, 255));
        let text = "abcDEFghi";
        let part = TextPart::editor(
            text,
            TextEditPaintStyle::new(
                style,
                Color::from_rgb8(0, 0, 0),
                Color::from_rgb8(255, 255, 255),
            ),
            Some((3, 6)),
            TextPartEditor {
                cursor: 6,
                preedit: Some("ô".into()),
                focused: true,
                caret_visible: true,
                multiline: false,
                placeholder: String::new(),
                placeholder_style: style,
                scroll_offset: Point::default(),
            },
        );
        let prepared = PreparedTextPart::new(&part, viewport, scale, &mut TextEngine::new(), None);
        let content = prepared.content;
        let to_physical = f64::from(scale);
        let [origin_x, origin_y] = crate::text::text_origin_px(content, TextAlign::Left, scale);
        assert_eq!(origin_x, 21.75);
        let center = |rect: Rect| rect.y + rect.height * 0.5;
        assert!((center(content) - center(viewport)).abs() <= 1.0 / to_physical);
        let caret = prepared.ime_rect.unwrap();
        assert!((caret.y * to_physical - f64::from(origin_y)).abs() < 1e-6);
        let after = Point {
            x: caret.x + 0.01,
            y: center(caret),
        };
        assert_eq!(prepared.index_at(after), 6);
        let end = Point {
            x: viewport.x + viewport.width - 1.0,
            ..after
        };
        assert_eq!(prepared.index_at(end), text.len());
    }

    #[test]
    fn preferred_height_follows_wrapped_lines_and_clamps_to_auto_size() {
        let style = TextStyle::new(12.0, (255, 255, 255)).line_height(16.0 / 12.0);
        let make = |text: String| {
            let paint = TextEditPaintStyle::new(
                style,
                Color::from_rgb8(0, 0, 0),
                Color::from_rgb8(255, 255, 255),
            );
            TextPart::editor(
                text,
                paint,
                None,
                TextPartEditor {
                    cursor: 0,
                    preedit: None,
                    focused: false,
                    caret_visible: false,
                    multiline: true,
                    placeholder: String::new(),
                    placeholder_style: style,
                    scroll_offset: Point::default(),
                },
            )
            .with_insets(8.0, 12.0, 8.0, 12.0)
        };
        let mut engine = TextEngine::new();
        let line = 16.0;
        let pad = 16.0;

        let one = make("hello".to_owned());
        assert_eq!(one.visual_line_count(&mut engine, 200.0, 1.0), 1);
        let height = one.preferred_height(&mut engine, 200.0, 1.0, 2, Some(10));
        assert!((height - (2.0 * line + pad)).abs() < 0.5, "h={height}");

        let four = make("a\nb\nc\nd".to_owned());
        assert_eq!(four.visual_line_count(&mut engine, 200.0, 1.0), 4);
        let height = four.preferred_height(&mut engine, 200.0, 1.0, 2, Some(10));
        assert!((height - (4.0 * line + pad)).abs() < 0.5, "h={height}");
        // max_lines = 3 -> kẹp chiều cao, phần dư do scroll xử lý.
        let clamped = four.preferred_height(&mut engine, 200.0, 1.0, 2, Some(3));
        assert!((clamped - (3.0 * line + pad)).abs() < 0.5, "h={clamped}");

        // Wrap ở bề rộng hẹp tạo nhiều dòng trực quan hơn số '\n'.
        let long = make("word ".repeat(40));
        assert!(long.visual_line_count(&mut engine, 80.0, 1.0) > 1);
    }
}
