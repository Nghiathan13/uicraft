//! Primitive `CodeEditor` (Large-Document Engine chuẩn IDE — Wave 8 Pha 8.4):
//! - Lưu trữ trên **B-Tree [`Rope`]** ($O(\log N)$ cho tài liệu **100.000+ dòng / 10+ MB**, 0 deps).
//! - **Multi-Cursor**: nhiều con trỏ & vùng chọn đồng thời (`add_cursor`, `add_cursor_above`, `add_cursor_below`),
//!   tự động gộp các con trỏ chồng lấn sau mỗi thao tác gõ/xóa/di chuyển.
//! - **Undo/Redo $O(\log N)$**: lưu bản vá nhỏ gọn (`TextPatch`), không sao chép toàn bộ tài liệu 10 MB!
//! - **Virtual Viewport $O(1)$**: chỉ lấy đúng ~30 dòng hiển thị qua `ScrollModel` + `virtual_visible_range`.
//! - **Soft Wrap** + **Line Numbers** + **Syntax Highlighting Hook** tách rời parser ([`SyntaxHighlighter`] + [`RustSyntaxHighlighter`]).
//! - **Auto-Semantics WAI-ARIA 1.2** (`Role::TextInput` multiline, 0 vi phạm `audit_semantics_tree()`).
//!
//! Spec: VS Code / Zed / Xi-Editor Rope-Backed Multi-Cursor Code Editor

use std::borrow::Cow;
use std::ops::Range;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PlatformProfile, PointerButton, Rect, Role, Rope, ScrollModel,
    SemanticAction, SemanticsNode, Size, TimerId, Timestamp, next_grapheme_boundary,
    prev_grapheme_boundary, virtual_visible_range,
};

/// Phân loại token cú pháp trung lập (không ràng buộc màu sắc — user tự ánh xạ màu ở tầng vẽ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxTokenKind {
    Plain,
    Keyword,
    TypeName,
    Function,
    StringLit,
    NumberLit,
    Comment,
    Operator,
    Macro,
    Attribute,
}

/// Một dải byte cục bộ trên 1 dòng thuộc 1 loại token cú pháp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub kind: SyntaxTokenKind,
}

/// Hook tô màu cú pháp tách rời parser: user có thể cắm `tree-sitter`, `syntect` hoặc lexer tự viết!
pub trait SyntaxHighlighter {
    fn highlight_line(&mut self, line_index: usize, line_text: &str) -> Vec<HighlightSpan>;
}

/// Highlighter mặc định không tô màu (toàn bộ là `Plain`).
#[derive(Debug, Default, Clone, Copy)]
pub struct PlainHighlighter;

impl SyntaxHighlighter for PlainHighlighter {
    fn highlight_line(&mut self, _line_index: usize, line_text: &str) -> Vec<HighlightSpan> {
        if line_text.is_empty() {
            Vec::new()
        } else {
            vec![HighlightSpan {
                start: 0,
                end: line_text.len(),
                kind: SyntaxTokenKind::Plain,
            }]
        }
    }
}

/// Lexer Rust tốc độ cao tích hợp sẵn (0 dependencies) phục vụ minh họa & test `SyntaxHighlighter`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RustSyntaxHighlighter;

impl SyntaxHighlighter for RustSyntaxHighlighter {
    fn highlight_line(&mut self, _line_index: usize, line: &str) -> Vec<HighlightSpan> {
        let mut out = Vec::new();
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0usize;

        while i < len {
            let b = bytes[i];
            // Comment dòng `// ...`
            if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
                out.push(HighlightSpan {
                    start: i,
                    end: len,
                    kind: SyntaxTokenKind::Comment,
                });
                break;
            }
            // Attribute `#[...]` hoặc `#![...]`
            if b == b'#' && i + 1 < len && (bytes[i + 1] == b'[' || bytes[i + 1] == b'!') {
                let start = i;
                while i < len && bytes[i] != b']' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                out.push(HighlightSpan {
                    start,
                    end: i,
                    kind: SyntaxTokenKind::Attribute,
                });
                continue;
            }
            // Chuỗi `"..."`
            if b == b'"' {
                let start = i;
                i += 1;
                while i < len {
                    if bytes[i] == b'\\' && i + 1 < len {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                out.push(HighlightSpan {
                    start,
                    end: i,
                    kind: SyntaxTokenKind::StringLit,
                });
                continue;
            }
            // Số `0..9`
            if b.is_ascii_digit() {
                let start = i;
                while i < len
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
                {
                    i += 1;
                }
                out.push(HighlightSpan {
                    start,
                    end: i,
                    kind: SyntaxTokenKind::NumberLit,
                });
                continue;
            }
            // Định danh / từ khóa / macro / tên kiểu
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                if i < len && bytes[i] == b'!' {
                    i += 1;
                    out.push(HighlightSpan {
                        start,
                        end: i,
                        kind: SyntaxTokenKind::Macro,
                    });
                    continue;
                }
                let kind = if is_rust_keyword(word) {
                    SyntaxTokenKind::Keyword
                } else if word.bytes().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    SyntaxTokenKind::TypeName
                } else if i < len && bytes[i] == b'(' {
                    SyntaxTokenKind::Function
                } else {
                    SyntaxTokenKind::Plain
                };
                out.push(HighlightSpan {
                    start,
                    end: i,
                    kind,
                });
                continue;
            }
            // Toán tử / dấu ngoặc
            if matches!(
                b,
                b'=' | b'+' | b'-' | b'*' | b'/' | b'<' | b'>' | b'&' | b'|' | b':' | b';'
            ) {
                out.push(HighlightSpan {
                    start: i,
                    end: i + 1,
                    kind: SyntaxTokenKind::Operator,
                });
                i += 1;
                continue;
            }
            // Ký tự UTF-8 khác (khoảng trắng, tiếng Việt ngoài chuỗi...)
            let start = i;
            let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
            i += ch_len;
            if let Some(last) = out.last_mut()
                && last.kind == SyntaxTokenKind::Plain
                && last.end == start
            {
                last.end = i;
            } else {
                out.push(HighlightSpan {
                    start,
                    end: i,
                    kind: SyntaxTokenKind::Plain,
                });
            }
        }
        out
    }
}

fn is_rust_keyword(w: &str) -> bool {
    matches!(
        w,
        "fn" | "let"
            | "mut"
            | "pub"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "for"
            | "in"
            | "if"
            | "else"
            | "match"
            | "while"
            | "loop"
            | "return"
            | "use"
            | "mod"
            | "const"
            | "static"
            | "true"
            | "false"
            | "self"
            | "Self"
            | "as"
            | "where"
            | "async"
            | "await"
    )
}

/// Một con trỏ (có thể đi kèm vùng chọn) trong chế độ Multi-Cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionCursor {
    pub anchor: usize,
    pub head: usize,
    pub preferred_col: Option<usize>,
}

impl SelectionCursor {
    pub const fn caret(pos: usize) -> Self {
        Self {
            anchor: pos,
            head: pos,
            preferred_col: None,
        }
    }

    pub const fn range(self) -> (usize, usize) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub const fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

/// Một dòng hiển thị trích ra $O(\log N + K)$ từ Rope cho Virtual Viewport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleEditorLine {
    pub line_index: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
struct TextPatch {
    pos: usize,
    deleted: String,
    inserted: String,
}

#[derive(Debug, Clone)]
struct EditTransaction {
    /// Danh sách bản vá đã áp dụng theo thứ tự từ cuối lên đầu tài liệu.
    patches: Vec<TextPatch>,
    cursors_before: Vec<SelectionCursor>,
    cursors_after: Vec<SelectionCursor>,
}

/// Trình soạn thảo mã nguồn / tài liệu lớn dựa trên **Rope $O(\log N)$** + **Multi-Cursor** + **Virtual Viewport**.
#[derive(Debug, Clone)]
pub struct CodeEditor {
    id: NodeId,
    rope: Rope,
    cursors: Vec<SelectionCursor>,
    platform: PlatformProfile,
    focused: bool,
    disabled: bool,
    readonly: bool,
    line_numbers: bool,
    soft_wrap: bool,
    line_height: f64,
    scroll: ScrollModel,
    undo_stack: Vec<EditTransaction>,
    redo_stack: Vec<EditTransaction>,
    max_history: usize,
    blink_timer: Option<TimerId>,
    blink_interval_ms: u64,
    caret_visible: bool,
    preedit: Option<String>,
}

impl CodeEditor {
    pub fn new(
        id: NodeId,
        initial: &str,
        platform: PlatformProfile,
        viewport: Size,
        line_height: f64,
    ) -> Self {
        let rope = Rope::from_text(initial);
        let lh = line_height.max(12.0);
        let content_h = (rope.line_count() as f64 * lh).max(viewport.height);
        let scroll = ScrollModel::new(
            id,
            viewport,
            Size {
                width: viewport.width,
                height: content_h,
            },
        );
        Self {
            id,
            rope,
            cursors: vec![SelectionCursor::caret(0)],
            platform,
            focused: false,
            disabled: false,
            readonly: false,
            line_numbers: true,
            soft_wrap: false,
            line_height: lh,
            scroll,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: 200,
            blink_timer: None,
            blink_interval_ms: 530,
            caret_visible: true,
            preedit: None,
        }
    }

    pub fn with_line_numbers(mut self, enabled: bool) -> Self {
        self.line_numbers = enabled;
        self
    }

    pub fn with_soft_wrap(mut self, enabled: bool) -> Self {
        self.soft_wrap = enabled;
        self
    }

    pub fn with_readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.blink_timer = Some(timer);
        self.blink_interval_ms = interval_ms.max(100);
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    pub fn line_count(&self) -> usize {
        self.rope.line_count()
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    pub fn line(&self, idx: usize) -> String {
        self.rope.line(idx)
    }

    pub fn text_full(&self) -> String {
        self.rope.to_string_full()
    }

    pub fn cursors(&self) -> &[SelectionCursor] {
        &self.cursors
    }

    pub fn primary_cursor(&self) -> SelectionCursor {
        self.cursors[0]
    }

    pub const fn has_line_numbers(&self) -> bool {
        self.line_numbers
    }

    pub const fn has_soft_wrap(&self) -> bool {
        self.soft_wrap
    }

    pub const fn line_height(&self) -> f64 {
        self.line_height
    }

    pub fn scroll_y(&self) -> f64 {
        self.scroll.offset_y()
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_caret_visible(&self) -> bool {
        self.focused && self.caret_visible
    }

    pub fn preedit(&self) -> Option<&str> {
        self.preedit.as_deref()
    }

    pub fn set_viewport(&mut self, viewport: Size) {
        let content_h = (self.rope.line_count() as f64 * self.line_height).max(viewport.height);
        let _ = self.scroll.set_sizes(
            viewport,
            Size {
                width: viewport.width,
                height: content_h,
            },
        );
    }

    fn sync_scroll_content_height(&mut self) {
        let vp = self.scroll.viewport();
        let content_h = (self.rope.line_count() as f64 * self.line_height).max(vp.height);
        let _ = self.scroll.set_sizes(
            vp,
            Size {
                width: vp.width,
                height: content_h,
            },
        );
    }

    /// Tính dải chỉ số dòng đang hiển thị trong khung nhìn — **$O(1)$** (kể cả 100.000+ dòng!).
    pub fn visible_line_range(&self, viewport_height: f64, overscan: usize) -> Range<usize> {
        virtual_visible_range(
            self.rope.line_count(),
            self.line_height,
            self.scroll.offset_y(),
            viewport_height,
            overscan,
        )
    }

    /// Trích xuất đúng các dòng đang hiển thị từ Rope — **$O(\log N + K)$** (không chạm 99.970 dòng ẩn!).
    pub fn visible_lines(&self, viewport_height: f64, overscan: usize) -> Vec<VisibleEditorLine> {
        let range = self.visible_line_range(viewport_height, overscan);
        if range.is_empty() {
            return Vec::new();
        }
        let texts = self.rope.lines_in_range(range.clone());
        let mut byte_cursor = self.rope.line_to_byte(range.start);
        let mut out = Vec::with_capacity(texts.len());
        for (i, text) in texts.into_iter().enumerate() {
            let line_index = range.start + i;
            let byte_start = byte_cursor;
            let byte_end = byte_start + text.len();
            byte_cursor = byte_end + 1; // +1 cho '\n'
            out.push(VisibleEditorLine {
                line_index,
                byte_start,
                byte_end,
                text,
            });
        }
        out
    }

    /// Cuộn dọc đến đúng dòng `line_idx`.
    pub fn scroll_to_line(&mut self, line_idx: usize) -> Vec<Effect> {
        let target_y = line_idx as f64 * self.line_height;
        self.scroll.scroll_to(0.0, target_y)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled && focused {
            return Vec::new();
        }
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            self.caret_visible = true;
            let mut eff = vec![Effect::SetFocus(self.id), Effect::RequestRedraw];
            if let Some(t) = self.blink_timer {
                eff.push(Effect::ScheduleTimer {
                    id: t,
                    delay_ms: self.blink_interval_ms,
                });
            }
            eff
        } else {
            self.caret_visible = false;
            self.preedit = None;
            let mut eff = vec![Effect::ClearFocus, Effect::RequestRedraw];
            if let Some(t) = self.blink_timer {
                eff.push(Effect::CancelTimer(t));
            }
            eff
        }
    }

    /// Đặt con trỏ chính duy nhất tại `byte_idx` (xóa các con trỏ phụ).
    pub fn set_primary_cursor(&mut self, byte_idx: usize, extend: bool) -> Vec<Effect> {
        let pos = self.rope.clamp_char_boundary(byte_idx);
        let anchor = if extend { self.cursors[0].anchor } else { pos };
        self.cursors.clear();
        self.cursors.push(SelectionCursor {
            anchor,
            head: pos,
            preferred_col: None,
        });
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    /// **Multi-Cursor**: thêm 1 con trỏ mới tại `byte_idx` (tự sắp xếp và gộp nếu trùng).
    pub fn add_cursor(&mut self, byte_idx: usize) -> Vec<Effect> {
        let pos = self.rope.clamp_char_boundary(byte_idx);
        self.cursors.push(SelectionCursor::caret(pos));
        self.normalize_cursors();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    /// **Multi-Cursor**: thêm con trỏ ngay trên dòng phía trên của con trỏ trên cùng (`Alt+Ctrl+Up`).
    pub fn add_cursor_above(&mut self) -> Vec<Effect> {
        let first = self.cursors[0];
        let line = self.rope.byte_to_line(first.head);
        if line == 0 {
            return Vec::new();
        }
        let col = self.column_byte_offset(line, first.head);
        let target = self.byte_for_line_and_col(line - 1, col);
        self.add_cursor(target)
    }

    /// **Multi-Cursor**: thêm con trỏ ngay trên dòng phía dưới của con trỏ dưới cùng (`Alt+Ctrl+Down`).
    pub fn add_cursor_below(&mut self) -> Vec<Effect> {
        let last = *self.cursors.last().unwrap_or(&self.cursors[0]);
        let line = self.rope.byte_to_line(last.head);
        if line + 1 >= self.rope.line_count() {
            return Vec::new();
        }
        let col = self.column_byte_offset(line, last.head);
        let target = self.byte_for_line_and_col(line + 1, col);
        self.add_cursor(target)
    }

    /// Thu gọn về duy nhất con trỏ đầu tiên (`Escape`).
    pub fn clear_extra_cursors(&mut self) -> Vec<Effect> {
        if self.cursors.len() <= 1 {
            return Vec::new();
        }
        self.cursors.truncate(1);
        vec![Effect::RequestRedraw]
    }

    /// Chèn `text` đồng thời tại **TẤT CẢ các con trỏ Multi-Cursor** trong 1 giao dịch Undo $O(\log N)$!
    pub fn insert_text(&mut self, text: &str) -> Vec<Effect> {
        if self.disabled || self.readonly || text.is_empty() {
            return Vec::new();
        }
        self.normalize_cursors();
        let cursors_before = self.cursors.clone();
        let mut patches = Vec::with_capacity(self.cursors.len());

        // Áp dụng từ cuối tài liệu lên đầu để các byte offset phía trước không bị xê dịch!
        let mut new_heads = vec![0usize; self.cursors.len()];
        for idx in (0..self.cursors.len()).rev() {
            let (s, e) = self.cursors[idx].range();
            let deleted = if s < e {
                self.rope.slice(s..e)
            } else {
                String::new()
            };
            self.rope.replace(s..e, text);
            patches.push(TextPatch {
                pos: s,
                deleted,
                inserted: text.to_string(),
            });
            let delta = text.len() as isize - (e - s) as isize;
            new_heads[idx] = s + text.len();
            // Dịch chuyển vị trí kết quả của các con trỏ nằm phía sau `idx`.
            for h in &mut new_heads[(idx + 1)..] {
                *h = (*h as isize + delta) as usize;
            }
        }

        self.cursors = new_heads.into_iter().map(SelectionCursor::caret).collect();
        self.normalize_cursors();
        self.record_transaction(EditTransaction {
            patches,
            cursors_before,
            cursors_after: self.cursors.clone(),
        });
        self.sync_scroll_content_height();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    /// Xóa lùi đồng thời tại **TẤT CẢ các con trỏ Multi-Cursor** (UAX #29 Grapheme-safe!).
    pub fn backspace(&mut self) -> Vec<Effect> {
        if self.disabled || self.readonly {
            return Vec::new();
        }
        self.normalize_cursors();
        let cursors_before = self.cursors.clone();
        let mut patches = Vec::new();
        let mut new_heads = vec![0usize; self.cursors.len()];

        for idx in (0..self.cursors.len()).rev() {
            let (mut s, e) = self.cursors[idx].range();
            if s == e {
                if s == 0 {
                    new_heads[idx] = 0;
                    continue;
                }
                let line_idx = self.rope.byte_to_line(s);
                let line_start = self.rope.line_to_byte(line_idx);
                if s == line_start {
                    s -= 1; // Xóa ký tự '\n' nối dòng trước
                } else {
                    let line_txt = self.rope.line(line_idx);
                    let rel = s - line_start;
                    s = line_start + prev_grapheme_boundary(&line_txt, rel);
                }
            }
            let deleted = self.rope.slice(s..e);
            self.rope.remove(s..e);
            patches.push(TextPatch {
                pos: s,
                deleted,
                inserted: String::new(),
            });
            let removed_len = e - s;
            new_heads[idx] = s;
            for h in &mut new_heads[(idx + 1)..] {
                *h = h.saturating_sub(removed_len);
            }
        }

        if patches.is_empty() {
            return Vec::new();
        }
        self.cursors = new_heads.into_iter().map(SelectionCursor::caret).collect();
        self.normalize_cursors();
        self.record_transaction(EditTransaction {
            patches,
            cursors_before,
            cursors_after: self.cursors.clone(),
        });
        self.sync_scroll_content_height();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    /// Xóa tới đồng thời tại **TẤT CẢ các con trỏ Multi-Cursor** (UAX #29 Grapheme-safe!).
    pub fn delete(&mut self) -> Vec<Effect> {
        if self.disabled || self.readonly {
            return Vec::new();
        }
        self.normalize_cursors();
        let cursors_before = self.cursors.clone();
        let mut patches = Vec::new();
        let mut new_heads = vec![0usize; self.cursors.len()];

        for idx in (0..self.cursors.len()).rev() {
            let (s, mut e) = self.cursors[idx].range();
            if s == e {
                if e >= self.rope.len_bytes() {
                    new_heads[idx] = s;
                    continue;
                }
                let line_idx = self.rope.byte_to_line(e);
                let range = self.rope.line_byte_range(line_idx);
                if e >= range.end {
                    e = (e + 1).min(self.rope.len_bytes()); // Xóa '\n'
                } else {
                    let line_txt = self.rope.line(line_idx);
                    let rel = e - range.start;
                    e = range.start + next_grapheme_boundary(&line_txt, rel);
                }
            }
            let deleted = self.rope.slice(s..e);
            self.rope.remove(s..e);
            patches.push(TextPatch {
                pos: s,
                deleted,
                inserted: String::new(),
            });
            let removed_len = e - s;
            new_heads[idx] = s;
            for h in &mut new_heads[(idx + 1)..] {
                *h = h.saturating_sub(removed_len);
            }
        }

        if patches.is_empty() {
            return Vec::new();
        }
        self.cursors = new_heads.into_iter().map(SelectionCursor::caret).collect();
        self.normalize_cursors();
        self.record_transaction(EditTransaction {
            patches,
            cursors_before,
            cursors_after: self.cursors.clone(),
        });
        self.sync_scroll_content_height();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    /// **Undo $O(\log N)$** — hoàn tác toàn bộ bản vá của giao dịch Multi-Cursor gần nhất.
    pub fn undo(&mut self) -> Vec<Effect> {
        let Some(tx) = self.undo_stack.pop() else {
            return Vec::new();
        };
        // Hoàn tác theo thứ tự ngược lại với lúc áp dụng.
        for patch in tx.patches.iter().rev() {
            let end = patch.pos + patch.inserted.len();
            self.rope.replace(patch.pos..end, &patch.deleted);
        }
        self.cursors = tx.cursors_before.clone();
        self.redo_stack.push(tx);
        self.sync_scroll_content_height();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    /// **Redo $O(\log N)$**.
    pub fn redo(&mut self) -> Vec<Effect> {
        let Some(tx) = self.redo_stack.pop() else {
            return Vec::new();
        };
        for patch in &tx.patches {
            let end = patch.pos + patch.deleted.len();
            self.rope.replace(patch.pos..end, &patch.inserted);
        }
        self.cursors = tx.cursors_after.clone();
        self.undo_stack.push(tx);
        self.sync_scroll_content_height();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    pub fn move_cursors_horizontal(&mut self, forward: bool, extend: bool) -> Vec<Effect> {
        let mut next = Vec::with_capacity(self.cursors.len());
        for c in &self.cursors {
            let target = if !extend && !c.is_empty() {
                let (s, e) = c.range();
                if forward { e } else { s }
            } else if forward {
                self.next_pos(c.head)
            } else {
                self.prev_pos(c.head)
            };
            next.push(SelectionCursor {
                anchor: if extend { c.anchor } else { target },
                head: target,
                preferred_col: None,
            });
        }
        self.cursors = next;
        self.normalize_cursors();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    pub fn move_cursors_vertical(&mut self, delta_lines: isize, extend: bool) -> Vec<Effect> {
        let total = self.rope.line_count();
        let mut next = Vec::with_capacity(self.cursors.len());
        for c in &self.cursors {
            let cur_line = self.rope.byte_to_line(c.head);
            let col = c
                .preferred_col
                .unwrap_or_else(|| self.column_byte_offset(cur_line, c.head));
            let target_line = if delta_lines < 0 {
                cur_line.saturating_sub(delta_lines.unsigned_abs())
            } else {
                (cur_line + delta_lines as usize).min(total - 1)
            };
            let target = self.byte_for_line_and_col(target_line, col);
            next.push(SelectionCursor {
                anchor: if extend { c.anchor } else { target },
                head: target,
                preferred_col: Some(col),
            });
        }
        self.cursors = next;
        self.normalize_cursors();
        let mut eff = vec![Effect::RequestRedraw];
        self.reset_blink(&mut eff);
        eff
    }

    pub fn handle_event(&mut self, event: &InputEvent, _now: Timestamp) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                self.set_focused(*target == Some(self.id))
            }
            InputEvent::PointerWheel {
                delta_x,
                delta_y,
                target,
            } if *target == Some(self.id) => self.scroll.scroll_by(-*delta_x, -*delta_y),
            InputEvent::TimerFired(id) if self.blink_timer == Some(*id) && self.focused => {
                self.caret_visible = !self.caret_visible;
                vec![
                    Effect::ScheduleTimer {
                        id: *id,
                        delay_ms: self.blink_interval_ms,
                    },
                    Effect::RequestRedraw,
                ]
            }
            InputEvent::ImePreedit { text } if self.focused && !self.readonly => {
                self.preedit = if text.is_empty() {
                    None
                } else {
                    Some(text.clone())
                };
                vec![Effect::RequestRedraw]
            }
            InputEvent::ImeCommit(text) if self.focused && !self.readonly => {
                self.preedit = None;
                self.insert_text(text)
            }
            InputEvent::ClipboardPaste(text) if self.focused && !self.readonly => {
                self.insert_text(text)
            }
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::SetText(next) if !self.readonly => {
                    self.rope = Rope::from_text(next);
                    self.cursors = vec![SelectionCursor::caret(self.rope.len_bytes())];
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.sync_scroll_content_height();
                    vec![Effect::RequestRedraw]
                }
                _ => Vec::new(),
            },
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => {
                let primary = match self.platform {
                    PlatformProfile::MacOs => modifiers.meta,
                    PlatformProfile::WindowsLinux => modifiers.ctrl,
                };
                if primary {
                    return match key {
                        Key::Character(c) if c.eq_ignore_ascii_case("z") && !self.readonly => {
                            if modifiers.shift {
                                self.redo()
                            } else {
                                self.undo()
                            }
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("y") && !self.readonly => {
                            self.redo()
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("a") => {
                            self.cursors = vec![SelectionCursor {
                                anchor: 0,
                                head: self.rope.len_bytes(),
                                preferred_col: None,
                            }];
                            vec![Effect::RequestRedraw]
                        }
                        Key::ArrowUp if modifiers.alt => self.add_cursor_above(),
                        Key::ArrowDown if modifiers.alt => self.add_cursor_below(),
                        _ => Vec::new(),
                    };
                }
                match key {
                    Key::Escape => self.clear_extra_cursors(),
                    Key::ArrowLeft => self.move_cursors_horizontal(false, modifiers.shift),
                    Key::ArrowRight => self.move_cursors_horizontal(true, modifiers.shift),
                    Key::ArrowUp => self.move_cursors_vertical(-1, modifiers.shift),
                    Key::ArrowDown => self.move_cursors_vertical(1, modifiers.shift),
                    Key::PageUp => self.move_cursors_vertical(-20, modifiers.shift),
                    Key::PageDown => self.move_cursors_vertical(20, modifiers.shift),
                    Key::Backspace if !self.readonly => self.backspace(),
                    Key::Delete if !self.readonly => self.delete(),
                    Key::Enter if !self.readonly => self.insert_text("\n"),
                    Key::Space if !self.readonly => self.insert_text(" "),
                    Key::Character(s) if !self.readonly => self.insert_text(s),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (vượt qua `audit_semantics_tree()` với 0 vi phạm).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut node = SemanticsNode::new(self.id, Role::MultilineTextInput, label)
            .with_bounds(bounds)
            .with_text_value(format!(
                "{} lines · {} cursor(s)",
                self.rope.line_count(),
                self.cursors.len()
            ));
        if self.disabled {
            node = node.with_disabled(true);
        }
        if self.readonly {
            node = node.with_read_only(true);
        }
        node
    }

    fn record_transaction(&mut self, tx: EditTransaction) {
        self.redo_stack.clear();
        self.undo_stack.push(tx);
        if self.undo_stack.len() > self.max_history {
            self.undo_stack.remove(0);
        }
    }

    fn reset_blink(&mut self, eff: &mut Vec<Effect>) {
        if self.focused {
            self.caret_visible = true;
            if let Some(t) = self.blink_timer {
                eff.push(Effect::ScheduleTimer {
                    id: t,
                    delay_ms: self.blink_interval_ms,
                });
            }
        }
    }

    /// Sắp xếp & gộp các con trỏ trùng hoặc giao nhau (chuẩn VS Code / Zed).
    fn normalize_cursors(&mut self) {
        if self.cursors.is_empty() {
            self.cursors.push(SelectionCursor::caret(0));
            return;
        }
        for c in &mut self.cursors {
            c.anchor = self.rope.clamp_char_boundary(c.anchor);
            c.head = self.rope.clamp_char_boundary(c.head);
        }
        self.cursors.sort_by_key(|c| c.range());
        let mut merged: Vec<SelectionCursor> = Vec::with_capacity(self.cursors.len());
        for c in self.cursors.drain(..) {
            if let Some(last) = merged.last_mut() {
                let (ls, le) = last.range();
                let (cs, ce) = c.range();
                if cs < le || (cs == le && (ls == le || cs == ce)) {
                    let ns = ls.min(cs);
                    let ne = le.max(ce);
                    last.anchor = ns;
                    last.head = ne;
                    continue;
                }
            }
            merged.push(c);
        }
        self.cursors = merged;
    }

    fn prev_pos(&self, byte_idx: usize) -> usize {
        if byte_idx == 0 {
            return 0;
        }
        let line_idx = self.rope.byte_to_line(byte_idx);
        let line_start = self.rope.line_to_byte(line_idx);
        if byte_idx == line_start {
            line_start - 1
        } else {
            let txt = self.rope.line(line_idx);
            line_start + prev_grapheme_boundary(&txt, byte_idx - line_start)
        }
    }

    fn next_pos(&self, byte_idx: usize) -> usize {
        if byte_idx >= self.rope.len_bytes() {
            return self.rope.len_bytes();
        }
        let line_idx = self.rope.byte_to_line(byte_idx);
        let range = self.rope.line_byte_range(line_idx);
        if byte_idx >= range.end {
            (byte_idx + 1).min(self.rope.len_bytes())
        } else {
            let txt = self.rope.line(line_idx);
            range.start + next_grapheme_boundary(&txt, byte_idx - range.start)
        }
    }

    fn column_byte_offset(&self, line_idx: usize, byte_idx: usize) -> usize {
        let start = self.rope.line_to_byte(line_idx);
        let txt = self.rope.line(line_idx);
        let rel = byte_idx.saturating_sub(start).min(txt.len());
        txt[..rel].chars().count()
    }

    fn byte_for_line_and_col(&self, line_idx: usize, char_col: usize) -> usize {
        let range = self.rope.line_byte_range(line_idx);
        let txt = self.rope.line(line_idx);
        let rel = txt
            .char_indices()
            .nth(char_col)
            .map_or(txt.len(), |(idx, _)| idx);
        range.start + rel
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{SemanticsTree, audit_semantics_tree};

    #[test]
    fn multi_cursor_typing_backspace_and_compact_undo_redo_on_100k_lines() {
        let mut big = String::with_capacity(4_000_000);
        for i in 0..100_000usize {
            if i > 0 {
                big.push('\n');
            }
            big.push_str(&format!("let v_{i:06} = {i};"));
        }

        let mut ed = CodeEditor::new(
            NodeId(900),
            &big,
            PlatformProfile::WindowsLinux,
            Size {
                width: 800.0,
                height: 400.0,
            },
            20.0,
        );
        assert_eq!(ed.line_count(), 100_000);

        // Đặt 3 con trỏ đồng thời ở dòng 0, 1, 2 sau "let " (byte offset 4 của mỗi dòng)
        let l0 = ed.rope().line_to_byte(0) + 4;
        let l1 = ed.rope().line_to_byte(1) + 4;
        let l2 = ed.rope().line_to_byte(2) + 4;
        ed.set_primary_cursor(l0, false);
        ed.add_cursor(l1);
        ed.add_cursor(l2);
        assert_eq!(ed.cursors().len(), 3);

        // Gõ "mut " đồng thời vào cả 3 dòng!
        ed.insert_text("mut ");
        assert_eq!(ed.line(0), "let mut v_000000 = 0;");
        assert_eq!(ed.line(1), "let mut v_000001 = 1;");
        assert_eq!(ed.line(2), "let mut v_000002 = 2;");

        // Undo 1 phát khôi phục đồng thời cả 3 dòng trong O(log N)!
        ed.undo();
        assert_eq!(ed.line(0), "let v_000000 = 0;");
        assert_eq!(ed.line(1), "let v_000001 = 1;");
        assert_eq!(ed.line(2), "let v_000002 = 2;");

        // Redo khôi phục lại cả 3 dòng!
        ed.redo();
        assert_eq!(ed.line(1), "let mut v_000001 = 1;");

        // Virtual Viewport O(1) ở dòng 50_000 chỉ lấy đúng số dòng hiển thị
        ed.scroll_to_line(50_000);
        let vis = ed.visible_lines(400.0, 2);
        assert!(vis.len() <= 26);
        assert!(vis.iter().any(|l| l.line_index == 50_000));

        // Kiểm tra RustSyntaxHighlighter & Auto-Semantics 0 vi phạm WAI-ARIA 1.2
        let mut hl = RustSyntaxHighlighter;
        let spans = hl.highlight_line(0, "pub fn main() { println!(\"hi\"); // ok }");
        assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::Macro));
        assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::StringLit));
        assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::Comment));

        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "IDE").with_children([NodeId(900)]));
        tree.push(ed.semantics_node("Main Code Editor", Rect::default()));
        assert!(audit_semantics_tree(&tree).is_empty());
    }
}
