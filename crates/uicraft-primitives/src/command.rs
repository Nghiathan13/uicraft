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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandItem {
    pub id: NodeId,
    pub label: String,
    pub keywords: Vec<String>,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct CommandPalette {
    pub(crate) palette_id: NodeId,
    backdrop_id: NodeId,
    commands: Vec<CommandItem>,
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

    pub fn filtered_commands(&self) -> Vec<&CommandItem> {
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return self.commands.iter().collect();
        }
        self.commands
            .iter()
            .filter(|cmd| {
                cmd.label.to_lowercase().contains(&q)
                    || cmd.keywords.iter().any(|kw| kw.to_lowercase().contains(&q))
            })
            .collect()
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
                    disabled: false,
                },
                CommandItem {
                    id: NodeId(2),
                    label: "Open Settings".into(),
                    keywords: vec!["preferences".into()],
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
    }
}
