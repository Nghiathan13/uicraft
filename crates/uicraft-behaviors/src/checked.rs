//! Behavior `CheckedState` & `ToggleBehavior`: Quản lý trạng thái bật/tắt 2 hoặc 3 nấc
//! (`Unchecked`, `Checked`, `Indeterminate`). Dùng cho Checkbox, Switch, ToggleButton, TreeChecked...
//!
//! Spec: W3C WAI-ARIA 1.2 (`aria-checked` two-state and tri-state indeterminate toggle)

use crate::{Effect, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckedState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

impl CheckedState {
    pub fn is_checked(self) -> bool {
        self == Self::Checked
    }

    pub fn is_indeterminate(self) -> bool {
        self == Self::Indeterminate
    }
}

#[derive(Debug, Clone)]
pub struct ToggleBehavior {
    target: NodeId,
    state: CheckedState,
}

impl ToggleBehavior {
    pub fn new(target: NodeId, initial: CheckedState) -> Self {
        Self {
            target,
            state: initial,
        }
    }

    pub fn state(&self) -> CheckedState {
        self.state
    }

    pub fn is_checked(&self) -> bool {
        self.state.is_checked()
    }

    /// Đảo trạng thái: `Checked` -> `Unchecked`; `Unchecked` hoặc `Indeterminate` -> `Checked`.
    pub fn toggle(&mut self) -> Vec<Effect> {
        let next = match self.state {
            CheckedState::Checked => CheckedState::Unchecked,
            CheckedState::Unchecked | CheckedState::Indeterminate => CheckedState::Checked,
        };
        self.set(next)
    }

    pub fn set(&mut self, next: CheckedState) -> Vec<Effect> {
        if self.state == next {
            return Vec::new();
        }
        self.state = next;
        vec![
            Effect::CheckedChanged {
                target: self.target,
                state: next,
            },
            Effect::RequestRedraw,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_checked_unchecked_and_indeterminate() {
        let mut toggle = ToggleBehavior::new(NodeId(1), CheckedState::Indeterminate);
        assert!(toggle.state().is_indeterminate());

        // Indeterminate -> Checked.
        let e1 = toggle.toggle();
        assert_eq!(toggle.state(), CheckedState::Checked);
        assert!(e1.contains(&Effect::CheckedChanged {
            target: NodeId(1),
            state: CheckedState::Checked
        }));

        // Checked -> Unchecked.
        let e2 = toggle.toggle();
        assert_eq!(toggle.state(), CheckedState::Unchecked);
        assert!(e2.contains(&Effect::CheckedChanged {
            target: NodeId(1),
            state: CheckedState::Unchecked
        }));

        // Đặt lại cùng giá trị -> không phát Effect dư thừa.
        assert!(toggle.set(CheckedState::Unchecked).is_empty());
    }
}
