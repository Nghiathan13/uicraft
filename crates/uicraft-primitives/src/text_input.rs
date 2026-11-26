//! Primitives `TextInput` (1 dòng) & `TextArea` (nhiều dòng) xây trên `TextBuffer` + `TapGesture` + `PlatformProfile`.
//! Hỗ trợ:
//! - Gõ trực tiếp, IME (`preedit`/`commit` Telex/VNI/CJK), phím tắt `Cmd/Ctrl + A/C/X/Z/Shift+Z`,
//!   nhảy/xóa từ, `ArrowUp`/`ArrowDown` giữ `preferred_column`, `PageUp`/`PageDown`, xóa tới đầu/cuối dòng.
//! - **Pointer Selection**: click đặt con trỏ, kéo chuột bôi đen (`Character` / `Word` / `Line`),
//!   double-click chọn từ, triple-click chọn dòng.
//! - **Caret Blink** xác định theo `TimerId` (0 `Instant::now()`) & **Auto-Scroll Caret** (`ensure_caret_visible_in`).
//!
//! Spec: Unicode UAX #29 + OS Native IME + W3C WCAG 2.2 Text Input & TextArea

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, PointerButton, Rect,
    SemanticAction, Size, TapEvent, TapGesture, TextBuffer, TimerId, Timestamp,
    ensure_caret_visible,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionGranularity {
    Character,
    Word,
    Line,
}

#[derive(Debug, Clone)]
pub struct TextInput {
    id: NodeId,
    buffer: TextBuffer,
    platform: PlatformProfile,
    focused: bool,
    pub(crate) disabled: bool,
    pub(crate) readonly: bool,
    multiline: bool,
    page_lines: usize,
    scroll_offset: Point,
    tap: TapGesture,
    dragging: bool,
    drag_granularity: SelectionGranularity,
    drag_anchor_range: (usize, usize),
    blink_timer: Option<TimerId>,
    blink_interval_ms: u64,
    caret_visible: bool,
}

impl TextInput {
    pub fn single_line(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        Self::new_inner(id, initial, platform, false)
    }

    pub fn multiline(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        Self::new_inner(id, initial, platform, true)
    }

    fn new_inner(
        id: NodeId,
        initial: impl Into<String>,
        platform: PlatformProfile,
        multiline: bool,
    ) -> Self {
        Self {
            id,
            buffer: TextBuffer::new(id, initial, multiline),
            platform,
            focused: false,
            disabled: false,
            readonly: false,
            multiline,
            page_lines: 10,
            scroll_offset: Point { x: 0.0, y: 0.0 },
            // Long-press không dùng timer ngoài ở đây (chỉ dùng đếm multi-click 1/2/3).
            tap: TapGesture::new(TimerId(u64::MAX)).with_thresholds(400, 0, 6.0),
            dragging: false,
            drag_granularity: SelectionGranularity::Character,
            drag_anchor_range: (0, 0),
            blink_timer: None,
            blink_interval_ms: 530,
            caret_visible: true,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    pub fn with_page_lines(mut self, page_lines: usize) -> Self {
        self.page_lines = page_lines.max(1);
        self
    }

    /// Bật máy trạng thái nhấp nháy con trỏ xác định theo `TimerId` (mặc định 530 ms).
    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.blink_timer = Some(timer);
        self.blink_interval_ms = interval_ms.max(100);
        self
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    pub fn preedit(&self) -> Option<&str> {
        self.buffer.preedit()
    }

    pub fn cursor(&self) -> usize {
        self.buffer.cursor()
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        self.buffer.selection_range()
    }

    pub fn selected_text(&self) -> &str {
        self.buffer.selected_text()
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Con trỏ chỉ hiển thị khi ô đang có focus và đang ở nửa chu kỳ sáng.
    pub fn is_caret_visible(&self) -> bool {
        self.focused && self.caret_visible
    }

    pub fn scroll_offset(&self) -> Point {
        self.scroll_offset
    }

    pub fn set_scroll_offset(&mut self, offset: Point) {
        self.scroll_offset = Point {
            x: offset.x.max(0.0),
            y: offset.y.max(0.0),
        };
    }

    /// **Auto-Scroll Caret**: cập nhật `scroll_offset` để con trỏ (`caret_local` theo tọa độ nội dung)
    /// luôn nằm gọn trong `viewport_size` với lề `padding`.
    pub fn ensure_caret_visible_in(
        &mut self,
        caret_local: Rect,
        viewport_size: Size,
        padding: f64,
    ) -> Vec<Effect> {
        let next = ensure_caret_visible(caret_local, viewport_size, self.scroll_offset, padding);
        let next = if self.multiline {
            next
        } else {
            Point { x: next.x, y: 0.0 }
        };
        if (next.x - self.scroll_offset.x).abs() > 0.01
            || (next.y - self.scroll_offset.y).abs() > 0.01
        {
            self.scroll_offset = next;
            vec![
                Effect::ScrollChanged {
                    target: self.id,
                    offset_x: next.x,
                    offset_y: next.y,
                },
                Effect::RequestRedraw,
            ]
        } else {
            Vec::new()
        }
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
            let mut effects = vec![Effect::SetFocus(self.id), Effect::RequestRedraw];
            if let Some(timer) = self.blink_timer {
                effects.push(Effect::ScheduleTimer {
                    id: timer,
                    delay_ms: self.blink_interval_ms,
                });
            }
            effects
        } else {
            self.dragging = false;
            self.caret_visible = false;
            let mut effects = self.buffer.set_preedit(String::new());
            if let Some(timer) = self.blink_timer {
                effects.push(Effect::CancelTimer(timer));
            }
            effects.push(Effect::ClearFocus);
            effects
        }
    }

    /// Xử lý nhấn chuột chính tại chỉ số byte `byte_idx` (tính từ `TextEngine::index_for_point`):
    /// - Click 1 lần (+ `shift` để mở rộng vùng chọn): đặt caret & bắt đầu kéo chọn ký tự.
    /// - Double-click: chọn trọn từ & kéo chọn mở rộng theo từ.
    /// - Triple-click: chọn trọn dòng & kéo chọn mở rộng theo dòng.
    pub fn pointer_down_at_index(
        &mut self,
        byte_idx: usize,
        position: Point,
        shift: bool,
        now: Timestamp,
    ) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let mut effects = self.set_focused(true);
        let (tap_ev, _) = self.tap.pointer_down(self.id, position, now);

        match tap_ev {
            TapEvent::DoubleClick { .. } if !shift => {
                self.drag_granularity = SelectionGranularity::Word;
                let range = self.buffer.word_range_at(byte_idx);
                self.drag_anchor_range = range;
                effects.extend(self.buffer.set_selection(range.0, range.1));
            }
            TapEvent::TripleClick { .. } if !shift => {
                self.drag_granularity = SelectionGranularity::Line;
                let range = self.buffer.line_range_at(byte_idx);
                self.drag_anchor_range = range;
                effects.extend(self.buffer.set_selection(range.0, range.1));
            }
            _ => {
                self.drag_granularity = SelectionGranularity::Character;
                effects.extend(self.buffer.set_cursor_at(byte_idx, shift));
                let anchor = self.buffer.anchor();
                self.drag_anchor_range = (anchor, anchor);
            }
        }

        self.dragging = true;
        self.reset_blink(&mut effects);
        effects.push(Effect::CapturePointer(self.id));
        effects
    }

    /// Cập nhật vùng bôi đen khi đang kéo giữ chuột tới `byte_idx`.
    pub fn pointer_move_to_index(&mut self, byte_idx: usize) -> Vec<Effect> {
        if !self.dragging || self.disabled {
            return Vec::new();
        }
        let mut effects = match self.drag_granularity {
            SelectionGranularity::Character => self.buffer.extend_selection_to(byte_idx),
            SelectionGranularity::Word => {
                let (w0, w1) = self.buffer.word_range_at(byte_idx);
                let (a0, a1) = self.drag_anchor_range;
                if w0 < a0 {
                    self.buffer.set_selection(a1, w0)
                } else {
                    self.buffer.set_selection(a0, w1.max(a1))
                }
            }
            SelectionGranularity::Line => {
                let (l0, l1) = self.buffer.line_range_at(byte_idx);
                let (a0, a1) = self.drag_anchor_range;
                if l0 < a0 {
                    self.buffer.set_selection(a1, l0)
                } else {
                    self.buffer.set_selection(a0, l1.max(a1))
                }
            }
        };
        if !effects.is_empty() {
            self.reset_blink(&mut effects);
        }
        effects
    }

    /// Kết thúc thao tác kéo bôi đen chuột.
    pub fn pointer_up(&mut self) -> Vec<Effect> {
        if !self.dragging {
            return Vec::new();
        }
        self.dragging = false;
        let _ = self.tap.pointer_up();
        vec![Effect::ReleasePointer(self.id)]
    }

    fn reset_blink(&mut self, effects: &mut Vec<Effect>) {
        if self.focused {
            self.caret_visible = true;
            if let Some(timer) = self.blink_timer {
                effects.push(Effect::ScheduleTimer {
                    id: timer,
                    delay_ms: self.blink_interval_ms,
                });
            }
        }
    }

    fn is_primary(&self, m: Modifiers) -> bool {
        match self.platform {
            PlatformProfile::MacOs => m.meta,
            PlatformProfile::WindowsLinux => m.ctrl,
        }
    }

    fn is_word_mod(&self, m: Modifiers) -> bool {
        match self.platform {
            PlatformProfile::MacOs => m.alt,
            PlatformProfile::WindowsLinux => m.ctrl,
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                self.set_focused(*target == Some(self.id))
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => self.pointer_up(),
            InputEvent::WindowFocused(false) => {
                let mut e = self.pointer_up();
                if let Some(timer) = self.blink_timer
                    && self.focused
                {
                    self.caret_visible = false;
                    e.push(Effect::CancelTimer(timer));
                    e.push(Effect::RequestRedraw);
                }
                e
            }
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
            InputEvent::SemanticAction {
                target,
                action: SemanticAction::SetText(text),
            } if *target == self.id && !self.readonly => {
                let mut e = self.buffer.set_text(text.clone(), now);
                self.reset_blink(&mut e);
                e
            }
            InputEvent::ImePreedit { text } if self.focused && !self.readonly => {
                let mut e = self.buffer.set_preedit(text.clone());
                self.reset_blink(&mut e);
                e
            }
            InputEvent::ImeCommit(text) if self.focused && !self.readonly => {
                let mut e = self.buffer.commit_ime(text, now);
                self.reset_blink(&mut e);
                e
            }
            InputEvent::ClipboardPaste(text) if self.focused && !self.readonly => {
                let mut e = self.buffer.insert_text(text, now);
                self.reset_blink(&mut e);
                e
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => {
                let primary = self.is_primary(*modifiers);
                let by_word = self.is_word_mod(*modifiers);

                if primary {
                    let mut e = match key {
                        Key::Character(c) if c.eq_ignore_ascii_case("a") => {
                            self.buffer.select_all()
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("c") => self.buffer.copy(),
                        Key::Character(c) if c.eq_ignore_ascii_case("x") && !self.readonly => {
                            self.buffer.cut(now)
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("z") && !self.readonly => {
                            if modifiers.shift {
                                self.buffer.redo()
                            } else {
                                self.buffer.undo()
                            }
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("y") && !self.readonly => {
                            self.buffer.redo()
                        }
                        Key::Home => self.buffer.move_document_start(modifiers.shift),
                        Key::End => self.buffer.move_document_end(modifiers.shift),
                        Key::ArrowUp if self.platform == PlatformProfile::MacOs => {
                            self.buffer.move_document_start(modifiers.shift)
                        }
                        Key::ArrowDown if self.platform == PlatformProfile::MacOs => {
                            self.buffer.move_document_end(modifiers.shift)
                        }
                        Key::ArrowLeft if self.platform == PlatformProfile::MacOs => {
                            self.buffer.move_home(modifiers.shift)
                        }
                        Key::ArrowRight if self.platform == PlatformProfile::MacOs => {
                            self.buffer.move_end(modifiers.shift)
                        }
                        Key::Backspace
                            if !self.readonly
                                && (self.platform == PlatformProfile::MacOs || modifiers.shift) =>
                        {
                            self.buffer.delete_to_line_start(now)
                        }
                        Key::Delete
                            if !self.readonly
                                && (self.platform == PlatformProfile::MacOs || modifiers.shift) =>
                        {
                            self.buffer.delete_to_line_end(now)
                        }
                        Key::ArrowLeft => self.buffer.move_left(modifiers.shift, true),
                        Key::ArrowRight => self.buffer.move_right(modifiers.shift, true),
                        Key::Backspace if !self.readonly => self.buffer.backspace(true, now),
                        Key::Delete if !self.readonly => self.buffer.delete(true, now),
                        _ => Vec::new(),
                    };
                    if !e.is_empty() {
                        self.reset_blink(&mut e);
                    }
                    return e;
                }

                let mut e = match key {
                    Key::ArrowLeft => self.buffer.move_left(modifiers.shift, by_word),
                    Key::ArrowRight => self.buffer.move_right(modifiers.shift, by_word),
                    Key::ArrowUp => self.buffer.move_up(modifiers.shift),
                    Key::ArrowDown => self.buffer.move_down(modifiers.shift),
                    Key::PageUp => self.buffer.move_page_up(self.page_lines, modifiers.shift),
                    Key::PageDown => self.buffer.move_page_down(self.page_lines, modifiers.shift),
                    Key::Home => self.buffer.move_home(modifiers.shift),
                    Key::End => self.buffer.move_end(modifiers.shift),
                    Key::Backspace if !self.readonly => self.buffer.backspace(by_word, now),
                    Key::Delete if !self.readonly => self.buffer.delete(by_word, now),
                    Key::Enter if self.multiline && !self.readonly => {
                        self.buffer.insert_text("\n", now)
                    }
                    Key::Enter if !self.multiline => vec![Effect::Activated(self.id)],
                    Key::Space if !self.readonly => self.buffer.insert_text(" ", now),
                    Key::Character(s) if !self.readonly => self.buffer.insert_text(s, now),
                    _ => Vec::new(),
                };
                if !e.is_empty() {
                    self.reset_blink(&mut e);
                }
                e
            }
            _ => Vec::new(),
        }
    }
}

/// Bí danh rõ nghĩa cho ô nhập văn bản nhiều dòng.
pub type TextArea = TextInput;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_input_supports_typing_ime_paste_and_shortcuts() {
        let mut input = TextInput::single_line(NodeId(1), "", PlatformProfile::WindowsLinux);
        input.set_focused(true);

        input.handle_event(&InputEvent::ImeCommit("Xin chào ".into()), Timestamp(10));
        input.handle_event(
            &InputEvent::ClipboardPaste("Rust\nUI".into()),
            Timestamp(500),
        );
        assert_eq!(input.text(), "Xin chào RustUI");

        input.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("a".into()),
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
            Timestamp(600),
        );
        let copy = input.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("c".into()),
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
            Timestamp(650),
        );
        assert!(copy.contains(&Effect::CopyToClipboard("Xin chào RustUI".into())));
    }

    #[test]
    fn text_area_supports_pointer_double_triple_click_drag_and_caret_blink() {
        let mut area = TextArea::multiline(
            NodeId(2),
            "alpha beta gamma\nsecond line here",
            PlatformProfile::WindowsLinux,
        )
        .with_blink_timer(TimerId(55), 500);

        let p = Point { x: 40.0, y: 12.0 };
        // Single-click tại byte 2 ('p' trong "alpha")
        let e1 = area.pointer_down_at_index(2, p, false, Timestamp(100));
        assert!(e1.contains(&Effect::CapturePointer(NodeId(2))));
        assert_eq!(area.cursor(), 2);
        assert!(area.is_caret_visible());

        // Kéo chuột sang byte 9 -> bôi đen "pha bet"
        area.pointer_move_to_index(9);
        assert_eq!(area.selected_text(), "pha bet");
        let up = area.pointer_up();
        assert_eq!(up, vec![Effect::ReleasePointer(NodeId(2))]);

        // Double-click tại byte 2 -> chọn trọn từ "alpha", rồi kéo sang byte 8 -> mở rộng trọn "alpha beta"
        area.pointer_down_at_index(2, p, false, Timestamp(250));
        assert_eq!(area.selected_text(), "alpha");
        area.pointer_move_to_index(8);
        assert_eq!(area.selected_text(), "alpha beta");
        area.pointer_up();

        // Triple-click -> chọn trọn dòng 1 ("alpha beta gamma\n")
        area.pointer_down_at_index(2, p, false, Timestamp(380));
        assert_eq!(area.selected_text(), "alpha beta gamma\n");
        area.pointer_up();

        // Timer blink đảo trạng thái caret xác định
        let blink1 = area.handle_event(&InputEvent::TimerFired(TimerId(55)), Timestamp(900));
        assert!(!area.is_caret_visible());
        assert!(blink1.contains(&Effect::RequestRedraw));
        let _ = area.handle_event(&InputEvent::TimerFired(TimerId(55)), Timestamp(1400));
        assert!(area.is_caret_visible());
    }
}
