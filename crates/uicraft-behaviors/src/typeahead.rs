//! Behavior `Typeahead`: Gõ ký tự liên tiếp để nhảy nhanh tới mục khớp tên trong danh sách.
//! Dùng `Timestamp` ảo + `Effect::ScheduleTimer` để hoàn toàn thuần logic và unit-test được trong 0ms.
//!
//! Spec: W3C WAI-ARIA APG Listbox / Menu Typeahead Character Search

use crate::{Effect, NodeId, TimerId, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeaheadItem {
    pub id: NodeId,
    pub label: String,
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeaheadMatch {
    pub matched: Option<NodeId>,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone)]
pub struct Typeahead {
    buffer: String,
    last_typed: Option<Timestamp>,
    timeout_ms: u64,
    timer_id: TimerId,
    menu_navigation: bool,
}

impl Typeahead {
    pub fn new(timer_id: TimerId, timeout_ms: u64) -> Self {
        Self {
            buffer: String::new(),
            last_typed: None,
            timeout_ms,
            timer_id,
            menu_navigation: false,
        }
    }

    pub fn query(&self) -> &str {
        &self.buffer
    }

    /// A menu searches past the focused item on a single key and includes disabled entries.
    pub fn with_menu_navigation(mut self) -> Self {
        self.menu_navigation = true;
        self
    }

    /// Xử lý một ký tự người dùng vừa gõ và tìm mục phù hợp trong `items`.
    pub fn handle_char(
        &mut self,
        text: &str,
        now: Timestamp,
        items: &[TypeaheadItem],
        current: Option<NodeId>,
    ) -> TypeaheadMatch {
        // Bỏ qua ký tự điều khiển hoặc chuỗi rỗng.
        if text.is_empty() || text.chars().all(char::is_control) {
            return TypeaheadMatch {
                matched: None,
                effects: Vec::new(),
            };
        }

        // Nếu quá timeout thì tự reset bộ đệm trước khi ghép ký tự mới.
        if let Some(last) = self.last_typed
            && now.elapsed_since(last) >= self.timeout_ms
        {
            self.buffer.clear();
        }

        // Không bắt đầu typeahead bằng dấu cách (để Space vẫn kích hoạt chọn mục).
        if self.buffer.is_empty() && text.trim().is_empty() {
            return TypeaheadMatch {
                matched: None,
                effects: Vec::new(),
            };
        }

        let normalized = text.to_lowercase();
        self.buffer.push_str(&normalized);
        self.last_typed = Some(now);

        // Chuẩn WAI-ARIA: nếu người dùng gõ lặp lại cùng 1 chữ cái (vd: "s", "s", "s")
        // thì quay vòng sang mục tiếp theo bắt đầu bằng chữ cái đó.
        let mut chars = self.buffer.chars();
        let all_same_char = chars
            .next()
            .is_some_and(|first| self.buffer.chars().count() > 1 && chars.all(|c| c == first));

        let matched = if all_same_char {
            let single: String = self.buffer.chars().take(1).collect();
            // Giữ buffer ở 1 ký tự để lần gõ tiếp theo vẫn tiếp tục quay vòng.
            self.buffer = single.clone();
            find_match(items, &single, current, true, self.menu_navigation)
        } else {
            let after_current = self.menu_navigation && self.buffer.chars().count() == 1;
            find_match(
                items,
                &self.buffer,
                current,
                after_current,
                self.menu_navigation,
            )
        };

        let effects = vec![
            Effect::ScheduleTimer {
                id: self.timer_id,
                delay_ms: self.timeout_ms,
            },
            Effect::RequestRedraw,
        ];

        TypeaheadMatch { matched, effects }
    }

    /// Được gọi khi Adapter báo bộ đếm thời gian hết hạn (zero-alloc ghi vào `out`).
    pub fn handle_timer_into(&mut self, id: TimerId, out: &mut Vec<Effect>) {
        if id != self.timer_id || self.buffer.is_empty() {
            return;
        }
        self.buffer.clear();
        self.last_typed = None;
        out.push(Effect::RequestRedraw);
    }

    /// Được gọi khi Adapter báo bộ đếm thời gian hết hạn.
    pub fn handle_timer(&mut self, id: TimerId) -> Vec<Effect> {
        let mut out = Vec::new();
        self.handle_timer_into(id, &mut out);
        out
    }

    /// Chủ động hủy bộ đệm (zero-alloc ghi vào `out`).
    pub fn reset_into(&mut self, out: &mut Vec<Effect>) {
        if self.buffer.is_empty() && self.last_typed.is_none() {
            return;
        }
        self.buffer.clear();
        self.last_typed = None;
        out.push(Effect::CancelTimer(self.timer_id));
        out.push(Effect::RequestRedraw);
    }

    /// Chủ động hủy bộ đệm (ví dụ khi người dùng chuyển sang nhấn phím mũi tên).
    pub fn reset(&mut self) -> Vec<Effect> {
        let mut out = Vec::new();
        self.reset_into(&mut out);
        out
    }
}

fn find_match(
    items: &[TypeaheadItem],
    prefix: &str,
    current: Option<NodeId>,
    after_current: bool,
    match_disabled: bool,
) -> Option<NodeId> {
    let len = items.len();
    if len == 0 {
        return None;
    }

    let start = match current.and_then(|cid| items.iter().position(|item| item.id == cid)) {
        Some(idx) if after_current => (idx + 1) % len,
        Some(idx) => idx,
        None => 0,
    };

    for offset in 0..len {
        let item = &items[(start + offset) % len];
        if (match_disabled || !item.disabled) && item.label.to_lowercase().starts_with(prefix) {
            return Some(item.id);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<TypeaheadItem> {
        vec![
            TypeaheadItem {
                id: NodeId(1),
                label: "General".into(),
                disabled: false,
            },
            TypeaheadItem {
                id: NodeId(2),
                label: "Security".into(),
                disabled: false,
            },
            TypeaheadItem {
                id: NodeId(3),
                label: "Settings".into(),
                disabled: true, // bị disable -> phải bỏ qua
            },
            TypeaheadItem {
                id: NodeId(4),
                label: "Storage".into(),
                disabled: false,
            },
        ]
    }

    #[test]
    fn matches_multi_char_prefix_and_resets_after_timeout() {
        let items = sample_items();
        let mut ta = Typeahead::new(TimerId(1), 500);

        // Gõ "s" lúc t=100ms -> khớp "Security"
        let r1 = ta.handle_char("s", Timestamp(100), &items, None);
        assert_eq!(r1.matched, Some(NodeId(2)));
        assert_eq!(ta.query(), "s");
        assert!(r1.effects.contains(&Effect::ScheduleTimer {
            id: TimerId(1),
            delay_ms: 500
        }));

        // Gõ tiếp "t" lúc t=250ms -> buffer = "st" -> khớp "Storage"
        let r2 = ta.handle_char("t", Timestamp(250), &items, r1.matched);
        assert_eq!(r2.matched, Some(NodeId(4)));
        assert_eq!(ta.query(), "st");

        // Hết giờ -> buffer rỗng
        let timer_effects = ta.handle_timer(TimerId(1));
        assert_eq!(timer_effects, vec![Effect::RequestRedraw]);
        assert_eq!(ta.query(), "");

        // Gõ "g" lúc t=900ms -> khớp "General"
        let r3 = ta.handle_char("g", Timestamp(900), &items, r2.matched);
        assert_eq!(r3.matched, Some(NodeId(1)));
    }

    #[test]
    fn repeated_same_letter_cycles_and_skips_disabled() {
        let items = sample_items();
        let mut ta = Typeahead::new(TimerId(1), 500);

        let r1 = ta.handle_char("s", Timestamp(100), &items, None);
        assert_eq!(r1.matched, Some(NodeId(2))); // Security

        // Gõ "s" lần 2 -> bỏ qua Settings (disabled), nhảy thẳng tới Storage!
        let r2 = ta.handle_char("s", Timestamp(200), &items, r1.matched);
        assert_eq!(r2.matched, Some(NodeId(4))); // Storage

        // Gõ "s" lần 3 -> vòng lại Security
        let r3 = ta.handle_char("s", Timestamp(300), &items, r2.matched);
        assert_eq!(r3.matched, Some(NodeId(2))); // Security
    }

    #[test]
    fn ignores_leading_space_and_resets_via_timestamp_or_explicit_reset() {
        let items = sample_items();
        let mut ta = Typeahead::new(TimerId(9), 500);

        // Dấu cách lúc buffer rỗng không kích hoạt typeahead.
        let space = ta.handle_char(" ", Timestamp(100), &items, None);
        assert!(space.matched.is_none());
        assert!(space.effects.is_empty());

        // Gõ ký tự không khớp mục nào.
        let miss = ta.handle_char("z", Timestamp(100), &items, None);
        assert_eq!(miss.matched, None);
        assert_eq!(ta.query(), "z");

        // Dù TimerFired chưa tới, quá 500ms theo Timestamp vẫn tự reset buffer.
        let after_timeout = ta.handle_char("g", Timestamp(650), &items, None);
        assert_eq!(after_timeout.matched, Some(NodeId(1)));
        assert_eq!(ta.query(), "g");

        // Gọi reset() chủ động phải phát CancelTimer.
        let reset_effects = ta.reset();
        assert!(reset_effects.contains(&Effect::CancelTimer(TimerId(9))));
        assert_eq!(ta.query(), "");
    }
}
