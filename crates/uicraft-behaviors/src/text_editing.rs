//! Behavior `TextBuffer`: Chỉnh sửa văn bản chuẩn Desktop thuần logic (0 dependencies) — Wave 8 Pha 8.3:
//! - **UAX #29 Grapheme Cluster** đầy đủ (0 deps): dấu tiếng Việt NFD/NFC, Emoji ZWJ (`👨‍👩‍👧‍👦`),
//!   cờ quốc gia Regional Indicator (`🇻🇳`, `🇺🇸`), Skin Tone Modifiers, Variation Selectors, `CRLF`.
//! - **Điều hướng đa dòng giữ `preferred_column`**: `ArrowUp`/`ArrowDown`, `PageUp`/`PageDown`,
//!   `Home`/`End`, `Ctrl+Home`/`Ctrl+End`, nhảy/xóa từng từ, xóa tới đầu/cuối dòng.
//! - **Chọn bằng chuột (Pointer Selection)**: đặt con trỏ theo byte index, kéo bôi đen (`extend_selection_to`),
//!   double-click chọn từ (`select_word_at`), triple-click chọn dòng (`select_line_at`).
//! - **Auto-Scroll Caret (`ensure_caret_visible`)**: tính offset cuộn ngang & dọc tối thiểu giữ con trỏ trong khung nhìn.
//! - **IME composition (`preedit`/`commit`)**, Clipboard (`Copy`/`Cut`/`Paste`), và Undo/Redo (`History`).
//! - **`maxlength`/`minlength` theo [`LengthUnit`]**: `Graphemes` (mặc định), `CodePoints`, hoặc
//!   `CodeUnits` (UTF-16 — đúng HTML/Infra `length`); luôn cắt tại biên grapheme, không tách surrogate pair.
//!
//! Spec: Unicode UAX #29 (Grapheme Cluster Boundaries) + macOS Cocoa / Windows Desktop Text Editing

use crate::{Effect, History, NodeId, Point, Rect, Size, Timestamp};

/// Đơn vị đo độ dài văn bản cho `maxlength` / `minlength`.
///
/// HTML đo bằng `length` = **UTF-16 code unit** (Infra Standard §6), trong khi native UX thường đếm
/// theo grapheme cluster. UICraft vì vậy cho phép chọn đơn vị tường minh thay vì hardcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LengthUnit {
    /// Cụm grapheme theo UAX #29 — đơn vị người dùng nhìn thấy (mặc định).
    #[default]
    Graphemes,
    /// Unicode scalar value (`chars().count()`).
    CodePoints,
    /// UTF-16 code unit (`encode_utf16().count()`) — parity web với `maxlength` / JS `.length`.
    CodeUnits,
}

impl LengthUnit {
    /// Đo độ dài `text` theo đơn vị này.
    pub fn measure(self, text: &str) -> usize {
        match self {
            Self::Graphemes => grapheme_count(text),
            Self::CodePoints => text.chars().count(),
            Self::CodeUnits => text.encode_utf16().count(),
        }
    }

    /// Cắt `text` tại **biên grapheme** gần nhất sao cho độ dài ≤ `max` đơn vị.
    ///
    /// Không bao giờ tách cụm tiếng Việt NFD, emoji ZWJ hay surrogate pair. Nếu cụm đầu tiên đã
    /// vượt `max`, trả về chuỗi rỗng (thao tác chèn bị từ chối toàn bộ).
    pub fn truncate(self, text: &str, max: usize) -> &str {
        let mut used = 0usize;
        let mut idx = 0usize;
        while idx < text.len() {
            let next = next_grapheme_boundary(text, idx);
            let width = self.measure(&text[idx..next]);
            if used.saturating_add(width) > max {
                break;
            }
            used += width;
            idx = next;
        }
        &text[..idx]
    }
}

/// Đếm cụm grapheme (UAX #29) bằng chính `next_grapheme_boundary` của module này.
fn grapheme_count(text: &str) -> usize {
    let mut count = 0usize;
    let mut idx = 0usize;
    while idx < text.len() {
        idx = next_grapheme_boundary(text, idx);
        count += 1;
    }
    count
}

#[derive(Debug, Clone)]
pub struct TextBuffer {
    target: NodeId,
    text: String,
    /// Điểm neo vùng chọn (byte index, luôn nằm trên biên ký tự hợp lệ).
    anchor: usize,
    /// Vị trí con trỏ hiện tại (byte index).
    cursor: usize,
    /// Cột mong muốn (tính theo số grapheme cluster từ đầu dòng) giữ nguyên khi nhấn `ArrowUp`/`ArrowDown`.
    preferred_column: Option<usize>,
    /// Chuỗi đang gõ dở từ bộ gõ IME (Telex/VNI/CJK).
    preedit: Option<String>,
    multiline: bool,
    history: History<(String, usize)>,
    /// Giới hạn độ dài tối đa (HTML `maxlength`), đo theo [`Self::length_unit`].
    max_length: Option<usize>,
    /// Giới hạn độ dài tối thiểu (HTML `minlength`), đo theo [`Self::length_unit`].
    min_length: Option<usize>,
    /// Đơn vị đo độ dài đang dùng (mặc định [`LengthUnit::Graphemes`]).
    length_unit: LengthUnit,
    /// HTML `dirty value flag`: `true` khi người dùng đã sửa nội dung (không phải `set_text`).
    dirty: bool,
}

impl TextBuffer {
    pub fn new(target: NodeId, initial: impl Into<String>, multiline: bool) -> Self {
        let raw = initial.into();
        let text = filter_newlines_str(&raw, multiline);
        let len = text.len();
        Self {
            target,
            history: History::new((text.clone(), len), 100, 400),
            text,
            anchor: len,
            cursor: len,
            preferred_column: None,
            preedit: None,
            multiline,
            max_length: None,
            min_length: None,
            length_unit: LengthUnit::default(),
            dirty: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    pub fn preferred_column(&self) -> Option<usize> {
        self.preferred_column
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        if self.anchor == self.cursor {
            None
        } else if self.anchor < self.cursor {
            Some((self.anchor, self.cursor))
        } else {
            Some((self.cursor, self.anchor))
        }
    }

    pub fn selected_text(&self) -> &str {
        match self.selection_range() {
            Some((start, end)) => &self.text[start..end],
            None => "",
        }
    }

    pub fn preedit(&self) -> Option<&str> {
        self.preedit.as_deref()
    }

    pub fn is_composing(&self) -> bool {
        self.preedit.as_deref().is_some_and(|s| !s.is_empty())
    }

    /// Đơn vị đo độ dài đang dùng cho `max_length`/`min_length`.
    pub const fn length_unit(&self) -> LengthUnit {
        self.length_unit
    }

    pub const fn max_length(&self) -> Option<usize> {
        self.max_length
    }

    pub const fn min_length(&self) -> Option<usize> {
        self.min_length
    }

    /// Đặt giới hạn tối đa (HTML `maxlength`) theo [`Self::length_unit`].
    pub fn set_max_length(&mut self, max: Option<usize>) {
        self.max_length = max;
    }

    /// Đặt giới hạn tối thiểu (HTML `minlength`) theo [`Self::length_unit`].
    pub fn set_min_length(&mut self, min: Option<usize>) {
        self.min_length = min;
    }

    /// Đổi đơn vị đo (vd sang [`LengthUnit::CodeUnits`] để khớp `maxlength` của web).
    pub fn set_length_unit(&mut self, unit: LengthUnit) {
        self.length_unit = unit;
    }

    /// Builder: giới hạn tối đa theo [`Self::length_unit`].
    pub fn with_max_length(mut self, max: usize) -> Self {
        self.set_max_length(Some(max));
        self
    }

    /// Builder: giới hạn tối thiểu theo [`Self::length_unit`].
    pub fn with_min_length(mut self, min: usize) -> Self {
        self.set_min_length(Some(min));
        self
    }

    /// Builder: chọn đơn vị đo độ dài.
    pub fn with_length_unit(mut self, unit: LengthUnit) -> Self {
        self.set_length_unit(unit);
        self
    }

    /// Độ dài hiện tại theo [`Self::length_unit`].
    pub fn length(&self) -> usize {
        self.length_in(self.length_unit)
    }

    /// Độ dài hiện tại theo một đơn vị bất kỳ (không đổi cấu hình).
    pub fn length_in(&self, unit: LengthUnit) -> usize {
        unit.measure(&self.text)
    }

    /// `true` nếu người dùng đã sửa nội dung (HTML `dirty value flag`).
    pub const fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// HTML `tooLong`: chỉ báo khi text do **người dùng** sửa và vượt `max_length`.
    pub fn is_too_long(&self) -> bool {
        self.dirty && self.max_length.is_some_and(|max| self.length() > max)
    }

    /// HTML `tooShort`: chỉ báo khi text do **người dùng** sửa, không rỗng và dưới `min_length`.
    pub fn is_too_short(&self) -> bool {
        self.dirty
            && !self.text.is_empty()
            && self.min_length.is_some_and(|min| self.length() < min)
    }

    pub fn set_preedit(&mut self, text: String) -> Vec<Effect> {
        self.preedit = if text.is_empty() { None } else { Some(text) };
        vec![Effect::RequestRedraw]
    }

    pub fn commit_ime(&mut self, text: &str, now: Timestamp) -> Vec<Effect> {
        self.preedit = None;
        self.insert_text(text, now)
    }

    pub fn set_text(&mut self, next: String, now: Timestamp) -> Vec<Effect> {
        let filtered = self.filter_newlines(&next);
        if self.text == filtered {
            return Vec::new();
        }
        self.text = filtered;
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        self.preferred_column = None;
        self.preedit = None;
        // `set_text` là thay đổi do code/app, không phải người dùng -> reset dirty flag.
        self.dirty = false;
        self.history.push((self.text.clone(), self.cursor), now);
        self.emit_changed()
    }

    pub fn insert_text(&mut self, input: &str, now: Timestamp) -> Vec<Effect> {
        let filtered = self.filter_newlines(input);
        if filtered.is_empty() {
            return Vec::new();
        }
        // HTML `maxlength`: UA được phép chặn. Luôn cắt tại biên grapheme để không tách cụm
        // tiếng Việt NFD / emoji ZWJ / surrogate pair (không cấp phát thêm khi không có giới hạn).
        let allowed = self.allowed_insertion(&filtered);
        if allowed.is_empty() {
            return Vec::new();
        }
        self.delete_selection_inner();
        self.text.insert_str(self.cursor, allowed);
        self.cursor += allowed.len();
        self.anchor = self.cursor;
        self.preferred_column = None;
        self.preedit = None;
        self.commit_edit(now)
    }

    pub fn backspace(&mut self, by_word: bool, now: Timestamp) -> Vec<Effect> {
        self.preferred_column = None;
        if self.delete_selection_inner() {
            return self.commit_edit(now);
        }
        if self.cursor == 0 {
            return Vec::new();
        }
        let target = if by_word {
            prev_word_boundary(&self.text, self.cursor)
        } else {
            prev_grapheme_boundary(&self.text, self.cursor)
        };
        self.text.drain(target..self.cursor);
        self.cursor = target;
        self.anchor = target;
        self.commit_edit(now)
    }

    pub fn delete(&mut self, by_word: bool, now: Timestamp) -> Vec<Effect> {
        self.preferred_column = None;
        if self.delete_selection_inner() {
            return self.commit_edit(now);
        }
        if self.cursor >= self.text.len() {
            return Vec::new();
        }
        let target = if by_word {
            next_word_boundary(&self.text, self.cursor)
        } else {
            next_grapheme_boundary(&self.text, self.cursor)
        };
        self.text.drain(self.cursor..target);
        self.anchor = self.cursor;
        self.commit_edit(now)
    }

    /// Xóa từ con trỏ về đầu dòng hiện tại (`Cmd+Backspace` trên macOS).
    pub fn delete_to_line_start(&mut self, now: Timestamp) -> Vec<Effect> {
        self.preferred_column = None;
        if self.delete_selection_inner() {
            return self.commit_edit(now);
        }
        let line_start = line_start_of(&self.text, self.cursor);
        let target = if line_start == self.cursor && self.cursor > 0 {
            // Đang ở đầu dòng -> xóa ký tự '\n' ngay trước đó để gộp dòng.
            prev_grapheme_boundary(&self.text, self.cursor)
        } else {
            line_start
        };
        if target == self.cursor {
            return Vec::new();
        }
        self.text.drain(target..self.cursor);
        self.cursor = target;
        self.anchor = target;
        self.commit_edit(now)
    }

    /// Xóa từ con trỏ tới cuối dòng hiện tại (`Cmd+Delete` / `Ctrl+K`).
    pub fn delete_to_line_end(&mut self, now: Timestamp) -> Vec<Effect> {
        self.preferred_column = None;
        if self.delete_selection_inner() {
            return self.commit_edit(now);
        }
        let line_end = line_end_of(&self.text, self.cursor);
        let target = if line_end == self.cursor && self.cursor < self.text.len() {
            next_grapheme_boundary(&self.text, self.cursor)
        } else {
            line_end
        };
        if target == self.cursor {
            return Vec::new();
        }
        self.text.drain(self.cursor..target);
        self.anchor = self.cursor;
        self.commit_edit(now)
    }

    /// Đặt con trỏ (hoặc mở rộng vùng chọn nếu `extend == true`) tới chỉ số byte từ hit-test chuột.
    pub fn set_cursor_at(&mut self, byte_idx: usize, extend: bool) -> Vec<Effect> {
        let clamped = clamp_char_boundary(&self.text, byte_idx);
        self.preferred_column = None;
        self.set_cursor(clamped, extend)
    }

    /// Kéo chuột mở rộng vùng chọn tới `byte_idx` (giữ nguyên `anchor`).
    pub fn extend_selection_to(&mut self, byte_idx: usize) -> Vec<Effect> {
        self.set_cursor_at(byte_idx, true)
    }

    /// Đặt vùng chọn trực tiếp `(anchor, cursor)` (hữu ích cho drag theo từ / theo dòng).
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) -> Vec<Effect> {
        let a = clamp_char_boundary(&self.text, anchor);
        let c = clamp_char_boundary(&self.text, cursor);
        self.preferred_column = None;
        if self.anchor == a && self.cursor == c {
            return Vec::new();
        }
        self.anchor = a;
        self.cursor = c;
        vec![Effect::RequestRedraw]
    }

    /// Tính dải byte `(start, end)` của từ chứa `byte_idx` (dùng cho double-click chọn từ).
    pub fn word_range_at(&self, byte_idx: usize) -> (usize, usize) {
        word_range_in(&self.text, clamp_char_boundary(&self.text, byte_idx))
    }

    /// Tính dải byte `(start, end)` của dòng logic chứa `byte_idx` (dùng cho triple-click chọn dòng).
    pub fn line_range_at(&self, byte_idx: usize) -> (usize, usize) {
        let idx = clamp_char_boundary(&self.text, byte_idx);
        let start = line_start_of(&self.text, idx);
        let mut end = line_end_of(&self.text, idx);
        if end < self.text.len() && self.text.as_bytes()[end] == b'\n' {
            end += 1;
        }
        (start, end)
    }

    /// Double-click chọn trọn từ quanh `byte_idx`.
    pub fn select_word_at(&mut self, byte_idx: usize) -> Vec<Effect> {
        let (start, end) = self.word_range_at(byte_idx);
        self.set_selection(start, end)
    }

    /// Triple-click chọn trọn dòng chứa `byte_idx`.
    pub fn select_line_at(&mut self, byte_idx: usize) -> Vec<Effect> {
        let (start, end) = self.line_range_at(byte_idx);
        self.set_selection(start, end)
    }

    pub fn move_left(&mut self, extend: bool, by_word: bool) -> Vec<Effect> {
        self.preferred_column = None;
        if !extend && let Some((start, _)) = self.selection_range() {
            self.cursor = start;
            self.anchor = start;
            return vec![Effect::RequestRedraw];
        }
        let next = if by_word {
            prev_word_boundary(&self.text, self.cursor)
        } else {
            prev_grapheme_boundary(&self.text, self.cursor)
        };
        self.set_cursor(next, extend)
    }

    pub fn move_right(&mut self, extend: bool, by_word: bool) -> Vec<Effect> {
        self.preferred_column = None;
        if !extend && let Some((_, end)) = self.selection_range() {
            self.cursor = end;
            self.anchor = end;
            return vec![Effect::RequestRedraw];
        }
        let next = if by_word {
            next_word_boundary(&self.text, self.cursor)
        } else {
            next_grapheme_boundary(&self.text, self.cursor)
        };
        self.set_cursor(next, extend)
    }

    /// Di chuyển lên 1 dòng logic, bảo toàn `preferred_column` theo số grapheme cluster!
    pub fn move_up(&mut self, extend: bool) -> Vec<Effect> {
        if !self.multiline {
            return self.move_home(extend);
        }
        self.move_vertical(-1, extend)
    }

    /// Di chuyển xuống 1 dòng logic, bảo toàn `preferred_column` theo số grapheme cluster!
    pub fn move_down(&mut self, extend: bool) -> Vec<Effect> {
        if !self.multiline {
            return self.move_end(extend);
        }
        self.move_vertical(1, extend)
    }

    /// Nhảy lên `page_lines` dòng (giữ `preferred_column`).
    pub fn move_page_up(&mut self, page_lines: usize, extend: bool) -> Vec<Effect> {
        if !self.multiline {
            return self.move_home(extend);
        }
        self.move_vertical(-(page_lines.max(1) as isize), extend)
    }

    /// Nhảy xuống `page_lines` dòng (giữ `preferred_column`).
    pub fn move_page_down(&mut self, page_lines: usize, extend: bool) -> Vec<Effect> {
        if !self.multiline {
            return self.move_end(extend);
        }
        self.move_vertical(page_lines.max(1) as isize, extend)
    }

    fn move_vertical(&mut self, delta_lines: isize, extend: bool) -> Vec<Effect> {
        let cur_line_start = line_start_of(&self.text, self.cursor);
        let col = *self
            .preferred_column
            .get_or_insert_with(|| count_graphemes(&self.text[cur_line_start..self.cursor]));

        // Liệt kê dải `(start, end)` của toàn bộ dòng logic.
        let mut lines: Vec<(usize, usize)> = Vec::new();
        let mut s = 0usize;
        for (i, b) in self.text.bytes().enumerate() {
            if b == b'\n' {
                lines.push((s, i));
                s = i + 1;
            }
        }
        lines.push((s, self.text.len()));

        let cur_idx = lines
            .iter()
            .position(|&(ls, _)| ls == cur_line_start)
            .unwrap_or(0);

        let target_idx = if delta_lines < 0 {
            let step = delta_lines.unsigned_abs();
            if cur_idx == 0 {
                // Đã ở dòng đầu tiên -> về byte 0.
                return self.set_cursor(0, extend);
            }
            cur_idx.saturating_sub(step)
        } else {
            let step = delta_lines as usize;
            if cur_idx + 1 >= lines.len() {
                // Đã ở dòng cuối -> về cuối văn bản.
                return self.set_cursor(self.text.len(), extend);
            }
            (cur_idx + step).min(lines.len() - 1)
        };

        let (ls, le) = lines[target_idx];
        let target_byte = ls + byte_offset_for_grapheme_col(&self.text[ls..le], col);
        self.set_cursor(target_byte, extend)
    }

    pub fn move_home(&mut self, extend: bool) -> Vec<Effect> {
        self.preferred_column = None;
        let target = if self.multiline {
            line_start_of(&self.text, self.cursor)
        } else {
            0
        };
        self.set_cursor(target, extend)
    }

    pub fn move_end(&mut self, extend: bool) -> Vec<Effect> {
        self.preferred_column = None;
        let target = if self.multiline {
            line_end_of(&self.text, self.cursor)
        } else {
            self.text.len()
        };
        self.set_cursor(target, extend)
    }

    /// Nhảy tới đầu toàn bộ văn bản (`Ctrl+Home` / `Cmd+Up`).
    pub fn move_document_start(&mut self, extend: bool) -> Vec<Effect> {
        self.preferred_column = None;
        self.set_cursor(0, extend)
    }

    /// Nhảy tới cuối toàn bộ văn bản (`Ctrl+End` / `Cmd+Down`).
    pub fn move_document_end(&mut self, extend: bool) -> Vec<Effect> {
        self.preferred_column = None;
        self.set_cursor(self.text.len(), extend)
    }

    pub fn select_all(&mut self) -> Vec<Effect> {
        self.preferred_column = None;
        self.anchor = 0;
        self.cursor = self.text.len();
        vec![Effect::RequestRedraw]
    }

    pub fn copy(&self) -> Vec<Effect> {
        let sel = self.selected_text();
        if sel.is_empty() {
            Vec::new()
        } else {
            vec![Effect::CopyToClipboard(sel.to_string())]
        }
    }

    pub fn cut(&mut self, now: Timestamp) -> Vec<Effect> {
        let sel = self.selected_text().to_string();
        if sel.is_empty() {
            return Vec::new();
        }
        self.preferred_column = None;
        self.delete_selection_inner();
        self.dirty = true;
        self.history.push((self.text.clone(), self.cursor), now);
        let mut effects = vec![Effect::CopyToClipboard(sel)];
        effects.extend(self.emit_changed());
        effects
    }

    pub fn undo(&mut self) -> Vec<Effect> {
        if let Some((text, cursor)) = self.history.undo().cloned() {
            self.text = text;
            self.cursor = clamp_char_boundary(&self.text, cursor);
            self.anchor = self.cursor;
            self.preferred_column = None;
            self.preedit = None;
            self.dirty = true;
            self.emit_changed()
        } else {
            Vec::new()
        }
    }

    pub fn redo(&mut self) -> Vec<Effect> {
        if let Some((text, cursor)) = self.history.redo().cloned() {
            self.text = text;
            self.cursor = clamp_char_boundary(&self.text, cursor);
            self.anchor = self.cursor;
            self.preferred_column = None;
            self.preedit = None;
            self.dirty = true;
            self.emit_changed()
        } else {
            Vec::new()
        }
    }

    fn set_cursor(&mut self, pos: usize, extend: bool) -> Vec<Effect> {
        let changed = self.cursor != pos || (!extend && self.anchor != pos);
        self.cursor = pos;
        if !extend {
            self.anchor = pos;
        }
        if changed {
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    fn delete_selection_inner(&mut self) -> bool {
        if let Some((start, end)) = self.selection_range() {
            self.text.drain(start..end);
            self.cursor = start;
            self.anchor = start;
            true
        } else {
            false
        }
    }

    fn filter_newlines(&self, input: &str) -> String {
        filter_newlines_str(input, self.multiline)
    }

    /// Phần văn bản tối đa được phép chèn thêm để tổng độ dài không vượt `max_length`.
    ///
    /// Khấu trừ vùng đang chọn vì [`Self::insert_text`] sẽ xoá nó trước khi chèn.
    fn allowed_insertion<'a>(&self, input: &'a str) -> &'a str {
        let Some(max) = self.max_length else {
            return input;
        };
        let selected = self.selection_range().map_or(0, |(start, end)| {
            self.length_unit.measure(&self.text[start..end])
        });
        let remaining = max.saturating_sub(self.length().saturating_sub(selected));
        self.length_unit.truncate(input, remaining)
    }

    /// Ghi nhận một thao tác sửa của người dùng: bật dirty flag, lưu history, phát effect.
    fn commit_edit(&mut self, now: Timestamp) -> Vec<Effect> {
        self.dirty = true;
        self.history.push((self.text.clone(), self.cursor), now);
        self.emit_changed()
    }

    fn emit_changed(&self) -> Vec<Effect> {
        vec![
            Effect::TextChanged {
                target: self.target,
                text: self.text.clone(),
            },
            Effect::RequestRedraw,
        ]
    }
}

/// **Auto-Scroll Caret**: tính offset cuộn mới `(x, y)` tối thiểu để `caret` (tọa độ tương đối theo
/// nội dung văn bản) luôn nằm gọn bên trong `viewport_size` với khoảng đệm `padding`.
pub fn ensure_caret_visible(
    caret: Rect,
    viewport_size: Size,
    scroll_offset: Point,
    padding: f64,
) -> Point {
    let pad_x = padding.min((viewport_size.width * 0.25).max(0.0));
    let pad_y = padding.min((viewport_size.height * 0.25).max(0.0));

    let mut sx = scroll_offset.x.max(0.0);
    let mut sy = scroll_offset.y.max(0.0);

    if viewport_size.width > 0.0 {
        let caret_left = caret.x;
        let caret_right = caret.x + caret.width.max(1.0);
        if caret_left < sx + pad_x {
            sx = (caret_left - pad_x).max(0.0);
        } else if caret_right > sx + viewport_size.width - pad_x {
            sx = (caret_right - viewport_size.width + pad_x).max(0.0);
        }
    }

    if viewport_size.height > 0.0 {
        let caret_top = caret.y;
        let caret_bottom = caret.y + caret.height.max(1.0);
        if caret_top < sy + pad_y {
            sy = (caret_top - pad_y).max(0.0);
        } else if caret_bottom > sy + viewport_size.height - pad_y {
            sy = (caret_bottom - viewport_size.height + pad_y).max(0.0);
        }
    }

    Point { x: sx, y: sy }
}

fn filter_newlines_str(input: &str, multiline: bool) -> String {
    if multiline {
        input.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        input.chars().filter(|&c| c != '\n' && c != '\r').collect()
    }
}

#[inline]
pub(crate) fn clamp_char_boundary(text: &str, idx: usize) -> usize {
    let mut pos = idx.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

#[inline]
fn line_start_of(text: &str, byte_idx: usize) -> usize {
    text[..byte_idx].rfind('\n').map_or(0, |p| p + 1)
}

#[inline]
fn line_end_of(text: &str, byte_idx: usize) -> usize {
    text[byte_idx..]
        .find('\n')
        .map_or(text.len(), |off| byte_idx + off)
}

// ============================================================================
// UAX #29 Extended Grapheme Cluster Boundary Engine (0 dependencies!)
// ============================================================================

/// Kiểm tra ký tự thuộc nhóm `Extend` / `SpacingMark` / Skin Tone Modifier / Variation Selector.
#[inline]
fn is_grapheme_extend(c: char) -> bool {
    let u = c as u32;
    matches!(
        u,
        // Combining Diacritical Marks (tiếng Việt NFD, Latin mở rộng, Hy Lạp, ...)
        0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x0591..=0x05BD
        | 0x05BF
        | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5
        | 0x05C7
        | 0x0610..=0x061A
        | 0x064B..=0x065F
        | 0x0670
        | 0x0E31
        | 0x0E34..=0x0E3A
        | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0xFE00..=0xFE0F // Variation Selectors
        | 0xFE20..=0xFE2F
        | 0x1F3FB..=0x1F3FF // Emoji Fitzpatrick Skin Tone Modifiers
        | 0xE0020..=0xE007F // Emoji Tag sequences (cờ khu vực)
        | 0xE0100..=0xE01EF // Variation Selectors Supplement
    )
}

/// Kiểm tra ký tự thuộc nhóm `Regional_Indicator` (`U+1F1E6..=U+1F1FF`, cặp tạo cờ quốc gia `🇻🇳`).
#[inline]
fn is_regional_indicator(c: char) -> bool {
    matches!(c as u32, 0x1F1E6..=0x1F1FF)
}

#[inline]
fn is_zwj(c: char) -> bool {
    c == '\u{200D}'
}

/// Tìm biên cụm grapheme cluster (UAX #29) đứng ngay trước `byte_idx`.
pub fn prev_grapheme_boundary(text: &str, byte_idx: usize) -> usize {
    let end = clamp_char_boundary(text, byte_idx);
    if end == 0 {
        return 0;
    }

    let chars: Vec<(usize, char)> = text[..end].char_indices().collect();
    let mut i = chars.len() - 1;

    // Quy tắc GB3: không tách giữa `\r` và `\n`.
    if chars[i].1 == '\n' && i > 0 && chars[i - 1].1 == '\r' {
        return chars[i - 1].0;
    }

    // Quy tắc GB12/GB13: cặp cờ Regional Indicator (`🇻🇳` = 2 RI).
    if is_regional_indicator(chars[i].1) {
        let mut ri_count = 1usize;
        let mut j = i;
        while j > 0 && is_regional_indicator(chars[j - 1].1) {
            j -= 1;
            ri_count += 1;
        }
        // Nếu tổng số RI tính đến cuối là chẵn -> 2 RI cuối tạo thành 1 lá cờ!
        if ri_count.is_multiple_of(2) && i > 0 {
            return chars[i - 1].0;
        }
        return chars[i].0;
    }

    // Quy tắc GB9 / GB9a / GB11: lùi qua các Extend, Variation Selector, Skin Tone và chuỗi Emoji ZWJ!
    loop {
        while i > 0 && (is_grapheme_extend(chars[i].1) || is_zwj(chars[i].1)) {
            i -= 1;
        }
        // Nếu trước ký tự cơ sở hiện tại là ZWJ (`\u{200D}`) -> tiếp tục gom thành phần trước ZWJ!
        if i >= 2 && is_zwj(chars[i - 1].1) {
            i -= 2;
            continue;
        }
        break;
    }

    chars[i].0
}

/// Tìm biên cụm grapheme cluster (UAX #29) đứng ngay sau `byte_idx`.
pub fn next_grapheme_boundary(text: &str, byte_idx: usize) -> usize {
    let start = clamp_char_boundary(text, byte_idx);
    if start >= text.len() {
        return text.len();
    }

    let mut iter = text[start..].char_indices().peekable();
    let Some((_, first)) = iter.next() else {
        return text.len();
    };
    let mut end = start + first.len_utf8();

    // Quy tắc GB3: `\r\n` là 1 cụm duy nhất.
    if first == '\r'
        && let Some(&(_, '\n')) = iter.peek()
    {
        return end + 1;
    }

    // Quy tắc GB12/GB13: nếu `first` là Regional Indicator, đếm số RI liên tiếp ngay trước `start`.
    if is_regional_indicator(first) {
        let prev_ris = text[..start]
            .chars()
            .rev()
            .take_while(|&c| is_regional_indicator(c))
            .count();
        if prev_ris.is_multiple_of(2)
            && let Some(&(_, next_ch)) = iter.peek()
            && is_regional_indicator(next_ch)
        {
            end += next_ch.len_utf8();
        }
        return end;
    }

    // Quy tắc GB9 / GB11: ăn toàn bộ Extend / Skin Tone / Variation Selector và chuỗi Emoji ZWJ!
    loop {
        while let Some(&(_, ch)) = iter.peek() {
            if is_grapheme_extend(ch) {
                end += ch.len_utf8();
                iter.next();
            } else {
                break;
            }
        }
        if let Some(&(_, ch)) = iter.peek()
            && is_zwj(ch)
        {
            end += ch.len_utf8();
            iter.next();
            if let Some((_, joined)) = iter.next() {
                end += joined.len_utf8();
                continue;
            }
        }
        break;
    }

    end
}

fn count_graphemes(s: &str) -> usize {
    let mut count = 0usize;
    let mut pos = 0usize;
    while pos < s.len() {
        pos = next_grapheme_boundary(s, pos);
        count += 1;
    }
    count
}

fn byte_offset_for_grapheme_col(line: &str, col: usize) -> usize {
    let mut pos = 0usize;
    for _ in 0..col {
        if pos >= line.len() {
            break;
        }
        pos = next_grapheme_boundary(line, pos);
    }
    pos
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Word,
    Whitespace,
    Punct,
}

fn classify_char(c: char) -> CharClass {
    if c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else if c.is_whitespace() {
        CharClass::Whitespace
    } else {
        CharClass::Punct
    }
}

fn word_range_in(text: &str, byte_idx: usize) -> (usize, usize) {
    if text.is_empty() {
        return (0, 0);
    }
    // Tìm ký tự làm chuẩn tại `byte_idx` (hoặc ngay trước `byte_idx` nếu bấm ở cuối dòng/cuối từ).
    let probe_idx = if byte_idx < text.len() && !text[byte_idx..].starts_with('\n') {
        byte_idx
    } else if byte_idx > 0 {
        prev_grapheme_boundary(text, byte_idx)
    } else {
        0
    };
    let Some(probe_ch) = text[probe_idx..].chars().next() else {
        return (byte_idx, byte_idx);
    };
    if probe_ch == '\n' {
        return (probe_idx, probe_idx);
    }
    let class = classify_char(probe_ch);

    let mut start = probe_idx;
    while start > 0 {
        let prev = prev_grapheme_boundary(text, start);
        if let Some(ch) = text[prev..start].chars().next()
            && ch != '\n'
            && classify_char(ch) == class
        {
            start = prev;
        } else {
            break;
        }
    }

    let mut end = next_grapheme_boundary(text, probe_idx);
    while end < text.len() {
        if let Some(ch) = text[end..].chars().next()
            && ch != '\n'
            && classify_char(ch) == class
        {
            end = next_grapheme_boundary(text, end);
        } else {
            break;
        }
    }

    (start, end)
}

fn prev_word_boundary(text: &str, byte_idx: usize) -> usize {
    let mut pos = byte_idx;
    let slice = &text[..pos];
    let mut chars = slice.char_indices().rev().peekable();
    while let Some(&(_, ch)) = chars.peek() {
        if ch.is_whitespace() {
            pos = chars.next().unwrap().0;
        } else {
            break;
        }
    }
    while let Some(&(_, ch)) = chars.peek() {
        if !ch.is_whitespace() {
            pos = chars.next().unwrap().0;
        } else {
            break;
        }
    }
    pos
}

fn next_word_boundary(text: &str, byte_idx: usize) -> usize {
    let mut pos = byte_idx;
    let slice = &text[pos..];
    let mut chars = slice.char_indices().peekable();
    while let Some(&(rel, ch)) = chars.peek() {
        if ch.is_whitespace() {
            pos = byte_idx + rel + ch.len_utf8();
            chars.next();
        } else {
            break;
        }
    }
    while let Some(&(rel, ch)) = chars.peek() {
        if !ch.is_whitespace() {
            pos = byte_idx + rel + ch.len_utf8();
            chars.next();
        } else {
            break;
        }
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_vietnamese_unicode_selection_cut_undo_and_ime() {
        let mut buf = TextBuffer::new(NodeId(1), "Xin chào", false);

        buf.move_left(true, true);
        assert_eq!(buf.selected_text(), "chào");

        let cut_e = buf.cut(Timestamp(100));
        assert!(cut_e.contains(&Effect::CopyToClipboard("chào".into())));
        assert_eq!(buf.text(), "Xin ");

        buf.set_preedit("Vieejt".into());
        assert!(buf.is_composing());
        buf.commit_ime("Việt Nam", Timestamp(600));
        assert!(!buf.is_composing());
        assert_eq!(buf.text(), "Xin Việt Nam");

        buf.undo();
        assert_eq!(buf.text(), "Xin ");
        buf.undo();
        assert_eq!(buf.text(), "Xin chào");
        buf.redo();
        assert_eq!(buf.text(), "Xin ");
    }

    #[test]
    fn uax29_grapheme_clusters_handle_nfd_zwj_family_and_country_flags() {
        // 1. NFD tiếng Việt: "e\u{0301}" = 1 grapheme cluster
        let mut buf = TextBuffer::new(NodeId(1), "ae\u{0301}b", false);
        buf.move_left(false, false);
        buf.backspace(false, Timestamp(10));
        assert_eq!(buf.text(), "ab");

        // 2. Emoji ZWJ gia đình (👨‍👩‍👧‍👦 = 7 code points, 25 bytes) = 1 grapheme cluster duy nhất!
        let family = "A👨‍👩‍👧‍👦B";
        let mut zbuf = TextBuffer::new(NodeId(2), family, false);
        zbuf.move_left(false, false); // trước 'B'
        zbuf.backspace(false, Timestamp(20)); // 1 lần Backspace xóa trọn 👨‍👩‍👧‍👦!
        assert_eq!(zbuf.text(), "AB");

        // 3. Cờ quốc gia Regional Indicators (🇻🇳🇺🇸 = 2 cụm cờ, mỗi cụm 2 RI)
        let flags = "🇻🇳🇺🇸";
        assert_eq!(next_grapheme_boundary(flags, 0), "🇻🇳".len());
        assert_eq!(next_grapheme_boundary(flags, "🇻🇳".len()), flags.len());
        assert_eq!(prev_grapheme_boundary(flags, flags.len()), "🇻🇳".len());
        assert_eq!(prev_grapheme_boundary(flags, "🇻🇳".len()), 0);
    }

    #[test]
    fn multiline_vertical_navigation_preserves_preferred_column_and_line_deletions() {
        let mut buf = TextBuffer::new(NodeId(3), "abcdefgh\nxy\n0123456789", true);
        // Đưa caret lên dòng 0 cột 6 ('g')
        buf.set_cursor_at(6, false);
        assert_eq!(buf.cursor(), 6);

        // Xuống dòng 1 ("xy", dài 2) -> tạm kẹp ở cuối dòng 1 (cột 2), nhưng vẫn giữ preferred_column = 6!
        buf.move_down(false);
        assert_eq!(buf.cursor(), "abcdefgh\nxy".len());
        assert_eq!(buf.preferred_column(), Some(6));

        // Xuống tiếp dòng 2 ("0123456789") -> tự phục hồi đúng cột 6 ('6') như VS Code / Zed!
        buf.move_down(false);
        assert_eq!(buf.cursor(), "abcdefgh\nxy\n012345".len());

        // Lên lại dòng 0 -> về đúng cột 6!
        buf.move_up(false);
        buf.move_up(false);
        assert_eq!(buf.cursor(), 6);

        // delete_to_line_start xóa "abcdef", giữ lại "gh"
        buf.delete_to_line_start(Timestamp(100));
        assert_eq!(buf.text(), "gh\nxy\n0123456789");

        // delete_to_line_end xóa "gh"
        buf.delete_to_line_end(Timestamp(200));
        assert_eq!(buf.text(), "\nxy\n0123456789");
    }

    #[test]
    fn word_and_line_selection_and_ensure_caret_visible() {
        let mut buf = TextBuffer::new(NodeId(4), "hello_world rust\nsecond line", true);
        buf.select_word_at(3);
        assert_eq!(buf.selected_text(), "hello_world");

        buf.select_line_at(2);
        assert_eq!(buf.selected_text(), "hello_world rust\n");

        // Auto-scroll caret khi gõ vượt mép phải & dưới
        let vp = Size {
            width: 200.0,
            height: 80.0,
        };
        let scrolled = ensure_caret_visible(
            Rect {
                x: 260.0,
                y: 110.0,
                width: 2.0,
                height: 20.0,
            },
            vp,
            Point { x: 0.0, y: 0.0 },
            8.0,
        );
        assert!(scrolled.x >= 68.0);
        assert!(scrolled.y >= 56.0);

        // Kéo ngược lên trên trái -> cuộn lùi về 0
        let back = ensure_caret_visible(
            Rect {
                x: 2.0,
                y: 4.0,
                width: 2.0,
                height: 20.0,
            },
            vp,
            scrolled,
            8.0,
        );
        assert_eq!(back, Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn length_unit_matches_html_infra_code_units() {
        // Số đo kiểm chứng trong docs/specs-textarea.md §2.1.
        let nfc = "\u{1ec7}";
        let nfd = "e\u{323}\u{302}";
        assert_eq!(LengthUnit::Graphemes.measure(nfc), 1);
        assert_eq!(LengthUnit::Graphemes.measure(nfd), 1);
        assert_eq!(LengthUnit::CodePoints.measure(nfc), 1);
        assert_eq!(LengthUnit::CodePoints.measure(nfd), 3);
        assert_eq!(LengthUnit::CodeUnits.measure(nfc), 1);
        assert_eq!(LengthUnit::CodeUnits.measure(nfd), 3);
        assert_eq!(LengthUnit::CodeUnits.measure("\n"), 1);
        assert_eq!(LengthUnit::CodeUnits.measure("Vi\u{1ec7}t Nam"), 8);
        assert_eq!(LengthUnit::CodeUnits.measure("Vie\u{323}\u{302}t Nam"), 10);
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        assert_eq!(LengthUnit::CodeUnits.measure(family), 11);
        assert_eq!(LengthUnit::CodePoints.measure(family), 7);
        assert_eq!(LengthUnit::Graphemes.measure(family), 1);
        assert_eq!(LengthUnit::CodeUnits.measure("\u{1f1fb}\u{1f1f3}"), 4);
        assert_eq!(LengthUnit::CodeUnits.measure("\u{1d11e}"), 2);
        assert_eq!(LengthUnit::CodePoints.measure("\u{1d11e}"), 1);
    }

    #[test]
    fn length_unit_truncates_on_grapheme_boundaries_only() {
        // U+1F3B5 = 2 UTF-16 code unit.
        assert_eq!(LengthUnit::CodeUnits.truncate("ab\u{1f3b5}c", 3), "ab");
        assert_eq!(
            LengthUnit::CodeUnits.truncate("ab\u{1f3b5}c", 4),
            "ab\u{1f3b5}"
        );
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        assert_eq!(
            LengthUnit::Graphemes.truncate(&format!("{family}x"), 1),
            family
        );
        // Cụm NFD nặng 3 code unit nhưng là 1 grapheme -> không bao giờ cắt giữa cụm.
        assert_eq!(LengthUnit::CodeUnits.truncate("e\u{323}\u{302}", 2), "");
        assert_eq!(
            LengthUnit::CodeUnits.truncate("e\u{323}\u{302}", 3),
            "e\u{323}\u{302}"
        );
    }

    #[test]
    fn max_length_clamps_user_insertions_but_not_set_text() {
        let mut buffer = TextBuffer::new(NodeId(7), "", true).with_max_length(3);
        buffer.insert_text("abcdef", Timestamp(1));
        assert_eq!(buffer.text(), "abc");
        assert_eq!(buffer.length(), 3);
        assert!(buffer.is_dirty());
        assert!(!buffer.is_too_long());
        assert!(buffer.insert_text("x", Timestamp(2)).is_empty());

        // Vùng chọn giải phóng đúng số đơn vị cần thiết.
        let mut buffer = TextBuffer::new(NodeId(8), "abcdef", true).with_max_length(6);
        buffer.set_selection(0, 3);
        buffer.insert_text("XYZ", Timestamp(3));
        assert_eq!(buffer.text(), "XYZdef");

        // set_text do app: không cắt, không bật dirty, không tooLong.
        let mut buffer = TextBuffer::new(NodeId(9), "", true).with_max_length(2);
        buffer.set_text("abcdef".into(), Timestamp(4));
        assert_eq!(buffer.text(), "abcdef");
        assert!(!buffer.is_dirty());
        assert!(!buffer.is_too_long());
    }

    #[test]
    fn max_length_never_splits_graphemes_or_surrogate_pairs() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        let mut buffer = TextBuffer::new(NodeId(10), "", true)
            .with_max_length(10)
            .with_length_unit(LengthUnit::CodeUnits);
        // 11 code unit > 10 -> từ chối toàn bộ, không bao giờ chèn nửa surrogate pair.
        assert!(buffer.insert_text(family, Timestamp(1)).is_empty());
        assert_eq!(buffer.text(), "");
        assert!(!buffer.is_dirty());

        let mut buffer = TextBuffer::new(NodeId(11), "", true)
            .with_max_length(3)
            .with_length_unit(LengthUnit::CodeUnits);
        buffer.insert_text("e\u{323}\u{302}", Timestamp(2));
        assert_eq!(buffer.text(), "e\u{323}\u{302}");
    }

    #[test]
    fn dirty_flag_gates_too_short_and_newlines_are_counted_once() {
        // tooShort: chỉ khi text không rỗng và do người dùng sửa.
        let mut buffer = TextBuffer::new(NodeId(12), "", true).with_min_length(5);
        assert!(!buffer.is_too_short());
        buffer.insert_text("abc", Timestamp(1));
        assert!(buffer.is_too_short());
        buffer.insert_text("de", Timestamp(2));
        assert!(!buffer.is_too_short());
        buffer.set_text("ab".into(), Timestamp(3));
        assert!(!buffer.is_too_short(), "set_text phải reset dirty flag");

        // Người dùng xoá sau khi app set text quá dài -> tooLong.
        let mut buffer = TextBuffer::new(NodeId(13), "", true).with_max_length(2);
        buffer.set_text("abcdef".into(), Timestamp(4));
        buffer.backspace(false, Timestamp(5));
        assert!(buffer.is_dirty());
        assert!(buffer.is_too_long());

        // CRLF được normalize thành LF trước khi đo.
        let mut buffer = TextBuffer::new(NodeId(14), "", true)
            .with_max_length(3)
            .with_length_unit(LengthUnit::CodeUnits);
        buffer.insert_text("a\r\nb\r\nc", Timestamp(6));
        assert_eq!(buffer.text(), "a\nb");
        assert_eq!(buffer.length(), 3);
    }
}
