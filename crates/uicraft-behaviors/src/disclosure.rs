//! Behavior `Disclosure`: Quản lý trạng thái mở/đóng (open/close).
//! Dùng chung cho Dropdown, Select, Popover, Dialog, Accordion, Collapsible, Tooltip...
//!
//! Spec: W3C WAI-ARIA APG Disclosure Pattern

use crate::{Effect, NodeId};

#[derive(Debug, Clone)]
pub struct Disclosure {
    target: NodeId,
    open: bool,
}

impl Disclosure {
    pub fn new(target: NodeId, initial_open: bool) -> Self {
        Self {
            target,
            open: initial_open,
        }
    }

    pub fn target(&self) -> NodeId {
        self.target
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) -> Vec<Effect> {
        self.set_open(true)
    }

    pub fn close(&mut self) -> Vec<Effect> {
        self.set_open(false)
    }

    pub fn toggle(&mut self) -> Vec<Effect> {
        self.set_open(!self.open)
    }

    pub fn set_open(&mut self, next: bool) -> Vec<Effect> {
        if self.open == next {
            return Vec::new();
        }
        self.open = next;
        vec![
            Effect::OpenChanged {
                target: self.target,
                open: next,
            },
            Effect::RequestRedraw,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disclosure_emits_only_on_change() {
        let mut d = Disclosure::new(NodeId(10), false);
        assert!(d.close().is_empty());

        let effects = d.open();
        assert!(d.is_open());
        assert_eq!(
            effects,
            vec![
                Effect::OpenChanged {
                    target: NodeId(10),
                    open: true
                },
                Effect::RequestRedraw
            ]
        );
        assert!(d.open().is_empty());
    }
}
