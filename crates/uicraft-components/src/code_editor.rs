//! Geist CodeEditor recipe — Rope-backed virtual code editor with Geist syntax palette.
//! Installed via `uicraft add code-editor`. Edit freely to fit your design system.

use uicraft::behaviors::DragBehavior;
use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

/// Editor surface style: `[parts.code_editor]` -> `[parts.input]` -> neutral fallback.
pub fn code_editor_style(tokens: &GeistTokens) -> Style {
    tokens.themed("code_editor", ThemeRole::Input)
}

/// Content bounds for scrolling and hit-testing inside the editor frame.
pub fn code_editor_viewport(frame: Rect, tokens: &GeistTokens) -> Rect {
    let surface = code_editor_style(tokens).resolve(&PartState::default());
    editor_viewport(
        frame,
        surface.radius.unwrap_or(tokens.radius_card),
        surface.border_width.unwrap_or(1.0),
    )
}

fn editor_viewport(frame: Rect, radius: f32, border_width: f32) -> Rect {
    let max_inset = (frame.width.min(frame.height) * 0.5).max(0.0);
    let radius = f64::from(radius).clamp(0.0, max_inset);
    // Keep the rectangular content and its overlay inside the rounded corners.
    let corner_inset = radius * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
    let inset = (corner_inset + f64::from(border_width.max(0.0)))
        .ceil()
        .min(max_inset);
    Rect {
        x: frame.x + inset,
        y: frame.y + inset,
        width: (frame.width - 2.0 * inset).max(0.0),
        height: (frame.height - 2.0 * inset).max(0.0),
    }
}

fn editor_surface_bg(tokens: &GeistTokens) -> Color {
    let surface = code_editor_style(tokens).resolve(&PartState::default());
    match surface.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    }
}

fn is_dark_surface(tokens: &GeistTokens) -> bool {
    relative_luminance(editor_surface_bg(tokens)) < 0.5
}

pub fn geist_syntax_rgb(kind: SyntaxTokenKind, tokens: &GeistTokens) -> (u8, u8, u8) {
    let dark = is_dark_surface(tokens);
    match kind {
        SyntaxTokenKind::Keyword => {
            if dark {
                (192, 132, 252)
            } else {
                (126, 34, 206)
            }
        }
        SyntaxTokenKind::StringLit => {
            if dark {
                (134, 239, 172)
            } else {
                (21, 128, 61)
            }
        }
        SyntaxTokenKind::NumberLit => {
            if dark {
                (253, 186, 116)
            } else {
                (194, 65, 12)
            }
        }
        SyntaxTokenKind::Comment => GeistTokens::rgb(tokens.fg_muted),
        SyntaxTokenKind::TypeName => {
            if dark {
                (125, 211, 252)
            } else {
                (3, 105, 161)
            }
        }
        SyntaxTokenKind::Function => {
            if dark {
                (147, 197, 253)
            } else {
                (29, 78, 216)
            }
        }
        SyntaxTokenKind::Macro => {
            if dark {
                (244, 114, 182)
            } else {
                (190, 24, 93)
            }
        }
        SyntaxTokenKind::Attribute => {
            if dark {
                (250, 204, 21)
            } else {
                (133, 77, 14)
            }
        }
        SyntaxTokenKind::Operator => GeistTokens::rgb(tokens.fg_muted),
        SyntaxTokenKind::Plain => GeistTokens::rgb(tokens.fg),
    }
}

fn code_paint_style(
    tokens: &GeistTokens,
    line_height: f64,
    show_line_numbers: bool,
) -> VirtualCodePaintStyle {
    let active_line_bg = if is_dark_surface(tokens) {
        Color::from_rgba8(255, 255, 255, 14)
    } else {
        Color::from_rgba8(0, 0, 0, 12)
    };
    VirtualCodePaintStyle {
        font_style: TextStyle {
            size: 13.5,
            rgb: GeistTokens::rgb(tokens.fg),
            family: FontFamily::Monospace,
            subpixel: SubpixelMode::Rgb,
            ..TextStyle::default()
        },
        line_height,
        show_line_numbers,
        gutter_width: 48.0,
        gutter_bg: tokens.surface_elevated,
        line_number_rgb: GeistTokens::rgb(tokens.fg_muted),
        active_line_bg,
        selection_color: Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92),
        caret_color: tokens.fg,
        caret_width: 2.0,
    }
}

/// Interactive `PartSpec` for a [`CodeEditor`] that replays a prepared [`Scene`]
/// and renders focus-visible rings from [`code_editor_style`].
pub fn code_editor_part(
    editor: &CodeEditor,
    aria_label: &'static str,
    scene: std::rc::Rc<std::cell::RefCell<Scene>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = editor.is_disabled();
    let style = code_editor_style(tokens);
    let border_style = style.clone();
    let fallback_radius = tokens.radius_ctrl;
    PartSpec::new(editor.id())
        .layout(layout)
        .interactive(!disabled)
        .text_input(true)
        .cursor(CursorIcon::Text)
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
        .semantics(editor.semantics_node(aria_label, Rect::default()))
        .style(style)
        .render_slot(move |cx, rect, state| {
            cx.append_scene(&scene.borrow());
            if !state.flags.is_empty() {
                let resolved = border_style.resolve(state);
                if let (Some(width), Some(color)) = (resolved.border_width, resolved.border_color)
                    && width > 0.0
                {
                    cx.stroke_rounded_rect(
                        rect,
                        resolved.radius.unwrap_or(fallback_radius),
                        width,
                        color,
                    );
                }
            }
        })
}

#[derive(Clone, Copy)]
struct SelectionPoint {
    position: Point,
    viewport: Rect,
    scroll_y: f64,
}

/// Pointer selection for an unwrapped code viewport. Resolve pending positions
/// in the text layout pass, using the same engine and scale as the painter.
#[derive(Default)]
pub struct CodeEditorSelection {
    drag: DragBehavior,
    anchor: Option<SelectionPoint>,
    head: Option<SelectionPoint>,
}

impl CodeEditorSelection {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        self.anchor = None;
        self.head = None;
        self.drag.cancel()
    }

    pub fn handle_pointer(
        &mut self,
        editor: &CodeEditor,
        event: &InputEvent,
        viewport: Rect,
    ) -> Vec<Effect> {
        let point = |position| SelectionPoint {
            position,
            viewport,
            scroll_y: editor.scroll_y(),
        };
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                target: Some(target),
            } if *target == editor.id() => {
                self.anchor = Some(point(*position));
                self.head = None;
                self.drag
                    .pointer_down(PointerButton::Primary, *target, *position)
            }
            InputEvent::PointerMoved { position, .. } if self.drag.is_dragging() => {
                if self
                    .drag
                    .pointer_move(*position)
                    .is_some_and(|delta| delta.dx != 0.0 || delta.dy != 0.0)
                {
                    self.head = Some(point(*position));
                    vec![Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
                ..
            } if self.drag.is_dragging() => {
                self.head = Some(point(*position));
                self.drag.pointer_up(PointerButton::Primary)
            }
            InputEvent::WindowFocused(false) => self.cancel(),
            _ => Vec::new(),
        }
    }

    pub fn resolve(
        &mut self,
        editor: &mut CodeEditor,
        engine: &mut TextEngine,
        tokens: &GeistTokens,
        scale: f32,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        let line_height = editor.line_height();
        let style = code_paint_style(tokens, line_height, editor.has_line_numbers());
        for (pending, extend) in [(self.anchor.take(), false), (self.head.take(), true)] {
            let Some(point) = pending else { continue };
            let last_pixel = f64::from(1.0 / scale.max(0.01));
            let y = (point.position.y - point.viewport.y)
                .clamp(0.0, (point.viewport.height - last_pixel).max(0.0))
                + point.scroll_y;
            let line =
                ((y / line_height).floor() as usize).min(editor.line_count().saturating_sub(1));
            let text = editor.line(line);
            let rect = Rect {
                y: point.viewport.y + line as f64 * line_height - point.scroll_y,
                height: line_height,
                ..style.code_text_rect(point.viewport, false)
            };
            let offset = engine.index_for_point(
                rect,
                &text,
                style.row_text_style(),
                TextAlign::Left,
                Point {
                    x: point.position.x,
                    y: rect.y + line_height * 0.5,
                },
                scale,
            );
            effects.extend(
                editor.set_primary_cursor(editor.rope().line_to_byte(line) + offset, extend),
            );
        }
        effects
    }
}

/// Paints a virtualized `CodeEditor` viewport with Rust syntax highlighting and Geist tokens.
/// Use [`code_editor_viewport`] with the same frame for the scroll model and pointer selection.
pub fn paint_geist_code_editor(
    cx: &mut PaintCx<'_>,
    text_engine: &mut TextEngine,
    editor: &CodeEditor,
    highlighter: &mut dyn SyntaxHighlighter,
    frame: Rect,
    line_height: f64,
    tokens: &GeistTokens,
) {
    paint_geist_code_editor_scaled(
        cx,
        text_engine,
        editor,
        highlighter,
        frame,
        line_height,
        tokens,
        1.0,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn paint_geist_code_editor_scaled(
    cx: &mut PaintCx<'_>,
    text_engine: &mut TextEngine,
    editor: &CodeEditor,
    highlighter: &mut dyn SyntaxHighlighter,
    frame: Rect,
    line_height: f64,
    tokens: &GeistTokens,
    scale: f32,
) {
    let surface = code_editor_style(tokens).resolve(&PartState::default());
    let bg = match surface.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    let radius = surface.radius.unwrap_or(tokens.radius_card);
    let border_width = surface.border_width.unwrap_or(1.0);
    let viewport = editor_viewport(frame, radius, border_width);
    cx.fill_rounded_rect(frame, radius, bg);

    let style = code_paint_style(tokens, line_height, editor.has_line_numbers());
    let font_style = style.font_style;

    let visible = editor.visible_lines(viewport.height, 2);
    let lines: Vec<VirtualCodeLine> = visible
        .into_iter()
        .map(|vl| {
            let spans = highlighter.highlight_line(vl.line_index, &vl.text);
            let mut runs = Vec::new();
            let mut pos = 0usize;
            for span in spans {
                if span.start > pos {
                    runs.push(TextRun::new(
                        vl.text[pos..span.start].to_string(),
                        font_style,
                    ));
                }
                let rgb = geist_syntax_rgb(span.kind, tokens);
                runs.push(TextRun::new(
                    vl.text[span.start..span.end].to_string(),
                    TextStyle { rgb, ..font_style },
                ));
                pos = span.end;
            }
            if pos < vl.text.len() {
                runs.push(TextRun::new(vl.text[pos..].to_string(), font_style));
            }
            VirtualCodeLine {
                line_index: vl.line_index,
                byte_start: vl.byte_start,
                byte_end: vl.byte_end,
                text: vl.text,
                runs,
            }
        })
        .collect();

    let cursors: Vec<(usize, usize)> = editor
        .cursors()
        .iter()
        .map(|c| (c.anchor, c.head))
        .collect();

    let _ = paint_virtual_code_lines_wrapped(
        cx,
        text_engine,
        viewport,
        &lines,
        editor.scroll_y(),
        &cursors,
        editor.is_caret_visible(),
        style,
        editor.has_soft_wrap(),
        scale,
    );
    if border_width > 0.0 {
        cx.stroke_rounded_rect(
            frame,
            radius,
            border_width,
            surface.border_color.unwrap_or(tokens.border),
        );
    }
}
