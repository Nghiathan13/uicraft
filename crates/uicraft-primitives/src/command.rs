//! Primitive `CommandPalette`: Hộp lệnh nhanh (kiểu VS Code / Raycast / Linear `Cmd/Ctrl + K`).
//! Ghép `ShortcutRegistry` + `Disclosure` + `FocusRecovery` + `PressBehavior` + lọc từ khóa realtime!
//!
//! Spec: VS Code / Linear / `cmdk` Command Palette + WAI-ARIA APG Combobox

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, KeyChord, NodeId, PlatformProfile,
    PointerButton, PressBehavior, ShortcutBinding, ShortcutId, ShortcutRegistry, TimerId,
    Timestamp,
};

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
    commands: Vec<CommandItem>,
    recent: Vec<NodeId>,
    query: String,
    highlighted: Option<NodeId>,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    shortcuts: ShortcutRegistry,
    press: PressBehavior,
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
            commands,
            recent: Vec::new(),
            query: String::new(),
            highlighted: None,
            disclosure: Disclosure::new(palette_id, false),
            recovery: FocusRecovery::new(),
            shortcuts,
            press: PressBehavior::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn highlighted(&self) -> Option<NodeId> {
        self.highlighted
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
        let q = self.query.trim();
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
        self.query.clear();
        self.recovery.capture(return_focus_to);
        self.highlighted = self.first_enabled_filtered();
        self.disclosure.open()
    }

    pub fn close(&mut self) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        self.query.clear();
        self.highlighted = None;
        let mut effects = self.press.cancel();
        effects.extend(self.disclosure.close());
        effects.extend(self.recovery.restore());
        effects
    }

    fn first_enabled_filtered(&self) -> Option<NodeId> {
        self.filtered_commands()
            .into_iter()
            .find(|c| !c.disabled)
            .map(|c| c.id)
    }

    fn move_highlight(&mut self, delta: isize) -> Vec<Effect> {
        let enabled: Vec<NodeId> = self
            .filtered_commands()
            .into_iter()
            .filter(|c| !c.disabled)
            .map(|c| c.id)
            .collect();
        if enabled.is_empty() {
            self.highlighted = None;
            return Vec::new();
        }
        let next = match self
            .highlighted
            .and_then(|cur| enabled.iter().position(|&id| id == cur))
        {
            Some(idx) => {
                let n = enabled.len() as isize;
                enabled[(idx as isize + delta).rem_euclid(n) as usize]
            }
            None if delta >= 0 => enabled[0],
            None => *enabled.last().unwrap(),
        };
        self.highlighted = Some(next);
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
        match event {
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                // Kiểm tra phím tắt toàn cục Cmd/Ctrl + K để bật/tắt nhanh CommandPalette.
                let shortcut_effects =
                    self.shortcuts
                        .handle_key_down(key, *modifiers, *repeat, self.is_open(), now);
                if shortcut_effects.contains(&Effect::ShortcutTriggered(OPEN_SHORTCUT)) {
                    let mut effects = shortcut_effects;
                    if self.is_open() {
                        effects.extend(self.close());
                    } else {
                        effects.extend(self.open(current_focus));
                    }
                    return effects;
                }

                if !self.is_open() {
                    return shortcut_effects;
                }

                match key {
                    Key::Escape => self.close(),
                    Key::ArrowDown => self.move_highlight(1),
                    Key::ArrowUp => self.move_highlight(-1),
                    Key::Enter => {
                        if let Some(id) = self.highlighted {
                            self.run_command(id)
                        } else {
                            Vec::new()
                        }
                    }
                    Key::Backspace => {
                        self.query.pop();
                        self.highlighted = self.first_enabled_filtered();
                        vec![Effect::RequestRedraw]
                    }
                    Key::Character(text) => {
                        self.query.push_str(text);
                        self.highlighted = self.first_enabled_filtered();
                        vec![Effect::RequestRedraw]
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::PointerDown { button, target, .. }
                if self.is_open() && *button == PointerButton::Primary =>
            {
                if *target == Some(self.backdrop_id) {
                    self.close()
                } else if let Some(id) = *target
                    && self.commands.iter().any(|c| c.id == id && !c.disabled)
                {
                    self.highlighted = Some(id);
                    self.press.pointer_down(*button, Some(id))
                } else if *target == Some(self.palette_id) {
                    Vec::new()
                } else {
                    self.close()
                }
            }
            InputEvent::PointerUp { button, target, .. } if self.is_open() => {
                let mut effects = self.press.pointer_up(*button, *target);
                if let Some(id) = *target
                    && effects.contains(&Effect::Activated(id))
                {
                    self.record_recent(id);
                    effects.extend(self.close());
                }
                effects
            }
            InputEvent::TimerFired(id) => {
                self.shortcuts.handle_timer(*id);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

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
}
