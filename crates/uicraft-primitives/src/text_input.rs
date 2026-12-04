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
    AutofillPurpose, CaretBlink, Effect, InputEvent, Key, LengthUnit, Modifiers, NodeId,
    PlatformProfile, Point, PointerButton, Rect, SemanticAction, Size, TapEvent, TapGesture,
    TextBuffer, TimerId, Timestamp, ensure_caret_visible,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionGranularity {
    Character,
    Word,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextInputKind {
    SingleLine,
    Multiline,
    Search,
}

/// Kết quả kiểm tra ràng buộc của trường nhập (HTML constraint validation).///
/// `TooLong`/`TooShort` chỉ được báo khi nội dung do **người dùng** sửa (HTML `dirty value flag`);
/// `ValueMissing` báo khi `required` và text rỗng, trừ khi control `disabled`/`readonly`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValidationState {
    #[default]
    Valid,
    /// `required` nhưng giá trị rỗng (`valueMissing`).
    ValueMissing,
    /// Vượt `max_length` (`tooLong`).
    TooLong,
    /// Dưới `min_length` và text không rỗng (`tooShort`).
    TooShort,
}

/// Chính sách tự giãn chiều cao của textarea (CSS `field-sizing: content`).
///
/// Chỉ là policy Sans-I/O: phép đo nằm ở runtime (`TextPart::preferred_height`) vì cần
/// `TextEngine`, còn `uicraft-primitives` không được phụ thuộc runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoSize {
    /// Số dòng tối thiểu (HTML `rows`, mặc định 2).
    pub min_lines: usize,
    /// Số dòng tối đa; vượt quá thì giữ nguyên chiều cao và cuộn dọc.
    pub max_lines: Option<usize>,
}

impl AutoSize {
    /// `min_lines` tương đương `rows` của HTML; không giới hạn trên.
    pub const fn new(min_lines: usize) -> Self {
        Self {
            min_lines,
            max_lines: None,
        }
    }

    pub const fn with_max_lines(mut self, max_lines: usize) -> Self {
        self.max_lines = Some(max_lines);
        self
    }

    /// Kẹp số dòng trực quan vào `[min_lines, max_lines]` (tự sửa `max_lines < min_lines`).
    pub fn clamp_lines(&self, lines: usize) -> usize {
        let min = self.min_lines.max(1);
        let max = self.max_lines.map_or(usize::MAX, |max| max.max(min));
        lines.clamp(min, max)
    }
}

#[derive(Debug, Clone)]
pub struct TextInput {
    id: NodeId,
    buffer: TextBuffer,
    platform: PlatformProfile,
    focused: bool,
    pub(crate) disabled: bool,
    pub(crate) readonly: bool,
    pub(crate) required: bool,
    /// `true` sau khi app gọi [`TextInput::validate`] (HTML `reportValidity`) — cờ này điều khiển
    /// việc có công bố lỗi ra UI/a11y hay không.
    validated: bool,
    /// Chính sách `field-sizing: content` (None = chiều cao cố định).
    auto_size: Option<AutoSize>,
    /// Id của node hiển thị lỗi (`aria-errormessage`); chỉ được công bố khi đang invalid.
    error_message: Option<NodeId>,
    /// Mục đích autofill (`autocomplete` của HTML) — metadata cho WCAG 1.3.5 + agent.
    autocomplete: Option<AutofillPurpose>,
    kind: TextInputKind,
    page_lines: usize,
    scroll_offset: Point,
    tap: TapGesture,
    dragging: bool,
    drag_granularity: SelectionGranularity,
    drag_anchor_range: (usize, usize),
    caret: CaretBlink,
}

impl TextInput {
    pub fn single_line(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        Self::new_inner(id, initial, platform, TextInputKind::SingleLine)
    }

    pub fn multiline(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        Self::new_inner(id, initial, platform, TextInputKind::Multiline)
    }

    /// Single-line search field. Escape cancels composition or clears the focused query.
    pub fn search(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        Self::new_inner(id, initial, platform, TextInputKind::Search)
    }

    pub(crate) fn set_initial(&mut self, initial: impl Into<String>) {
        let mut buffer = TextBuffer::new(self.id, initial, self.is_multiline());
        // Giữ nguyên cấu hình độ dài khi reset nội dung (dirty flag reset về false).
        buffer.set_max_length(self.buffer.max_length());
        buffer.set_min_length(self.buffer.min_length());
        buffer.set_length_unit(self.buffer.length_unit());
        self.buffer = buffer;
        self.dragging = false;
        self.scroll_offset = Point::default();
    }

    pub(crate) fn with_id(mut self, id: NodeId) -> Self {
        self.id = id;
        self.set_initial(self.buffer.text().to_owned());
        self
    }

    fn new_inner(
        id: NodeId,
        initial: impl Into<String>,
        platform: PlatformProfile,
        kind: TextInputKind,
    ) -> Self {
        Self {
            id,
            buffer: TextBuffer::new(id, initial, kind == TextInputKind::Multiline),
            platform,
            focused: false,
            disabled: false,
            readonly: false,
            required: false,
            validated: false,
            auto_size: None,
            error_message: None,
            autocomplete: None,
            kind,
            page_lines: 10,
            scroll_offset: Point { x: 0.0, y: 0.0 },
            // Long-press không dùng timer ngoài ở đây (chỉ dùng đếm multi-click 1/2/3).
            tap: TapGesture::new(TimerId(u64::MAX)).with_thresholds(400, 0, 6.0),
            dragging: false,
            drag_granularity: SelectionGranularity::Character,
            drag_anchor_range: (0, 0),
            caret: CaretBlink::default(),
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.focused = false;
            self.dragging = false;
        }
        self
    }

    pub fn with_readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// Giới hạn độ dài tối đa theo [`LengthUnit`] đang cấu hình (mặc định `Graphemes`).
    ///
    /// Áp dụng cho mọi thao tác của người dùng (gõ, IME commit, paste) và luôn cắt tại biên
    /// grapheme; `set_text` do app gọi thì **không** bị cắt (HTML `dirty value flag`).
    pub fn with_max_length(mut self, max: usize) -> Self {
        self.buffer.set_max_length(Some(max));
        self
    }

    /// Giới hạn độ dài tối thiểu (HTML `minlength`) — chỉ báo `TooShort`, không chặn gõ.
    pub fn with_min_length(mut self, min: usize) -> Self {
        self.buffer.set_min_length(Some(min));
        self
    }

    /// Chọn đơn vị đo độ dài: `Graphemes` (mặc định) hoặc `CodeUnits` (parity web).
    pub fn with_length_unit(mut self, unit: LengthUnit) -> Self {
        self.buffer.set_length_unit(unit);
        self
    }

    pub const fn length_unit(&self) -> LengthUnit {
        self.buffer.length_unit()
    }

    pub const fn max_length(&self) -> Option<usize> {
        self.buffer.max_length()
    }

    pub const fn min_length(&self) -> Option<usize> {
        self.buffer.min_length()
    }

    /// Đổi giới hạn độ dài sau khi đã khởi tạo (None = bỏ giới hạn).
    pub fn set_max_length(&mut self, max: Option<usize>) {
        self.buffer.set_max_length(max);
    }

    pub fn set_min_length(&mut self, min: Option<usize>) {
        self.buffer.set_min_length(min);
    }

    pub fn set_length_unit(&mut self, unit: LengthUnit) {
        self.buffer.set_length_unit(unit);
    }

    /// Độ dài hiện tại theo [`Self::length_unit`].
    pub fn length(&self) -> usize {
        self.buffer.length()
    }

    /// Độ dài hiện tại theo một đơn vị bất kỳ.
    pub fn length_in(&self, unit: LengthUnit) -> usize {
        self.buffer.length_in(unit)
    }

    pub const fn is_dirty(&self) -> bool {
        self.buffer.is_dirty()
    }

    /// Kết quả kiểm tra `maxlength`/`minlength` (HTML `tooLong` / `tooShort`).
    /// Kết quả kiểm tra ràng buộc **thực tế** (bất kể đã công bố lỗi hay chưa).
    ///
    /// Thứ tự ưu tiên: `ValueMissing` → `TooLong` → `TooShort`. Control `disabled`/`readonly`
    /// bị loại khỏi constraint validation nên luôn trả `Valid`.
    pub fn validation_state(&self) -> ValidationState {
        if self.disabled || self.readonly {
            return ValidationState::Valid;
        }
        if self.required && self.buffer.text().is_empty() {
            return ValidationState::ValueMissing;
        }
        if self.buffer.is_too_long() {
            ValidationState::TooLong
        } else if self.buffer.is_too_short() {
            ValidationState::TooShort
        } else {
            ValidationState::Valid
        }
    }

    /// Kết quả **được phép công bố** ra UI / `aria-invalid`.
    ///
    /// Trước lần [`Self::validate`] đầu tiên luôn trả `Valid` để không tô đỏ field còn trống
    /// khi người dùng chưa tương tác (WCAG 3.3.1 / 3.3.2).
    pub fn visible_validation(&self) -> ValidationState {
        if self.validated {
            self.validation_state()
        } else {
            ValidationState::Valid
        }
    }

    pub fn is_valid(&self) -> bool {
        matches!(self.validation_state(), ValidationState::Valid)
    }

    pub const fn is_validated(&self) -> bool {
        self.validated
    }

    /// Đánh dấu form đã kiểm tra (HTML `reportValidity`): từ đây lỗi được công bố và
    /// [`Self::visible_validation`] phản ánh trạng thái thật. Trả về effect vẽ lại.
    pub fn validate(&mut self) -> Vec<Effect> {
        if self.validated {
            return Vec::new();
        }
        self.validated = true;
        vec![Effect::RequestRedraw]
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn is_readonly(&self) -> bool {
        self.readonly
    }

    /// Builder: đặt `required` (HTML `required` / ARIA `aria-required`).
    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub const fn is_required(&self) -> bool {
        self.required
    }

    pub fn set_required(&mut self, required: bool) {
        self.required = required;
    }

    /// Builder: bật tự giãn chiều cao theo nội dung (CSS `field-sizing: content`).
    pub fn with_auto_size(mut self, auto_size: AutoSize) -> Self {
        self.auto_size = Some(auto_size);
        self
    }

    pub const fn auto_size(&self) -> Option<AutoSize> {
        self.auto_size
    }

    pub fn set_auto_size(&mut self, auto_size: Option<AutoSize>) {
        self.auto_size = auto_size;
    }

    /// Builder: id của node hiển thị lỗi (`aria-errormessage`).
    ///
    /// Node này phải được mount vào tree khi có lỗi, nếu không audit sẽ báo `DanglingRelation`.
    pub fn with_error_message(mut self, id: NodeId) -> Self {
        self.error_message = Some(id);
        self
    }

    pub const fn error_message(&self) -> Option<NodeId> {
        self.error_message
    }

    pub fn set_error_message(&mut self, id: Option<NodeId>) {
        self.error_message = id;
    }

    /// Builder: khai báo mục đích autofill (WCAG 1.3.5 Identify Input Purpose).
    ///
    /// Đây là metadata (không tự autofill) và **không** phải `aria-autocomplete`
    /// (thuộc tính gợi ý của combobox).
    pub fn with_autocomplete(mut self, purpose: AutofillPurpose) -> Self {
        self.autocomplete = Some(purpose);
        self
    }

    pub const fn autocomplete(&self) -> Option<AutofillPurpose> {
        self.autocomplete
    }

    pub fn set_autocomplete(&mut self, purpose: Option<AutofillPurpose>) {
        self.autocomplete = purpose;
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let mut eff = self.set_focused(false);
            eff.extend(self.pointer_up());
            eff
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_readonly(&mut self, readonly: bool) -> Vec<Effect> {
        if self.readonly == readonly {
            return Vec::new();
        }
        self.readonly = readonly;
        let mut effects = if readonly && self.buffer.preedit().is_some() {
            self.buffer.set_preedit(String::new())
        } else {
            Vec::new()
        };
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn with_page_lines(mut self, page_lines: usize) -> Self {
        self.page_lines = page_lines.max(1);
        self
    }

    /// Bật máy trạng thái nhấp nháy con trỏ xác định theo `TimerId` (mặc định 530 ms).
    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.caret = self.caret.with_timer(timer, interval_ms);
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

    pub(crate) fn select_all(&mut self) -> Vec<Effect> {
        self.buffer.select_all()
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_multiline(&self) -> bool {
        self.kind == TextInputKind::Multiline
    }

    pub(crate) fn is_search(&self) -> bool {
        self.kind == TextInputKind::Search
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Con trỏ chỉ hiển thị khi ô đang có focus và đang ở nửa chu kỳ sáng.
    pub fn is_caret_visible(&self) -> bool {
        self.focused && self.caret.is_visible()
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
        let next = if self.is_multiline() {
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
            let mut effects = vec![Effect::SetFocus(self.id), Effect::RequestRedraw];
            self.caret.restart(&mut effects);
            effects
        } else {
            let mut effects = self.pointer_up();
            effects.extend(self.buffer.set_preedit(String::new()));
            self.caret.stop(&mut effects);
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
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
            self.caret.restart(effects);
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
            if matches!(event, InputEvent::WindowFocused(_)) {
                return self.caret.handle_event(event, false);
            }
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
                let mut effects = self.pointer_up();
                effects.extend(self.caret.handle_event(event, self.focused));
                effects
            }
            InputEvent::WindowFocused(true) | InputEvent::TimerFired(_) => {
                self.caret.handle_event(event, self.focused)
            }
            InputEvent::SemanticAction {
                target,
                action: SemanticAction::Focus,
            } if *target == self.id => self.set_focused(true),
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
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                repeat: false,
            } if self.focused
                && self.is_search()
                && !self.readonly
                && *modifiers == Modifiers::default() =>
            {
                let mut effects = self.pointer_up();
                effects.extend(if self.buffer.is_composing() {
                    self.buffer.set_preedit(String::new())
                } else {
                    self.buffer.set_text(String::new(), now)
                });
                if !effects.is_empty() {
                    self.reset_blink(&mut effects);
                }
                effects
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => {
                let primary = self.is_primary(*modifiers);
                let by_word = self.is_word_mod(*modifiers);

                if primary {
                    let mut e = match key {
                        Key::Character(c) if c.eq_ignore_ascii_case("a") => self.select_all(),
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
                    Key::Enter if self.is_multiline() && !self.readonly => {
                        self.buffer.insert_text("\n", now)
                    }
                    Key::Enter if !self.is_multiline() => vec![Effect::Activated(self.id)],
                    Key::Space if !self.readonly && !modifiers.ctrl && !modifiers.meta => {
                        self.buffer.insert_text(" ", now)
                    }
                    Key::Character(s) if !self.readonly && !modifiers.ctrl && !modifiers.meta => {
                        self.buffer.insert_text(s, now)
                    }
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

    #[test]
    fn input_restores_caret_on_window_focus_and_releases_drag_on_blur() {
        let id = NodeId(3);
        let timer = TimerId(56);
        let mut input = TextInput::single_line(id, "sample", PlatformProfile::WindowsLinux)
            .with_blink_timer(timer, 500);
        input.pointer_down_at_index(0, Point::default(), false, Timestamp(0));

        let deactivated = input.handle_event(&InputEvent::WindowFocused(false), Timestamp(100));
        assert!(input.is_focused());
        assert!(!input.is_caret_visible());
        assert!(deactivated.contains(&Effect::ReleasePointer(id)));
        assert!(deactivated.contains(&Effect::CancelTimer(timer)));
        assert!(
            input
                .handle_event(&InputEvent::TimerFired(timer), Timestamp(150))
                .is_empty()
        );
        assert!(!input.is_caret_visible());

        let reactivated = input.handle_event(&InputEvent::WindowFocused(true), Timestamp(200));
        assert!(input.is_caret_visible());
        assert!(reactivated.contains(&Effect::RequestRedraw));
        assert!(reactivated.contains(&Effect::ScheduleTimer {
            id: timer,
            delay_ms: 500,
        }));

        input.pointer_down_at_index(0, Point::default(), false, Timestamp(250));
        let unfocused = input.set_focused(false);
        assert!(unfocused.contains(&Effect::ReleasePointer(id)));
        assert!(unfocused.contains(&Effect::ClearFocus));
        assert!(unfocused.contains(&Effect::RequestRedraw));
        assert!(!input.is_dragging());
        assert!(!input.is_caret_visible());
    }

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn text_area_multiline_enter_and_vertical_line_navigation() {
        let mut area = TextArea::multiline(
            NodeId(10),
            "first\nsecond line\nthird\nfourth",
            PlatformProfile::WindowsLinux,
        )
        .with_page_lines(2);
        area.set_focused(true);

        // Currently at end of "fourth" (line 3, col 6). Home moves to start of line 3.
        area.handle_event(&key_down(Key::Home, Modifiers::default()), Timestamp(10));
        assert_eq!(area.cursor(), "first\nsecond line\nthird\n".len());

        // End moves to end of line 3, ArrowUp moves to line 2 ("third", clamped to col 5),
        // PageUp(2) moves to line 0 ("first", col 5).
        area.handle_event(&key_down(Key::End, Modifiers::default()), Timestamp(20));
        area.handle_event(&key_down(Key::ArrowUp, Modifiers::default()), Timestamp(30));
        assert_eq!(area.cursor(), "first\nsecond line\nthird".len());
        area.handle_event(&key_down(Key::PageUp, Modifiers::default()), Timestamp(40));
        assert_eq!(area.cursor(), "first".len());

        // ArrowDown goes to line 1 ("second line") at preferred col 6, PageDown(2) jumps to line 3 ("fourth") at col 6.
        area.handle_event(
            &key_down(Key::ArrowDown, Modifiers::default()),
            Timestamp(50),
        );
        assert_eq!(area.cursor(), "first\nsecond".len());
        area.handle_event(
            &key_down(Key::PageDown, Modifiers::default()),
            Timestamp(60),
        );
        assert_eq!(area.cursor(), "first\nsecond line\nthird\nfourth".len());

        // Enter inserts newline in multiline mode.
        area.handle_event(&key_down(Key::End, Modifiers::default()), Timestamp(70));
        area.handle_event(&key_down(Key::Enter, Modifiers::default()), Timestamp(80));
        area.handle_event(
            &key_down(Key::Character("!".into()), Modifiers::default()),
            Timestamp(90),
        );
        assert_eq!(area.text(), "first\nsecond line\nthird\nfourth\n!");
    }

    #[test]
    fn disabled_text_area_blocks_all_input_and_set_disabled_cleans_up_state() {
        let id = NodeId(11);
        let timer = TimerId(57);
        let mut area = TextArea::multiline(id, "alpha", PlatformProfile::WindowsLinux)
            .with_blink_timer(timer, 530);
        area.pointer_down_at_index(2, Point::default(), false, Timestamp(10));
        assert!(area.is_focused());
        assert!(area.is_dragging());
        assert!(area.is_caret_visible());

        let disabled_effects = area.set_disabled(true);
        assert!(area.is_disabled());
        assert!(!area.is_focused());
        assert!(!area.is_dragging());
        assert!(!area.is_caret_visible());
        assert!(disabled_effects.contains(&Effect::ClearFocus));
        assert!(disabled_effects.contains(&Effect::ReleasePointer(id)));
        assert!(disabled_effects.contains(&Effect::CancelTimer(timer)));
        assert!(disabled_effects.contains(&Effect::RequestRedraw));

        // Disabled blocks focus, pointer, typing, IME, paste, and SemanticAction.
        assert!(area.set_focused(true).is_empty());
        assert!(
            area.pointer_down_at_index(1, Point::default(), false, Timestamp(20))
                .is_empty()
        );
        assert!(area.pointer_move_to_index(3).is_empty());
        assert!(
            area.handle_event(
                &InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(id),
                },
                Timestamp(25),
            )
            .is_empty()
        );
        assert!(
            area.handle_event(
                &key_down(Key::Character("z".into()), Modifiers::default()),
                Timestamp(30)
            )
            .is_empty()
        );
        assert!(
            area.handle_event(&InputEvent::ImePreedit { text: "ab".into() }, Timestamp(35))
                .is_empty()
        );
        assert!(
            area.handle_event(&InputEvent::ImeCommit("ab".into()), Timestamp(40))
                .is_empty()
        );
        assert!(
            area.handle_event(&InputEvent::ClipboardPaste("cd".into()), Timestamp(45))
                .is_empty()
        );
        assert!(
            area.handle_event(
                &InputEvent::SemanticAction {
                    target: id,
                    action: SemanticAction::Focus,
                },
                Timestamp(50),
            )
            .is_empty()
        );
        assert!(
            area.handle_event(
                &InputEvent::SemanticAction {
                    target: id,
                    action: SemanticAction::SetText("changed".into()),
                },
                Timestamp(55),
            )
            .is_empty()
        );
        assert!(!area.is_focused());
        assert_eq!(area.text(), "alpha");

        // Re-enabling works and with_disabled(true) starts unfocused without caret.
        let enabled_effects = area.set_disabled(false);
        assert!(!area.is_disabled());
        assert!(enabled_effects.contains(&Effect::RequestRedraw));

        let pre_disabled = area.with_disabled(true);
        assert!(pre_disabled.is_disabled());
        assert!(!pre_disabled.is_focused());
        assert!(!pre_disabled.is_dragging());
        assert!(!pre_disabled.is_caret_visible());
    }

    #[test]
    fn readonly_text_area_allows_focus_selection_copy_and_blocks_mutations() {
        let id = NodeId(12);
        let mut area = TextArea::multiline(id, "read\nonly", PlatformProfile::WindowsLinux);
        area.set_focused(true);
        area.handle_event(
            &InputEvent::ImePreedit {
                text: "draft".into(),
            },
            Timestamp(5),
        );
        assert_eq!(area.preedit(), Some("draft"));

        let ro_effects = area.set_readonly(true);
        assert!(area.is_readonly());
        assert_eq!(area.preedit(), None);
        assert!(ro_effects.contains(&Effect::RequestRedraw));

        // Allows focus, navigation, selection, and copy.
        let primary = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        area.handle_event(
            &key_down(Key::Character("a".into()), primary),
            Timestamp(10),
        );
        assert_eq!(area.selected_text(), "read\nonly");
        let copy = area.handle_event(
            &key_down(Key::Character("c".into()), primary),
            Timestamp(15),
        );
        assert!(copy.contains(&Effect::CopyToClipboard("read\nonly".into())));

        // Blocks all mutations while readonly.
        for event in [
            key_down(Key::Character("X".into()), Modifiers::default()),
            key_down(Key::Space, Modifiers::default()),
            key_down(Key::Enter, Modifiers::default()),
            key_down(Key::Backspace, Modifiers::default()),
            key_down(Key::Delete, Modifiers::default()),
            key_down(Key::Character("x".into()), primary),
            key_down(Key::Character("z".into()), primary),
            InputEvent::ClipboardPaste("paste".into()),
            InputEvent::ImePreedit { text: "ime".into() },
            InputEvent::ImeCommit("commit".into()),
            InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::SetText("overwrite".into()),
            },
        ] {
            let eff = area.handle_event(&event, Timestamp(20));
            assert!(
                eff.is_empty(),
                "readonly should ignore mutation event {event:?}"
            );
        }
        assert_eq!(area.text(), "read\nonly");
        assert_eq!(area.preedit(), None);
    }

    #[test]
    fn text_area_handles_semantic_focus_and_set_text_directly() {
        let id = NodeId(13);
        let timer = TimerId(58);
        let mut area =
            TextArea::multiline(id, "", PlatformProfile::WindowsLinux).with_blink_timer(timer, 530);

        let focus_effects = area.handle_event(
            &InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::Focus,
            },
            Timestamp(10),
        );
        assert!(area.is_focused());
        assert!(focus_effects.contains(&Effect::SetFocus(id)));
        assert!(focus_effects.contains(&Effect::RequestRedraw));
        assert!(focus_effects.contains(&Effect::ScheduleTimer {
            id: timer,
            delay_ms: 530,
        }));

        let set_effects = area.handle_event(
            &InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::SetText("line a\nline b".into()),
            },
            Timestamp(20),
        );
        assert_eq!(area.text(), "line a\nline b");
        assert!(set_effects.contains(&Effect::TextChanged {
            target: id,
            text: "line a\nline b".into(),
        }));
        assert!(set_effects.contains(&Effect::RequestRedraw));
    }

    #[test]
    fn non_primary_ctrl_and_meta_chords_do_not_insert_characters() {
        for (platform, non_primary) in [
            (
                PlatformProfile::WindowsLinux,
                Modifiers {
                    meta: true,
                    ..Default::default()
                },
            ),
            (
                PlatformProfile::MacOs,
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ),
        ] {
            let mut area = TextArea::multiline(NodeId(14), "base", platform);
            area.set_focused(true);
            let e1 = area.handle_event(
                &key_down(Key::Character("a".into()), non_primary),
                Timestamp(10),
            );
            let e2 = area.handle_event(&key_down(Key::Space, non_primary), Timestamp(20));
            assert!(e1.is_empty());
            assert!(e2.is_empty());
            assert_eq!(area.text(), "base");
        }
    }

    #[test]
    fn text_area_enforces_max_length_on_typing_ime_and_paste() {
        let mut area =
            TextArea::multiline(NodeId(20), "", PlatformProfile::WindowsLinux).with_max_length(5);
        area.set_focused(true);

        area.handle_event(&InputEvent::ImeCommit("héllo".into()), Timestamp(1));
        assert_eq!(area.text(), "héllo");
        assert_eq!(area.length(), 5);
        assert_eq!(area.validation_state(), ValidationState::Valid);

        // Không còn chỗ -> paste và gõ đều bị từ chối, dirty vẫn true.
        assert!(
            area.handle_event(&InputEvent::ClipboardPaste(" thêm".into()), Timestamp(2))
                .is_empty()
        );
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("x".into()),
                modifiers: Modifiers::default(),
                repeat: false,
            },
            Timestamp(3),
        );
        assert_eq!(area.text(), "héllo");
        assert_eq!(area.validation_state(), ValidationState::Valid);
        assert!(area.is_dirty());

        // Preedit của IME không được tính vào maxlength.
        area.handle_event(
            &InputEvent::ImePreedit {
                text: "đang gõ".into(),
            },
            Timestamp(4),
        );
        assert_eq!(area.length(), 5);
    }

    #[test]
    fn text_area_length_unit_and_min_length_follow_html_semantics() {
        // CodeUnits: emoji gia đình nặng 11 code unit -> bị chặn bởi max = 10.
        let mut area = TextArea::multiline(NodeId(21), "", PlatformProfile::WindowsLinux)
            .with_max_length(10)
            .with_length_unit(LengthUnit::CodeUnits);
        area.set_focused(true);
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        area.handle_event(&InputEvent::ImeCommit(family.into()), Timestamp(1));
        assert_eq!(area.text(), "");
        assert_eq!(area.length_in(LengthUnit::Graphemes), 0);

        // Cùng nội dung nhưng đếm theo grapheme -> vừa 1 đơn vị.
        let mut area = TextArea::multiline(NodeId(22), "", PlatformProfile::WindowsLinux)
            .with_max_length(1)
            .with_length_unit(LengthUnit::Graphemes);
        area.set_focused(true);
        area.handle_event(&InputEvent::ImeCommit(family.into()), Timestamp(1));
        assert_eq!(area.text(), family);
        assert_eq!(area.length(), 1);

        // minlength: chỉ báo TooShort khi đã có nội dung do người dùng nhập.
        let mut area =
            TextArea::multiline(NodeId(23), "", PlatformProfile::WindowsLinux).with_min_length(3);
        area.set_focused(true);
        assert_eq!(area.validation_state(), ValidationState::Valid);
        area.handle_event(&InputEvent::ImeCommit("ab".into()), Timestamp(2));
        assert_eq!(area.validation_state(), ValidationState::TooShort);
        area.handle_event(&InputEvent::ImeCommit("c".into()), Timestamp(3));
        assert_eq!(area.validation_state(), ValidationState::Valid);

        // Nội dung do app đưa vào vượt max: giữ nguyên, không báo TooLong (dirty = false).
        let area =
            TextArea::multiline(NodeId(24), "", PlatformProfile::WindowsLinux).with_max_length(2);
        assert!(!area.is_dirty());
        assert_eq!(area.validation_state(), ValidationState::Valid);

        let mut area = area;
        area.set_focused(true);
        area.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(24),
                action: SemanticAction::SetText("abcdef".into()),
            },
            Timestamp(4),
        );
        assert_eq!(area.text(), "abcdef");
        assert_eq!(area.validation_state(), ValidationState::Valid);
        assert_eq!(area.length(), 6);
    }

    #[test]
    fn required_reports_value_missing_and_waits_for_validation() {
        let mut area =
            TextArea::multiline(NodeId(30), "", PlatformProfile::WindowsLinux).with_required(true);
        area.set_focused(true);

        assert_eq!(area.validation_state(), ValidationState::ValueMissing);
        assert_eq!(area.visible_validation(), ValidationState::Valid);
        assert!(!area.is_valid());
        assert!(!area.is_validated());

        assert!(area.validate().contains(&Effect::RequestRedraw));
        assert!(area.is_validated());
        assert_eq!(area.visible_validation(), ValidationState::ValueMissing);

        // Gõ nội dung -> tự hết lỗi, không cần validate lại.
        area.handle_event(&InputEvent::ImeCommit("hi".into()), Timestamp(1));
        assert_eq!(area.validation_state(), ValidationState::Valid);
        assert_eq!(area.visible_validation(), ValidationState::Valid);
        assert!(area.is_valid());

        // Xoá hết -> lỗi hiện lại ngay vì đã validate.
        area.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(30),
                action: SemanticAction::SetText(String::new()),
            },
            Timestamp(2),
        );
        assert_eq!(area.visible_validation(), ValidationState::ValueMissing);
    }

    #[test]
    fn required_is_barred_from_validation_when_readonly_or_disabled() {
        for (id, control) in [
            (
                NodeId(31),
                TextArea::multiline(NodeId(31), "", PlatformProfile::WindowsLinux)
                    .with_required(true)
                    .with_readonly(true),
            ),
            (
                NodeId(32),
                TextArea::multiline(NodeId(32), "", PlatformProfile::WindowsLinux)
                    .with_required(true)
                    .with_disabled(true),
            ),
        ] {
            let mut control = control;
            control.validate();
            assert_eq!(
                control.validation_state(),
                ValidationState::Valid,
                "{id:?} bị barred from constraint validation"
            );
            assert_eq!(control.visible_validation(), ValidationState::Valid);
        }
    }

    #[test]
    fn value_missing_precedes_length_errors_and_reaches_semantics() {
        let mut area = TextArea::multiline(NodeId(33), "", PlatformProfile::WindowsLinux)
            .with_required(true)
            .with_min_length(3);
        assert_eq!(area.validation_state(), ValidationState::ValueMissing);

        let node = area.semantics_node("Note", Rect::default());
        assert!(node.required, "semantics phải mang aria-required");

        // Người dùng gõ 1 ký tự -> hết ValueMissing, chuyển sang TooShort.
        area.set_focused(true);
        area.handle_event(&InputEvent::ImeCommit("a".into()), Timestamp(1));
        assert_eq!(area.validation_state(), ValidationState::TooShort);
    }

    #[test]
    fn auto_size_policy_clamps_lines_and_round_trips() {
        let policy = AutoSize::new(2).with_max_lines(10);
        assert_eq!(policy.clamp_lines(0), 2);
        assert_eq!(policy.clamp_lines(5), 5);
        assert_eq!(policy.clamp_lines(42), 10);

        // `max_lines < min_lines` được tự sửa thay vì panic.
        let tight = AutoSize::new(4).with_max_lines(1);
        assert_eq!(tight.clamp_lines(0), 4);
        assert_eq!(tight.clamp_lines(9), 4);

        let mut area = TextArea::multiline(NodeId(40), "", PlatformProfile::WindowsLinux)
            .with_auto_size(policy);
        assert_eq!(area.auto_size(), Some(policy));
        area.set_auto_size(None);
        assert_eq!(area.auto_size(), None);
    }

    #[test]
    fn autocomplete_metadata_reaches_semantics() {
        let field = TextInput::single_line(NodeId(50), "", PlatformProfile::WindowsLinux)
            .with_autocomplete(AutofillPurpose::Email);
        assert_eq!(field.autocomplete(), Some(AutofillPurpose::Email));
        let node = field.semantics_node("Email", Rect::default());
        assert_eq!(node.autofill, Some(AutofillPurpose::Email));

        let plain = TextInput::single_line(NodeId(51), "", PlatformProfile::WindowsLinux);
        assert_eq!(plain.autocomplete(), None);
        assert_eq!(plain.semantics_node("Name", Rect::default()).autofill, None);
    }
}
