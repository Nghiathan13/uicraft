use std::cell::RefCell;
use std::rc::Rc;

use uicraft::prelude::*;
use uicraft_components::{
    code_editor::{
        CodeEditorSelection, code_editor_part, code_editor_viewport, paint_geist_code_editor_scaled,
    },
    tokens::GeistTokens,
};

pub const EDITOR_LABEL: &str = "Rust source editor";

pub const SAMPLE_SOURCE: &str = r#"// Rope-backed virtual code editor
#[derive(Debug, Clone)]
pub struct EditorConfig {
    pub theme: String,
    pub blink_ms: u64,
    pub max_lines: usize,
    pub line_numbers: bool,
}

impl EditorConfig {
    #[must_use]
    pub fn new(theme: &str) -> Self {
        Self {
            theme: theme.to_owned(),
            blink_ms: 530,
            max_lines: 100_000,
            line_numbers: true,
        }
    }

    pub fn build_lines(&self, count: usize) -> Vec<String> {
        let mut lines = vec![];
        for idx in 0..count {
            if idx == 0 {
                println!("theme: {}", self.theme);
            }
            lines.push(format!("let line_{idx} = {idx};"));
        }
        lines
    }
}"#;

pub fn create_code_editor(id: NodeId, platform: PlatformProfile, timer: TimerId) -> CodeEditor {
    CodeEditor::new(id, SAMPLE_SOURCE, platform, Size::default(), 20.0)
        .with_line_numbers(true)
        .with_blink_timer(timer, CaretBlink::DEFAULT_INTERVAL_MS)
}

#[allow(clippy::too_many_arguments)]
pub fn paint_editor_scene(
    editor: &mut CodeEditor,
    selection: &mut CodeEditorSelection,
    scene: &RefCell<Scene>,
    frame: Rect,
    viewport: Size,
    scale: f32,
    engine: &mut TextEngine,
    tokens: &GeistTokens,
) {
    let editor_viewport = code_editor_viewport(frame, tokens);
    let vp_size = Size {
        width: editor_viewport.width,
        height: editor_viewport.height,
    };
    if editor.scroll_model().viewport() != vp_size {
        editor.set_viewport(vp_size);
    }
    selection.resolve(editor, engine, tokens, scale);
    let mut scene = scene.borrow_mut();
    scene.clear_commands();
    paint_geist_code_editor_scaled(
        &mut PaintCx::new(viewport, &mut scene),
        engine,
        editor,
        &mut RustSyntaxHighlighter,
        frame,
        editor.line_height(),
        tokens,
        scale,
    );
}

pub fn mount_editor(
    tree: &mut UnstyledTree,
    editor: &CodeEditor,
    scene: Rc<RefCell<Scene>>,
    area: Rect,
    tokens: &GeistTokens,
) -> Rect {
    let layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(area.width as f32),
            height: taffy::Dimension::length(area.height as f32),
        },
        ..Default::default()
    };
    let part = code_editor_part(editor, EDITOR_LABEL, scene, layout, tokens).z_index(1);
    tree.add_overlay(part, area);
    area
}

pub fn handle_event(
    editor: &mut CodeEditor,
    selection: &mut CodeEditorSelection,
    viewport: Rect,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    let mut effects = selection.handle_pointer(editor, event, viewport);
    if !effects.is_empty() {
        effects.extend(editor.restart_caret_blink());
        if matches!(event, InputEvent::PointerDown { .. }) {
            effects.extend(editor.set_focused(true));
        }
        return effects;
    }
    editor.handle_event(event, now)
}
