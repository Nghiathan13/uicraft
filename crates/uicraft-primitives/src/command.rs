//! Primitive `CommandPalette`: Hộp lệnh nhanh (kiểu VS Code / Raycast / Linear `Cmd/Ctrl + K`).
//! Ghép `ShortcutRegistry` + `Disclosure` + `FocusRecovery` + `PressBehavior` + lọc từ khóa realtime!
//!
//! Spec: VS Code / Linear / `cmdk` Command Palette + WAI-ARIA APG Combobox

use uicraft_behaviors::{
    Disclosure, DragBehavior, Effect, FocusRecovery, InputEvent, Key, KeyChord,
    Modifiers as KeyModifiers, NodeId, PlatformProfile, PointerButton, PressBehavior, Rect,
    ScrollModel, SemanticAction, ShortcutBinding, ShortcutId, ShortcutRegistry, Size, TimerId,
    Timestamp,
};

use crate::{Button, TextInput};

const OPEN_SHORTCUT: ShortcutId = ShortcutId(1);
const MAX_RECENT_COMMANDS: usize = 8;

/// Tính điểm khớp mờ (fuzzy subsequence scoring chuẩn VS Code / Linear `cmdk`, 0 deps):
/// - Trả `None` nếu `query` không phải dãy con (case-insensitive) của `candidate`.
/// - Cộng thưởng mạnh cho khớp đầu chuỗi, khớp đầu từ (` ` / `-` / `_` / `/` / `:` / camelCase),
///   khớp liên tiếp (contiguous) và chuỗi ngắn gọn hơn.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    let q_chars: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q_chars.is_empty() {
        return Some(0);
    }
    let orig_chars: Vec<char> = candidate.chars().collect();
    let c_chars: Vec<char> = candidate.to_lowercase().chars().collect();
    if q_chars.len() > c_chars.len() {
        return None;
    }

    let qn = q_chars.len();
    let cn = c_chars.len();

    // Đánh dấu ranh giới từ (đầu chuỗi, sau dấu phân cách hoặc chuyển sang chữ hoa camelCase).
    let mut is_boundary = vec![false; cn];
    for (i, flag) in is_boundary.iter_mut().enumerate() {
        if i == 0 {
            *flag = true;
        } else {
            let prev = orig_chars.get(i - 1).copied().unwrap_or(' ');
            let cur = orig_chars.get(i).copied().unwrap_or(' ');
            if prev.is_whitespace()
                || matches!(prev, '-' | '_' | '/' | ':' | '.')
                || (prev.is_lowercase() && cur.is_uppercase())
            {
                *flag = true;
            }
        }
    }

    // DP tối ưu chọn căn chỉnh đạt điểm cao nhất trên mọi vị trí khớp.
    const NEG_INF: i32 = i32::MIN / 4;
    let mut prev_row = vec![NEG_INF; cn];
    let mut cur_row = vec![NEG_INF; cn];

    for ci in 0..cn {
        if c_chars[ci] == q_chars[0] {
            let mut s = 10;
            if ci == 0 {
                s += 30;
            }
            if is_boundary[ci] {
                s += 20;
            }
            s -= ci.min(12) as i32;
            prev_row[ci] = s;
        }
    }

    for (qi, &qch) in q_chars.iter().enumerate().take(qn).skip(1) {
        cur_row.fill(NEG_INF);
        let mut best_prev = NEG_INF;
        for ci in qi..cn {
            if prev_row[ci - 1] > best_prev {
                best_prev = prev_row[ci - 1];
            }
            if c_chars[ci] == qch {
                let mut base = 10;
                if is_boundary[ci] {
                    base += 20;
                }
                // Lựa chọn 1: nối tiếp trực tiếp ngay sau ký tự trước (contiguous bonus!).
                let consec = if prev_row[ci - 1] > NEG_INF / 2 {
                    prev_row[ci - 1] + base + 15
                } else {
                    NEG_INF
                };
                // Lựa chọn 2: nhảy cóc từ vị trí tốt nhất trước đó (phạt nhẹ 1 điểm gap).
                let gapped = if best_prev > NEG_INF / 2 {
                    best_prev + base - 1
                } else {
                    NEG_INF
                };
                cur_row[ci] = consec.max(gapped);
            }
        }
        std::mem::swap(&mut prev_row, &mut cur_row);
    }

    let best = prev_row.into_iter().max()?;
    if best <= NEG_INF / 2 {
        return None;
    }
    let prefix_bonus = if c_chars.starts_with(&q_chars) { 40 } else { 0 };
    let length_penalty = (cn as i32) / 4;
    Some(best + prefix_bonus - length_penalty)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandItem {
    pub id: NodeId,
    pub label: String,
    pub keywords: Vec<String>,
    pub group: Option<String>,
    pub disabled: bool,
}

impl CommandItem {
    pub fn new(id: NodeId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            keywords: Vec::new(),
            group: None,
            disabled: false,
        }
    }

    pub fn with_keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Debug, Clone)]
pub struct CommandPalette {
    pub(crate) palette_id: NodeId,
    backdrop_id: NodeId,
    input: TextInput,
    close_button: Option<Button>,
    status_id: Option<NodeId>,
    scrollbar_id: Option<NodeId>,
    results: ScrollModel,
    row_height: f64,
    row_stride: f64,
    scroll_drag: DragBehavior,
    scroll_grab_y: f64,
    results_hovered: bool,
    listbox_id: Option<NodeId>,
    commands: Vec<CommandItem>,
    recent: Vec<NodeId>,
    highlighted: Option<NodeId>,
    results_focused: bool,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    shortcuts: ShortcutRegistry,
    press: PressBehavior,
}

fn sanitize_single_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\r', '\n'], " ")
}

impl CommandPalette {
    pub fn new(
        palette_id: NodeId,
        backdrop_id: NodeId,
        commands: Vec<CommandItem>,
        platform: PlatformProfile,
        shortcut_timer_id: TimerId,
    ) -> Self {
        let mut shortcuts = ShortcutRegistry::new(platform, shortcut_timer_id);
        shortcuts.register(ShortcutBinding {
            id: OPEN_SHORTCUT,
            sequence: vec![KeyChord::primary(Key::Character("k".into()))],
            allow_in_text_input: true,
        });

        Self {
            palette_id,
            backdrop_id,
            input: TextInput::single_line(palette_id, "", platform),
            close_button: None,
            status_id: None,
            scrollbar_id: None,
            results: ScrollModel::new(palette_id, Size::default(), Size::default()),
            row_height: 0.0,
            row_stride: 0.0,
            scroll_drag: DragBehavior::new(),
            scroll_grab_y: 0.0,
            results_hovered: false,
            listbox_id: None,
            commands,
            recent: Vec::new(),
            highlighted: None,
            results_focused: false,
            disclosure: Disclosure::new(palette_id, false),
            recovery: FocusRecovery::new(),
            shortcuts,
            press: PressBehavior::new(),
        }
    }

    pub fn with_input_id(mut self, input_id: NodeId) -> Self {
        self.input = self.input.with_id(input_id);
        self
    }

    pub fn with_listbox_id(mut self, listbox_id: NodeId) -> Self {
        self.listbox_id = Some(listbox_id);
        self
    }

    /// IDs for the optional visible dismiss button, results status and overlay scrollbar.
    pub fn with_controls(mut self, close: NodeId, status: NodeId, scrollbar: NodeId) -> Self {
        self.close_button = Some(Button::new(close));
        self.status_id = Some(status);
        self.scrollbar_id = Some(scrollbar);
        self
    }

    pub fn with_input_blink_timer(mut self, timer: TimerId) -> Self {
        self.input = self
            .input
            .with_blink_timer(timer, uicraft_behaviors::CaretBlink::DEFAULT_INTERVAL_MS);
        self
    }

    pub fn input(&self) -> &TextInput {
        &self.input
    }

    pub fn close_button(&self) -> Option<&Button> {
        self.close_button.as_ref()
    }

    pub const fn status_id(&self) -> Option<NodeId> {
        self.status_id
    }

    pub const fn scrollbar_id(&self) -> Option<NodeId> {
        self.scrollbar_id
    }

    pub const fn palette_id(&self) -> NodeId {
        self.palette_id
    }

    pub const fn backdrop_id(&self) -> NodeId {
        self.backdrop_id
    }

    pub fn input_id(&self) -> NodeId {
        self.input.id()
    }

    pub const fn listbox_id(&self) -> Option<NodeId> {
        self.listbox_id
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.is_open() && self.press.is_pressed(id)
    }

    pub fn commands(&self) -> &[CommandItem] {
        &self.commands
    }

    pub fn query(&self) -> &str {
        self.input.text()
    }

    pub fn set_query(&mut self, query: impl Into<String>) -> Vec<Effect> {
        self.input.set_initial(sanitize_single_line(&query.into()));
        self.query_changed();
        vec![Effect::RequestRedraw]
    }

    pub fn highlighted(&self) -> Option<NodeId> {
        self.highlighted
    }

    /// The option with virtual focus after explicit list navigation. The input keeps keyboard focus.
    pub fn active_option(&self) -> Option<NodeId> {
        self.highlighted
            .filter(|_| self.results_focused && self.input.is_focused())
    }

    /// Ghi nhận một lệnh vừa được sử dụng để ưu tiên xếp hạng cao hơn (MRU — VS Code / Linear `cmdk`).
    pub fn record_recent(&mut self, id: NodeId) {
        self.recent.retain(|&x| x != id);
        self.recent.insert(0, id);
        if self.recent.len() > MAX_RECENT_COMMANDS {
            self.recent.truncate(MAX_RECENT_COMMANDS);
        }
    }

    pub fn recent_commands(&self) -> &[NodeId] {
        &self.recent
    }

    fn recent_boost(&self, id: NodeId) -> i32 {
        self.recent
            .iter()
            .position(|&r| r == id)
            .map_or(0, |rank| (25 - (rank as i32) * 3).max(5))
    }

    /// Trả về danh sách lệnh đã lọc theo **fuzzy subsequence scoring** (khớp label, keywords, group)
    /// kết hợp điểm ưu tiên lệnh dùng gần đây (`record_recent`).
    pub fn filtered_commands(&self) -> Vec<&CommandItem> {
        let q = self.query().trim();
        if q.is_empty() {
            if self.recent.is_empty() {
                return self.commands.iter().collect();
            }
            let mut ordered: Vec<(usize, usize, &CommandItem)> = self
                .commands
                .iter()
                .enumerate()
                .map(|(orig_idx, cmd)| {
                    let rec_rank = self
                        .recent
                        .iter()
                        .position(|&r| r == cmd.id)
                        .unwrap_or(usize::MAX);
                    (rec_rank, orig_idx, cmd)
                })
                .collect();
            ordered.sort_by_key(|&(rec_rank, orig_idx, _)| (rec_rank, orig_idx));
            return ordered.into_iter().map(|(_, _, cmd)| cmd).collect();
        }

        let mut scored: Vec<(i32, usize, &CommandItem)> = self
            .commands
            .iter()
            .enumerate()
            .filter_map(|(orig_idx, cmd)| {
                let mut best: Option<i32> = fuzzy_score(q, &cmd.label).map(|s| s + 10);
                for kw in &cmd.keywords {
                    if let Some(s) = fuzzy_score(q, kw) {
                        best = Some(best.map_or(s, |cur| cur.max(s)));
                    }
                }
                if let Some(group) = &cmd.group
                    && let Some(s) = fuzzy_score(q, group)
                {
                    best = Some(best.map_or(s, |cur| cur.max(s)));
                }
                let score = best? + self.recent_boost(cmd.id);
                Some((score, orig_idx, cmd))
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, cmd)| cmd).collect()
    }

    /// Gom nhóm danh sách [`Self::filtered_commands`] theo trường `group` (giữ nguyên thứ tự ưu tiên).
    pub fn grouped_commands(&self) -> Vec<(Option<&str>, Vec<&CommandItem>)> {
        let mut groups: Vec<(Option<&str>, Vec<&CommandItem>)> = Vec::new();
        for cmd in self.filtered_commands() {
            let key = cmd.group.as_deref();
            if let Some((_, list)) = groups.iter_mut().find(|(g, _)| *g == key) {
                list.push(cmd);
            } else {
                groups.push((key, vec![cmd]));
            }
        }
        groups
    }

    pub fn open(&mut self, return_focus_to: Option<NodeId>) -> Vec<Effect> {
        if self.is_open() {
            return Vec::new();
        }
        self.input.set_initial("");
        self.query_changed();
        self.recovery.capture(return_focus_to);
        let mut effects = self.disclosure.open();
        effects.extend(self.focus_input());
        effects
    }

    pub fn close(&mut self) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        effects.extend(self.scroll_drag.cancel());
        effects.extend(self.input.set_focused(false));
        if let Some(button) = self.close_button.as_mut() {
            effects.extend(button.set_focused(false));
        }
        self.input.set_initial("");
        self.highlighted = None;
        self.results_focused = false;
        self.results_hovered = false;
        effects.extend(self.disclosure.close());
        effects.extend(self.recovery.restore());
        effects
    }

    fn focus_input(&mut self) -> Vec<Effect> {
        self.results_focused = false;
        let mut effects = self
            .close_button
            .as_mut()
            .map_or_else(Vec::new, |button| button.set_focused(false));
        effects.extend(self.input.set_focused(true));
        if !effects.contains(&Effect::SetFocus(self.input_id())) {
            effects.push(Effect::SetFocus(self.input_id()));
        }
        effects
    }

    fn handle_close_button(&mut self, event: &InputEvent) -> Vec<Effect> {
        let Some(button) = self.close_button.as_mut() else {
            return Vec::new();
        };
        let id = button.id();
        let mut effects = button.handle_event(event);
        if effects.contains(&Effect::SetFocus(id)) {
            self.results_focused = false;
            let mut blur = self.input.set_focused(false);
            blur.extend(effects);
            effects = blur;
        }
        if effects.contains(&Effect::Activated(id)) {
            effects.retain(|effect| *effect != Effect::Activated(id));
            effects.extend(self.close());
        }
        effects
    }

    fn query_changed(&mut self) {
        self.results_focused = false;
        let filtered = self.filtered_commands();
        let count = filtered.len();
        self.highlighted = filtered
            .iter()
            .find(|item| !item.disabled)
            .map(|item| item.id);
        let _ = self.results.scroll_to(0.0, 0.0);
        self.resize_results(self.results.viewport(), count);
        self.reveal_highlight();
    }

    /// Forward text editing, optionally using the host's hit-test geometry for a click or drag.
    pub fn edit_input(&mut self, edit: impl FnOnce(&mut TextInput) -> Vec<Effect>) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let left_results = std::mem::take(&mut self.results_focused);
        let mut effects = if self.input.is_focused() {
            Vec::new()
        } else {
            self.focus_input()
        };
        effects.extend(edit(&mut self.input));
        if effects
            .iter()
            .any(|effect| matches!(effect, Effect::TextChanged { .. }))
        {
            self.query_changed();
        }
        if left_results && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn configure_results(&mut self, viewport: Size, row_height: f64, row_stride: f64) {
        if self.results.viewport() != viewport
            || self.row_height != row_height
            || self.row_stride != row_stride
        {
            self.row_height = row_height;
            self.row_stride = row_stride;
            self.resize_results(viewport, self.filtered_commands().len());
            self.reveal_highlight();
        }
    }

    fn resize_results(&mut self, viewport: Size, count: usize) {
        let height = if count == 0 {
            0.0
        } else {
            (count - 1) as f64 * self.row_stride + self.row_height
        };
        let _ = self.results.set_sizes(
            viewport,
            Size {
                width: viewport.width,
                height,
            },
        );
    }

    pub fn results_scroll(&self) -> &ScrollModel {
        &self.results
    }

    pub fn results_hovered(&self) -> bool {
        self.results_hovered
    }

    pub fn is_scrollbar_dragging(&self) -> bool {
        self.scroll_drag.is_dragging()
    }

    pub fn owns_result(&self, target: NodeId) -> bool {
        Some(target) == self.listbox_id
            || Some(target) == self.scrollbar_id
            || self.commands.iter().any(|cmd| cmd.id == target)
    }

    fn result_is_visible(&self, index: usize) -> bool {
        self.row_stride <= 0.0 || {
            let y = index as f64 * self.row_stride;
            y + self.row_height > self.results.offset_y()
                && y < self.results.offset_y() + self.results.viewport().height
        }
    }

    fn clear_scrolled_highlight(&mut self) {
        if let Some(id) = self.highlighted
            && let Some(index) = self.filtered_commands().iter().position(|cmd| cmd.id == id)
            && !self.result_is_visible(index)
        {
            self.highlighted = None;
            self.results_focused = false;
        }
    }

    fn reveal_highlight(&mut self) {
        if self.row_stride > 0.0
            && let Some(id) = self.highlighted
            && let Some(index) = self.filtered_commands().iter().position(|cmd| cmd.id == id)
        {
            let _ = self.results.scroll_into_view(Rect {
                y: index as f64 * self.row_stride,
                height: self.row_height,
                ..Rect::default()
            });
        }
    }

    pub fn handle_scrollbar_event(
        &mut self,
        event: &InputEvent,
        thumb: Option<Rect>,
        track: Rect,
        min_thumb: f64,
    ) -> Option<Vec<Effect>> {
        let id = self.scrollbar_id?;
        if !self.is_open() {
            return None;
        }
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                position,
                target: Some(target),
            } if *target == id
                && let Some(thumb) = thumb =>
            {
                self.scroll_grab_y = position.y - thumb.y;
                let mut effects = self.press.cancel();
                effects.extend(self.scroll_drag.pointer_down(
                    PointerButton::Primary,
                    id,
                    *position,
                ));
                Some(effects)
            }
            InputEvent::PointerMoved { position, .. }
            | InputEvent::PointerUp {
                button: PointerButton::Primary,
                position,
                ..
            } if self.scroll_drag.is_dragging() => {
                let mut effects = self.results.scroll_vertical_thumb_to(
                    position.y - track.y - self.scroll_grab_y,
                    track.height,
                    min_thumb,
                );
                self.clear_scrolled_highlight();
                if matches!(event, InputEvent::PointerUp { .. }) {
                    effects.extend(self.scroll_drag.pointer_up(PointerButton::Primary));
                }
                Some(effects)
            }
            _ => None,
        }
    }

    fn move_highlight(&mut self, delta: isize) -> Vec<Effect> {
        let filtered = self.filtered_commands();
        let enabled: Vec<_> = filtered
            .iter()
            .enumerate()
            .filter(|(_, cmd)| !cmd.disabled)
            .collect();
        let next = if let Some(current) = self
            .highlighted
            .and_then(|id| enabled.iter().position(|(_, cmd)| cmd.id == id))
        {
            let index = (current as isize + delta).clamp(0, enabled.len() as isize - 1) as usize;
            enabled.get(index)
        } else if delta > 0 {
            enabled
                .iter()
                .find(|(index, _)| self.result_is_visible(*index))
                .or_else(|| enabled.first())
        } else {
            enabled
                .iter()
                .rev()
                .find(|(index, _)| self.result_is_visible(*index))
                .or_else(|| enabled.last())
        };
        self.highlighted = next.map(|(_, item)| item.id);
        self.results_focused = self.highlighted.is_some();
        self.reveal_highlight();
        vec![Effect::RequestRedraw]
    }

    fn run_command(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.commands.iter().any(|c| c.id == id && !c.disabled) {
            return Vec::new();
        }
        self.record_recent(id);
        let mut effects = vec![Effect::Activated(id)];
        effects.extend(self.close());
        effects
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        current_focus: Option<NodeId>,
    ) -> Vec<Effect> {
        if let InputEvent::KeyDown {
            key,
            repeat,
            modifiers,
        } = event
        {
            let mut shortcuts =
                self.shortcuts
                    .handle_key_down(key, *modifiers, *repeat, self.is_open(), now);
            if shortcuts.contains(&Effect::ShortcutTriggered(OPEN_SHORTCUT)) {
                shortcuts.extend(if self.is_open() {
                    self.close()
                } else {
                    self.open(current_focus)
                });
                return shortcuts;
            }
            if !self.is_open() {
                return shortcuts;
            }
        }
        if let InputEvent::TimerFired(id) = event {
            self.shortcuts.handle_timer(*id);
        }
        if !self.is_open() {
            return Vec::new();
        }
        let close_id = self.close_button().map(Button::id);
        let close_focused = self.close_button().is_some_and(Button::is_focused);
        let plain = |m: &KeyModifiers| !m.ctrl && !m.alt && !m.meta;
        match event {
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                ..
            } if plain(modifiers) => {
                if self.input.preedit().is_some() {
                    self.edit_input(|input| {
                        input.handle_event(
                            &InputEvent::ImePreedit {
                                text: String::new(),
                            },
                            now,
                        )
                    })
                } else {
                    self.close()
                }
            }
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if plain(modifiers) => {
                let mut effects = self.press.cancel();
                if let Some(id) = close_id
                    && !close_focused
                {
                    effects.extend(self.handle_close_button(&InputEvent::SemanticAction {
                        target: id,
                        action: SemanticAction::Focus,
                    }));
                } else {
                    effects.extend(self.focus_input());
                }
                effects
            }
            InputEvent::KeyDown {
                key: Key::Other | Key::F10 | Key::F11 | Key::F12,
                ..
            } => Vec::new(),
            InputEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            }
            | InputEvent::KeyUp {
                key: Key::Enter | Key::Space,
            } if close_focused => self.handle_close_button(event),
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if self.input.is_focused() && plain(modifiers) && !modifiers.shift => match key {
                Key::Enter if !*repeat && self.input.preedit().is_none() => self
                    .highlighted
                    .map_or_else(Vec::new, |id| self.run_command(id)),
                Key::Enter => Vec::new(),
                Key::ArrowDown | Key::ArrowUp | Key::PageDown | Key::PageUp => {
                    if self.input.preedit().is_some() {
                        return Vec::new();
                    }
                    let direction = if matches!(key, Key::ArrowDown | Key::PageDown) {
                        1
                    } else {
                        -1
                    };
                    let page = if matches!(key, Key::PageUp | Key::PageDown) {
                        if self.row_stride > 0.0 {
                            ((self.results.viewport().height + self.row_stride - self.row_height)
                                / self.row_stride)
                                .floor()
                                .max(1.0) as isize
                        } else {
                            self.commands.len().max(1) as isize
                        }
                    } else {
                        1
                    };
                    self.move_highlight(direction * page)
                }
                _ => self.edit_input(|input| input.handle_event(event, now)),
            },
            InputEvent::KeyDown {
                key: Key::Enter, ..
            } => Vec::new(),
            InputEvent::KeyDown {
                key: Key::Character(_) | Key::Space,
                modifiers,
                ..
            } if modifiers.alt => Vec::new(),
            InputEvent::KeyDown { .. } if self.input.is_focused() => {
                self.edit_input(|input| input.handle_event(event, now))
            }
            InputEvent::TimerFired(_) => self.input.handle_event(event, now),
            InputEvent::ImePreedit { .. } if self.input.is_focused() => {
                self.edit_input(|input| input.handle_event(event, now))
            }
            InputEvent::ImeCommit(text) if self.input.is_focused() => self.edit_input(|input| {
                input.handle_event(&InputEvent::ImeCommit(sanitize_single_line(text)), now)
            }),
            InputEvent::ClipboardPaste(text) if self.input.is_focused() => {
                self.edit_input(|input| {
                    input.handle_event(&InputEvent::ClipboardPaste(sanitize_single_line(text)), now)
                })
            }
            InputEvent::PointerWheel {
                delta_y,
                target: Some(target),
                ..
            } if self.owns_result(*target) => {
                let mut effects = self.press.cancel();
                effects.extend(self.results.scroll_by(0.0, -*delta_y));
                self.clear_scrolled_highlight();
                effects
            }
            InputEvent::PointerMoved { target, .. } => {
                let hovered = target.is_some_and(|id| self.owns_result(id));
                if self.results_hovered == hovered {
                    Vec::new()
                } else {
                    self.results_hovered = hovered;
                    vec![Effect::RequestRedraw]
                }
            }
            InputEvent::SemanticAction { target, action }
                if Some(*target) == close_id
                    && matches!(action, SemanticAction::Focus | SemanticAction::Click) =>
            {
                self.handle_close_button(event)
            }
            InputEvent::SemanticAction {
                target,
                action: SemanticAction::Focus,
            } if *target == self.input_id() || *target == self.palette_id => self.focus_input(),
            InputEvent::SemanticAction {
                target,
                action: SemanticAction::SetText(text),
            } if *target == self.input_id() || *target == self.palette_id => {
                let target = self.input_id();
                self.edit_input(|input| {
                    input.handle_event(
                        &InputEvent::SemanticAction {
                            target,
                            action: SemanticAction::SetText(sanitize_single_line(text)),
                        },
                        now,
                    )
                })
            }
            InputEvent::SemanticAction { target, action }
                if self
                    .filtered_commands()
                    .iter()
                    .any(|cmd| cmd.id == *target && !cmd.disabled) =>
            {
                match action {
                    SemanticAction::Click => self.run_command(*target),
                    SemanticAction::Focus => {
                        self.highlighted = Some(*target);
                        self.reveal_highlight();
                        let mut effects = self.focus_input();
                        self.results_focused = true;
                        effects.push(Effect::RequestRedraw);
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } if Some(*target) == self.scrollbar_id => {
                let y = match action {
                    SemanticAction::Increment => self.results.offset_y() + self.row_stride,
                    SemanticAction::Decrement => self.results.offset_y() - self.row_stride,
                    SemanticAction::SetValue(value) => *value,
                    _ => return Vec::new(),
                };
                let effects = self.results.scroll_to(0.0, y);
                self.clear_scrolled_highlight();
                effects
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(id),
                ..
            } if Some(*id) == close_id => self.handle_close_button(event),
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if *target == Some(self.backdrop_id) {
                    self.press.pointer_down(PointerButton::Primary, *target)
                } else if let Some(id) = target
                    && self
                        .filtered_commands()
                        .iter()
                        .any(|cmd| cmd.id == *id && !cmd.disabled)
                {
                    self.highlighted = Some(*id);
                    let mut effects = self.focus_input();
                    effects.extend(self.press.pointer_down(PointerButton::Primary, Some(*id)));
                    effects
                } else if target.is_some_and(|id| {
                    id == self.palette_id || id == self.input_id() || self.owns_result(id)
                }) {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus_input());
                    effects
                } else {
                    self.press.cancel()
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let mut effects = self.handle_close_button(event);
                let press = self.press.pointer_up(PointerButton::Primary, *target);
                effects.extend(
                    press
                        .iter()
                        .filter(|effect| **effect != Effect::Activated(self.backdrop_id))
                        .cloned(),
                );
                if let Some(id) = target
                    && press.contains(&Effect::Activated(*id))
                {
                    if *id == self.backdrop_id {
                        effects.extend(self.close());
                    } else if self
                        .filtered_commands()
                        .iter()
                        .any(|c| c.id == *id && !c.disabled)
                    {
                        self.record_recent(*id);
                        effects.extend(self.close());
                    }
                }
                effects
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                effects.extend(self.scroll_drag.cancel());
                effects.extend(self.input.handle_event(event, now));
                effects.extend(self.handle_close_button(event));
                effects
            }
            InputEvent::WindowFocused(true) => self.input.handle_event(event, now),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    fn key_down_for_command(key: Key) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn command_palette_opens_with_ctrl_k_filters_and_runs_command() {
        let mut palette = CommandPalette::new(
            NodeId(100),
            NodeId(101),
            vec![
                CommandItem {
                    id: NodeId(1),
                    label: "Toggle Dark Mode".into(),
                    keywords: vec!["theme".into(), "color".into()],
                    group: Some("Theme".into()),
                    disabled: false,
                },
                CommandItem {
                    id: NodeId(2),
                    label: "Open Settings".into(),
                    keywords: vec!["preferences".into()],
                    group: Some("General".into()),
                    disabled: false,
                },
            ],
            PlatformProfile::WindowsLinux,
            TimerId(10),
        );

        // Ctrl+K mở palette và ghi nhớ focus cũ (NodeId 55).
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("k".into()),
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
            Timestamp(10),
            Some(NodeId(55)),
        );
        assert!(palette.is_open());

        // Gõ "pref" -> khớp từ khóa "preferences" của "Open Settings"!
        for ch in ["p", "r", "e", "f"] {
            palette.handle_event(
                &InputEvent::KeyDown {
                    key: Key::Character(ch.into()),
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                Timestamp(20),
                None,
            );
        }
        assert_eq!(palette.filtered_commands().len(), 1);
        assert_eq!(palette.highlighted(), Some(NodeId(2)));

        // Enter -> chạy lệnh NodeId(2), đóng palette và trả focus về NodeId(55)!
        let effects = palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(30),
            None,
        );
        assert!(!palette.is_open());
        assert!(effects.contains(&Effect::Activated(NodeId(2))));
        assert!(effects.contains(&Effect::SetFocus(NodeId(55))));
        assert_eq!(palette.recent_commands(), &[NodeId(2)]);
    }

    #[test]
    fn command_palette_fuzzy_scoring_groups_and_recent_boost() {
        let mut palette = CommandPalette::new(
            NodeId(100),
            NodeId(101),
            vec![
                CommandItem::new(NodeId(1), "Configure Workspace Format").with_group("Settings"),
                CommandItem::new(NodeId(2), "Open File").with_group("File"),
                CommandItem::new(NodeId(3), "Open Folder").with_group("File"),
            ],
            PlatformProfile::WindowsLinux,
            TimerId(11),
        );
        palette.open(None);

        // Gõ "of" (viết tắt đầu từ): khớp "Open File" và "Open Folder" cao hơn "Configure Workspace Format"!
        for ch in ["o", "f"] {
            palette.handle_event(
                &InputEvent::KeyDown {
                    key: Key::Character(ch.into()),
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                Timestamp(10),
                None,
            );
        }
        let filtered: Vec<NodeId> = palette.filtered_commands().iter().map(|c| c.id).collect();
        assert_eq!(filtered[0], NodeId(2)); // "Open File" ngắn hơn và khớp đầu từ O + F
        assert_eq!(filtered[1], NodeId(3)); // "Open Folder"

        // Ghi nhận NodeId(3) vừa dùng -> recent boost đẩy "Open Folder" lên hạng 1!
        palette.record_recent(NodeId(3));
        let boosted: Vec<NodeId> = palette.filtered_commands().iter().map(|c| c.id).collect();
        assert_eq!(boosted[0], NodeId(3));

        // Gom nhóm theo `group`.
        let groups = palette.grouped_commands();
        assert_eq!(groups[0].0, Some("File"));
        assert_eq!(groups[0].1.len(), 2);
    }

    #[test]
    fn space_ime_paste_and_modifier_filtering_update_query() {
        let mut palette = CommandPalette::new(
            NodeId(100),
            NodeId(101),
            vec![
                CommandItem::new(NodeId(1), "Open File"),
                CommandItem::new(NodeId(2), "Open Folder"),
                CommandItem::new(NodeId(3), "Save Workspace"),
            ],
            PlatformProfile::WindowsLinux,
            TimerId(12),
        )
        .with_input_id(NodeId(102))
        .with_listbox_id(NodeId(103));

        let open_eff = palette.open(Some(NodeId(9)));
        assert!(open_eff.contains(&Effect::SetFocus(NodeId(102))));

        // Modified character/space keys do not add text. Ctrl+A can change selection.
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            for key in [Key::Character("a".into()), Key::Space] {
                let effects = palette.handle_event(
                    &InputEvent::KeyDown {
                        key,
                        repeat: false,
                        modifiers,
                    },
                    Timestamp(1),
                    None,
                );
                assert!(
                    !effects
                        .iter()
                        .any(|effect| matches!(effect, Effect::TextChanged { .. }))
                );
            }
        }
        assert!(palette.query().is_empty());

        // IME + Space + ClipboardPaste (with newlines sanitized to spaces)
        assert!(
            palette
                .handle_event(&InputEvent::ImeCommit("open".into()), Timestamp(3), None)
                .contains(&Effect::RequestRedraw)
        );
        assert!(
            palette
                .handle_event(&key_down_for_command(Key::Space), Timestamp(4), None)
                .contains(&Effect::RequestRedraw)
        );
        assert!(
            palette
                .handle_event(
                    &InputEvent::ClipboardPaste("fol\r\nder\n".into()),
                    Timestamp(5),
                    None
                )
                .contains(&Effect::RequestRedraw)
        );
        assert_eq!(palette.query(), "open fol der ");
        assert!(palette.filtered_commands().is_empty());
        assert_eq!(palette.highlighted(), None);

        // Backspace trims trailing space -> matches "Open Folder" again.
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::Backspace,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(6),
            None,
        );
        assert_eq!(palette.query(), "open fol der");

        // Shift+Character still types.
        palette.set_query("");
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("S".into()),
                repeat: false,
                modifiers: Modifiers {
                    shift: true,
                    ..Default::default()
                },
            },
            Timestamp(7),
            None,
        );
        assert_eq!(palette.query(), "S");
        assert_eq!(palette.highlighted(), Some(NodeId(3)));
    }

    #[test]
    fn navigation_skips_disabled_items_and_traps_tab_focus() {
        let mut palette = CommandPalette::new(
            NodeId(100),
            NodeId(101),
            vec![
                CommandItem::new(NodeId(1), "First Disabled").with_disabled(true),
                CommandItem::new(NodeId(2), "Alpha"),
                CommandItem::new(NodeId(3), "Blocked").with_disabled(true),
                CommandItem::new(NodeId(4), "Beta"),
                CommandItem::new(NodeId(5), "Last Disabled").with_disabled(true),
            ],
            PlatformProfile::WindowsLinux,
            TimerId(13),
        )
        .with_input_id(NodeId(102))
        .with_listbox_id(NodeId(103));

        palette.open(Some(NodeId(77)));
        assert_eq!(palette.highlighted(), Some(NodeId(2)));

        // ArrowDown skips disabled NodeId(3) -> lands on NodeId(4).
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(10),
            None,
        );
        assert_eq!(palette.highlighted(), Some(NodeId(4)));

        // ArrowUp skips disabled NodeId(3) -> back to NodeId(2).
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowUp,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(11),
            None,
        );
        assert_eq!(palette.highlighted(), Some(NodeId(2)));

        // PageDown reaches the last enabled (NodeId(4)), skipping disabled NodeId(5).
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::PageDown,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(12),
            None,
        );
        assert_eq!(palette.highlighted(), Some(NodeId(4)));

        // PageUp reaches the first enabled (NodeId(2)), skipping disabled NodeId(1).
        palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::PageUp,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(13),
            None,
        );
        assert_eq!(palette.highlighted(), Some(NodeId(2)));

        // Tab and Shift+Tab trap focus on input_id and cancel active pointer press.
        palette.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            Timestamp(14),
            None,
        );
        assert!(palette.is_pressed(NodeId(2)));
        let tab = palette.handle_event(
            &InputEvent::KeyDown {
                key: Key::Tab,
                repeat: false,
                modifiers: Modifiers {
                    shift: true,
                    ..Default::default()
                },
            },
            Timestamp(15),
            None,
        );
        assert!(!palette.is_pressed(NodeId(2)));
        assert!(tab.contains(&Effect::SetFocus(NodeId(102))));
        assert!(palette.is_open());
    }

    #[test]
    fn backdrop_drag_cancels_while_click_closes_and_semantic_actions_work() {
        let mut palette = CommandPalette::new(
            NodeId(100),
            NodeId(101),
            vec![
                CommandItem::new(NodeId(1), "Alpha"),
                CommandItem::new(NodeId(2), "Beta"),
                CommandItem::new(NodeId(3), "Disabled").with_disabled(true),
            ],
            PlatformProfile::WindowsLinux,
            TimerId(14),
        )
        .with_input_id(NodeId(102))
        .with_listbox_id(NodeId(103));

        palette.open(Some(NodeId(88)));

        // PointerDown on backdrop does NOT close on press; dragging onto panel cancels dismissal.
        palette.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(101)),
            },
            Timestamp(1),
            None,
        );
        assert!(palette.is_open());
        palette.handle_event(
            &InputEvent::PointerUp {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(100)),
            },
            Timestamp(2),
            None,
        );
        assert!(palette.is_open());

        // Clicking disabled item, input, or listbox keeps focus on input and stays open.
        for inner_target in [NodeId(100), NodeId(102), NodeId(103), NodeId(3)] {
            let eff = palette.handle_event(
                &InputEvent::PointerDown {
                    position: Default::default(),
                    button: PointerButton::Primary,
                    target: Some(inner_target),
                },
                Timestamp(3),
                None,
            );
            assert!(eff.contains(&Effect::SetFocus(NodeId(102))));
            assert!(palette.is_open());
        }

        // Window blur cancels pending backdrop press.
        palette.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(101)),
            },
            Timestamp(4),
            None,
        );
        palette.handle_event(&InputEvent::WindowFocused(false), Timestamp(5), None);
        palette.handle_event(
            &InputEvent::PointerUp {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(101)),
            },
            Timestamp(6),
            None,
        );
        assert!(palette.is_open());

        // Clean click on backdrop closes without Activated(backdrop) and restores focus.
        palette.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(101)),
            },
            Timestamp(7),
            None,
        );
        let close_eff = palette.handle_event(
            &InputEvent::PointerUp {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(101)),
            },
            Timestamp(8),
            None,
        );
        assert!(!palette.is_open());
        assert!(!close_eff.contains(&Effect::Activated(NodeId(101))));
        assert!(close_eff.contains(&Effect::SetFocus(NodeId(88))));

        // SemanticAction: Focus, SetText, disabled Click ignored, enabled Click activates.
        palette.open(Some(NodeId(88)));
        assert_eq!(
            palette.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(100),
                    action: SemanticAction::Focus,
                },
                Timestamp(9),
                None,
            ),
            vec![Effect::SetFocus(NodeId(102))]
        );
        palette.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(102),
                action: SemanticAction::SetText("be".into()),
            },
            Timestamp(10),
            None,
        );
        assert_eq!(palette.query(), "be");
        assert_eq!(palette.highlighted(), Some(NodeId(2)));
        assert!(
            palette
                .handle_event(
                    &InputEvent::SemanticAction {
                        target: NodeId(3),
                        action: SemanticAction::Click,
                    },
                    Timestamp(11),
                    None,
                )
                .is_empty()
        );
        let run_eff = palette.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Click,
            },
            Timestamp(12),
            None,
        );
        assert!(!palette.is_open());
        assert!(run_eff.contains(&Effect::Activated(NodeId(2))));
        assert!(run_eff.contains(&Effect::SetFocus(NodeId(88))));
        assert_eq!(palette.recent_commands(), &[NodeId(2)]);
    }
}
