//! Behavior `RovingFocus`: Di chuyển focus giữa một danh sách mục bằng phím mũi tên, Home, End.
//! Dùng chung cho Toolbar, Tabs, Menu, RadioGroup, Listbox...
//!
//! Spec: W3C WAI-ARIA APG Roving Tabindex Pattern

use crate::{Effect, Key, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusItem {
    pub id: NodeId,
    pub disabled: bool,
}

impl FocusItem {
    pub fn enabled(id: NodeId) -> Self {
        Self {
            id,
            disabled: false,
        }
    }

    pub fn disabled(id: NodeId) -> Self {
        Self { id, disabled: true }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RovingFocusOptions {
    pub orientation: Orientation,
    /// Nếu `true`, đi quá mục cuối sẽ vòng lại mục đầu (và ngược lại).
    pub loop_navigation: bool,
}

impl Default for RovingFocusOptions {
    fn default() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            loop_navigation: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RovingFocus {
    items: Vec<FocusItem>,
    options: RovingFocusOptions,
    focused: Option<NodeId>,
}

impl RovingFocus {
    pub fn new(items: Vec<FocusItem>, options: RovingFocusOptions) -> Self {
        Self {
            items,
            options,
            focused: None,
        }
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn set_loop_navigation(&mut self, loop_navigation: bool) {
        self.options.loop_navigation = loop_navigation;
    }

    /// Đặt mục focus và ghi `Effect` vào buffer `out` tái sử dụng (0 heap alloc).
    pub fn set_focused_into(&mut self, target: Option<NodeId>, out: &mut Vec<Effect>) {
        let valid = target.filter(|id| self.is_enabled(*id));
        if self.focused == valid {
            return;
        }
        self.focused = valid;
        match valid {
            Some(id) => {
                out.push(Effect::SetFocus(id));
                out.push(Effect::RequestRedraw);
            }
            None => {
                out.push(Effect::ClearFocus);
                out.push(Effect::RequestRedraw);
            }
        }
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let mut out = Vec::new();
        self.set_focused_into(target, &mut out);
        out
    }

    /// Xử lý phím điều hướng và ghi `Effect` vào buffer `out` tái sử dụng (0 heap alloc).
    pub fn handle_key_down_into(&mut self, key: &Key, out: &mut Vec<Effect>) {
        let next = match (self.options.orientation, key) {
            (Orientation::Horizontal, Key::ArrowRight)
            | (Orientation::Vertical, Key::ArrowDown) => self.step(1),
            (Orientation::Horizontal, Key::ArrowLeft) | (Orientation::Vertical, Key::ArrowUp) => {
                self.step(-1)
            }
            (_, Key::Home) => self.first_enabled(),
            (_, Key::End) => self.last_enabled(),
            _ => return,
        };

        if let Some(target) = next {
            self.set_focused_into(Some(target), out);
        }
    }

    /// Xử lý phím bấm điều hướng và trả về `Effect` tương ứng.
    pub fn handle_key_down(&mut self, key: &Key) -> Vec<Effect> {
        let mut out = Vec::new();
        self.handle_key_down_into(key, &mut out);
        out
    }

    fn is_enabled(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    fn first_enabled(&self) -> Option<NodeId> {
        self.items.iter().find(|i| !i.disabled).map(|i| i.id)
    }

    fn last_enabled(&self) -> Option<NodeId> {
        self.items.iter().rev().find(|i| !i.disabled).map(|i| i.id)
    }

    fn step(&self, delta: isize) -> Option<NodeId> {
        let len = self.items.len();
        if len == 0 {
            return None;
        }

        // Nếu chưa focus mục nào: đi tới sẽ chọn mục đầu, đi lùi sẽ chọn mục cuối.
        let Some(current_id) = self.focused else {
            return if delta > 0 {
                self.first_enabled()
            } else {
                self.last_enabled()
            };
        };

        let Some(start) = self.items.iter().position(|i| i.id == current_id) else {
            return self.first_enabled();
        };

        let mut index = start as isize;
        for _ in 0..len {
            index += delta;
            if index < 0 || index >= len as isize {
                if self.options.loop_navigation {
                    index = index.rem_euclid(len as isize);
                } else {
                    return None;
                }
            }

            let candidate = self.items[index as usize];
            if !candidate.disabled {
                return Some(candidate.id);
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_and_loops_skipping_disabled() {
        let mut rf = RovingFocus::new(
            vec![
                FocusItem::enabled(NodeId(1)),
                FocusItem::disabled(NodeId(2)),
                FocusItem::enabled(NodeId(3)),
            ],
            RovingFocusOptions {
                orientation: Orientation::Horizontal,
                loop_navigation: true,
            },
        );

        assert_eq!(
            rf.handle_key_down(&Key::ArrowRight),
            vec![Effect::SetFocus(NodeId(1)), Effect::RequestRedraw]
        );
        // Nhảy qua NodeId(2) bị disable sang thẳng NodeId(3).
        assert_eq!(
            rf.handle_key_down(&Key::ArrowRight),
            vec![Effect::SetFocus(NodeId(3)), Effect::RequestRedraw]
        );
        // Vòng lại NodeId(1).
        assert_eq!(
            rf.handle_key_down(&Key::ArrowRight),
            vec![Effect::SetFocus(NodeId(1)), Effect::RequestRedraw]
        );
        // End nhảy về NodeId(3).
        assert_eq!(
            rf.handle_key_down(&Key::End),
            vec![Effect::SetFocus(NodeId(3)), Effect::RequestRedraw]
        );
    }

    #[test]
    fn respects_no_loop_option() {
        let mut rf = RovingFocus::new(
            vec![FocusItem::enabled(NodeId(1)), FocusItem::enabled(NodeId(2))],
            RovingFocusOptions {
                orientation: Orientation::Horizontal,
                loop_navigation: false,
            },
        );

        rf.set_focused(Some(NodeId(2)));
        assert!(rf.handle_key_down(&Key::ArrowRight).is_empty());
        assert_eq!(rf.focused(), Some(NodeId(2)));
    }

    #[test]
    fn handles_empty_and_all_disabled_gracefully() {
        let mut empty = RovingFocus::new(vec![], RovingFocusOptions::default());
        assert!(empty.handle_key_down(&Key::ArrowRight).is_empty());
        assert!(empty.handle_key_down(&Key::Home).is_empty());
        assert_eq!(empty.focused(), None);

        let mut all_disabled = RovingFocus::new(
            vec![
                FocusItem::disabled(NodeId(1)),
                FocusItem::disabled(NodeId(2)),
            ],
            RovingFocusOptions::default(),
        );
        assert!(all_disabled.handle_key_down(&Key::ArrowRight).is_empty());
        assert!(all_disabled.set_focused(Some(NodeId(1))).is_empty());
        assert_eq!(all_disabled.focused(), None);
    }

    #[test]
    fn vertical_orientation_and_home_end_skip_disabled_edges() {
        let mut rf = RovingFocus::new(
            vec![
                FocusItem::disabled(NodeId(1)),
                FocusItem::enabled(NodeId(2)),
                FocusItem::enabled(NodeId(3)),
                FocusItem::disabled(NodeId(4)),
            ],
            RovingFocusOptions {
                orientation: Orientation::Vertical,
                loop_navigation: true,
            },
        );

        // Ngang không có tác dụng khi Orientation::Vertical.
        assert!(rf.handle_key_down(&Key::ArrowRight).is_empty());

        // Home nhảy vào mục enabled đầu tiên (2), End nhảy vào mục enabled cuối (3).
        rf.handle_key_down(&Key::Home);
        assert_eq!(rf.focused(), Some(NodeId(2)));
        rf.handle_key_down(&Key::ArrowDown);
        assert_eq!(rf.focused(), Some(NodeId(3)));
        rf.handle_key_down(&Key::ArrowUp);
        assert_eq!(rf.focused(), Some(NodeId(2)));
        rf.handle_key_down(&Key::End);
        assert_eq!(rf.focused(), Some(NodeId(3)));
    }
}
