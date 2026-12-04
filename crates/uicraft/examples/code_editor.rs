//! Virtualized Rope `CodeEditor` with `RustSyntaxHighlighter` and `paint_virtual_code_lines`.
//! Run: `cargo run -p uicraft --example code_editor`

use uicraft::prelude::*;

const ID_ROOT: NodeId = NodeId(1);
const ID_EDITOR: NodeId = NodeId(200);
const LINE_HEIGHT: f64 = 22.0;

struct CodeEditorApp {
    editor: CodeEditor,
    highlighter: RustSyntaxHighlighter,
    text_engine: TextEngine,
    viewport: Size,
}

impl CodeEditorApp {
    fn new() -> Self {
        let sample = r#"// UICraft Rope-backed CodeEditor (O(log N) edits, O(1) virtual viewport)
use uicraft::prelude::*;

pub fn greet(name: &str) -> String {
    let count = 42;
    format!("Hello, {name}! #{count}")
}

fn main() {
    println!("{}", greet("UICraft"));
}
"#;
        let viewport = Size {
            width: 800.0,
            height: 520.0,
        };
        let mut editor = CodeEditor::new(
            ID_EDITOR,
            sample,
            PlatformProfile::WindowsLinux,
            viewport,
            LINE_HEIGHT,
        )
        .with_blink_timer(TimerId(1), 530);
        let _ = editor.set_focused(true);
        Self {
            editor,
            highlighter: RustSyntaxHighlighter,
            text_engine: TextEngine::new(),
            viewport,
        }
    }

    fn token_color(kind: SyntaxTokenKind) -> (u8, u8, u8) {
        match kind {
            SyntaxTokenKind::Keyword => (192, 132, 252),
            SyntaxTokenKind::StringLit => (134, 239, 172),
            SyntaxTokenKind::NumberLit => (253, 186, 116),
            SyntaxTokenKind::Comment => (113, 113, 122),
            SyntaxTokenKind::TypeName => (125, 211, 252),
            SyntaxTokenKind::Function => (147, 197, 253),
            SyntaxTokenKind::Macro => (244, 114, 182),
            SyntaxTokenKind::Attribute => (250, 204, 21),
            SyntaxTokenKind::Operator => (161, 161, 170),
            SyntaxTokenKind::Plain => (244, 244, 245),
        }
    }
}

impl App for CodeEditorApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        let eff = self.editor.handle_event(&event, cx.now());
        cx.apply_effects(&eff);
    }

    fn layout(&mut self, viewport: Size) {
        self.viewport = viewport;
        self.editor.set_viewport(Size {
            width: (viewport.width - 32.0).max(200.0),
            height: (viewport.height - 32.0).max(160.0),
        });
    }

    fn hit_test(&self, _point: Point) -> Option<NodeId> {
        Some(ID_EDITOR)
    }

    fn vertical_wheel_step(&self, window_id: WindowId, target: Option<NodeId>) -> Option<f64> {
        (window_id.is_primary() && target == Some(ID_EDITOR)).then(|| self.editor.wheel_step())
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let bg_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: self.viewport.width,
            height: self.viewport.height,
        };
        cx.fill_rounded_rect(bg_rect, 0.0, Color::from_rgb8(9, 9, 11));

        let editor_rect = Rect {
            x: 16.0,
            y: 16.0,
            width: (self.viewport.width - 32.0).max(200.0),
            height: (self.viewport.height - 32.0).max(160.0),
        };
        cx.fill_rounded_rect(editor_rect, 10.0, Color::from_rgb8(17, 17, 20));

        let font_style = TextStyle {
            size: 14.0,
            rgb: (244, 244, 245),
            family: FontFamily::Monospace,
            subpixel: SubpixelMode::Rgb,
            ..TextStyle::default()
        };

        let visible = self.editor.visible_lines(editor_rect.height, 2);
        let lines: Vec<VirtualCodeLine> = visible
            .into_iter()
            .map(|vl| {
                let spans = self.highlighter.highlight_line(vl.line_index, &vl.text);
                let mut runs = Vec::new();
                let mut pos = 0usize;
                for span in spans {
                    if span.start > pos {
                        runs.push(TextRun::new(
                            vl.text[pos..span.start].to_string(),
                            font_style,
                        ));
                    }
                    let rgb = Self::token_color(span.kind);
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

        let cursors: Vec<(usize, usize)> = self
            .editor
            .cursors()
            .iter()
            .map(|c| (c.anchor, c.head))
            .collect();

        paint_virtual_code_lines(
            cx,
            &mut self.text_engine,
            editor_rect,
            &lines,
            self.editor.scroll_y(),
            &cursors,
            self.editor.is_caret_visible(),
            VirtualCodePaintStyle {
                font_style,
                line_height: LINE_HEIGHT,
                show_line_numbers: true,
                gutter_width: 48.0,
                gutter_bg: Color::from_rgb8(24, 24, 27),
                line_number_rgb: (113, 113, 122),
                active_line_bg: Color::from_rgba8(255, 255, 255, 14),
                selection_color: Color::from_rgba8(59, 130, 246, 96),
                caret_color: Color::from_rgb8(250, 250, 250),
                caret_width: 2.0,
            },
            1.0,
        );
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        let mut tree = SemanticsTree::new(ID_ROOT);
        tree.focused = self.editor.is_focused().then_some(ID_EDITOR);
        tree.nodes.push(
            SemanticsNode::new(ID_ROOT, Role::Window, "UICraft CodeEditor")
                .with_bounds(Rect {
                    x: 0.0,
                    y: 0.0,
                    width: self.viewport.width,
                    height: self.viewport.height,
                })
                .with_children([ID_EDITOR]),
        );
        tree.nodes.push(self.editor.semantics_node(
            "Code Editor",
            Rect {
                x: 16.0,
                y: 16.0,
                width: (self.viewport.width - 32.0).max(200.0),
                height: (self.viewport.height - 32.0).max(160.0),
            },
        ));
        Some(tree)
    }
}

fn main() {
    uicraft::run(
        WindowConfig::new("UICraft — Rope CodeEditor", 800.0, 520.0),
        CodeEditorApp::new(),
    );
}
