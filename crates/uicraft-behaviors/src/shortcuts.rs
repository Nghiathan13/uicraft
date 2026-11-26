//! Behavior `ShortcutRegistry`: Đăng ký phím tắt toàn cục & theo chuỗi (chord sequence, vd `g` rồi `i`).
//! Hỗ trợ chuẩn đa nền tảng qua `PlatformProfile` (`Cmd` trên macOS vs `Ctrl` trên Windows/Linux)
//! và tự tránh kích hoạt nhầm khi người dùng đang gõ trong ô nhập văn bản.
//!
//! Spec: Apple macOS HIG / Windows Keybinding + VS Code Chord Sequences

use crate::{Effect, Key, Modifiers, TimerId, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShortcutId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformProfile {
    MacOs,
    WindowsLinux,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    pub key: Key,
    /// Phím chính của hệ điều hành: `Cmd` (meta) trên macOS, `Ctrl` trên Windows/Linux.
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

impl KeyChord {
    pub fn plain(key: Key) -> Self {
        Self {
            key,
            primary: false,
            shift: false,
            alt: false,
        }
    }

    pub fn primary(key: Key) -> Self {
        Self {
            key,
            primary: true,
            shift: false,
            alt: false,
        }
    }

    pub fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }

    pub fn matches(&self, key: &Key, modifiers: Modifiers, platform: PlatformProfile) -> bool {
        let key_eq = match (&self.key, key) {
            (Key::Character(a), Key::Character(b)) => a.eq_ignore_ascii_case(b),
            (a, b) => a == b,
        };
        if !key_eq {
            return false;
        }

        let (primary_down, other_mod_down) = match platform {
            PlatformProfile::MacOs => (modifiers.meta, modifiers.ctrl),
            PlatformProfile::WindowsLinux => (modifiers.ctrl, modifiers.meta),
        };

        primary_down == self.primary
            && !other_mod_down
            && modifiers.shift == self.shift
            && modifiers.alt == self.alt
    }
}

#[derive(Debug, Clone)]
pub struct ShortcutBinding {
    pub id: ShortcutId,
    pub sequence: Vec<KeyChord>,
    /// Nếu `false`, phím tắt bị bỏ qua khi người dùng đang gõ trong ô văn bản (`TextInput`).
    pub allow_in_text_input: bool,
}

#[derive(Debug, Clone)]
pub struct ShortcutRegistry {
    platform: PlatformProfile,
    bindings: Vec<ShortcutBinding>,
    pending: Vec<(Key, Modifiers)>,
    last_chord_at: Option<Timestamp>,
    sequence_timeout_ms: u64,
    timer_id: TimerId,
}

impl ShortcutRegistry {
    pub fn new(platform: PlatformProfile, timer_id: TimerId) -> Self {
        Self {
            platform,
            bindings: Vec::new(),
            pending: Vec::new(),
            last_chord_at: None,
            sequence_timeout_ms: 800,
            timer_id,
        }
    }

    pub fn register(&mut self, binding: ShortcutBinding) {
        if !binding.sequence.is_empty() {
            self.bindings.push(binding);
        }
    }

    pub fn handle_key_down(
        &mut self,
        key: &Key,
        modifiers: Modifiers,
        repeat: bool,
        in_text_input: bool,
        now: Timestamp,
    ) -> Vec<Effect> {
        if repeat {
            return Vec::new();
        }

        if let Some(last) = self.last_chord_at
            && now.elapsed_since(last) >= self.sequence_timeout_ms
        {
            self.pending.clear();
        }

        self.pending.push((key.clone(), modifiers));
        self.last_chord_at = Some(now);

        let mut exact_match = None;
        let mut has_longer_prefix = false;

        for binding in &self.bindings {
            if in_text_input && !binding.allow_in_text_input {
                continue;
            }
            if binding.sequence.len() < self.pending.len() {
                continue;
            }

            let matches_prefix = self
                .pending
                .iter()
                .zip(binding.sequence.iter())
                .all(|((k, m), chord)| chord.matches(k, *m, self.platform));
            if !matches_prefix {
                continue;
            }

            if binding.sequence.len() == self.pending.len() {
                exact_match = Some(binding.id);
            } else {
                has_longer_prefix = true;
            }
        }

        if let Some(id) = exact_match {
            self.pending.clear();
            self.last_chord_at = None;
            return vec![
                Effect::CancelTimer(self.timer_id),
                Effect::ShortcutTriggered(id),
            ];
        }

        if has_longer_prefix {
            return vec![Effect::ScheduleTimer {
                id: self.timer_id,
                delay_ms: self.sequence_timeout_ms,
            }];
        }

        // Không khớp chuỗi nào -> xóa bộ đệm.
        self.pending.clear();
        self.last_chord_at = None;
        Vec::new()
    }

    pub fn handle_timer(&mut self, id: TimerId) {
        if id == self.timer_id {
            self.pending.clear();
            self.last_chord_at = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_platform_primary_modifier_and_text_input_guard() {
        let mut mac = ShortcutRegistry::new(PlatformProfile::MacOs, TimerId(1));
        mac.register(ShortcutBinding {
            id: ShortcutId(1),
            sequence: vec![KeyChord::primary(Key::Character("k".into()))],
            allow_in_text_input: true,
        });
        mac.register(ShortcutBinding {
            id: ShortcutId(2),
            sequence: vec![KeyChord::plain(Key::Character("?".into()))],
            allow_in_text_input: false,
        });

        // Trên macOS, Ctrl+K KHÔNG khớp Cmd+K.
        assert!(
            mac.handle_key_down(
                &Key::Character("k".into()),
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
                false,
                false,
                Timestamp(10),
            )
            .is_empty()
        );

        // Cmd+K khớp kể cả khi đang trong text input (`allow_in_text_input: true`).
        let hit = mac.handle_key_down(
            &Key::Character("K".into()),
            Modifiers {
                meta: true,
                ..Default::default()
            },
            false,
            true,
            Timestamp(20),
        );
        assert!(hit.contains(&Effect::ShortcutTriggered(ShortcutId(1))));

        // Phím "?" bị chặn khi đang gõ trong text input.
        assert!(
            mac.handle_key_down(
                &Key::Character("?".into()),
                Modifiers::default(),
                false,
                true,
                Timestamp(30),
            )
            .is_empty()
        );
    }

    #[test]
    fn supports_multi_chord_sequence_with_timeout() {
        let mut reg = ShortcutRegistry::new(PlatformProfile::WindowsLinux, TimerId(5));
        reg.register(ShortcutBinding {
            id: ShortcutId(99),
            sequence: vec![
                KeyChord::plain(Key::Character("g".into())),
                KeyChord::plain(Key::Character("i".into())),
            ],
            allow_in_text_input: false,
        });

        // Gõ 'g' -> đặt timer chờ ký tự tiếp theo.
        let e1 = reg.handle_key_down(
            &Key::Character("g".into()),
            Modifiers::default(),
            false,
            false,
            Timestamp(100),
        );
        assert!(e1.contains(&Effect::ScheduleTimer {
            id: TimerId(5),
            delay_ms: 800
        }));

        // Gõ 'i' trong hạn -> kích hoạt ShortcutId(99)!
        let e2 = reg.handle_key_down(
            &Key::Character("i".into()),
            Modifiers::default(),
            false,
            false,
            Timestamp(300),
        );
        assert!(e2.contains(&Effect::ShortcutTriggered(ShortcutId(99))));

        // Quá hạn 800ms -> 'g' cũ bị bỏ, gõ 'i' một mình không kích hoạt.
        reg.handle_key_down(
            &Key::Character("g".into()),
            Modifiers::default(),
            false,
            false,
            Timestamp(1000),
        );
        assert!(
            reg.handle_key_down(
                &Key::Character("i".into()),
                Modifiers::default(),
                false,
                false,
                Timestamp(2000),
            )
            .is_empty()
        );
    }
}
