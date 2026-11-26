//! Behavior `FocusTrap`: Khóa vòng điều hướng `Tab` / `Shift+Tab` bên trong một phạm vi (vd: Modal Dialog).
//! Khi người dùng nhấn `Tab` ở phần tử cuối cùng sẽ vòng lại phần tử đầu tiên (và ngược lại với `Shift+Tab`),
//! tuyệt đối không để focus thoát ra nền phía sau.
//!
//! Spec: W3C WAI-ARIA APG Dialog (Modal) Focus Containment

use crate::{Effect, FocusItem, NodeId};

#[derive(Debug, Clone)]
pub struct FocusTrap {
    items: Vec<FocusItem>,
    active: bool,
    focused: Option<NodeId>,
}

impl FocusTrap {
    pub fn new(items: Vec<FocusItem>) -> Self {
        Self {
            items,
            active: false,
            focused: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    /// Kích hoạt bẫy focus và đưa focus vào phần tử đầu tiên bên trong.
    pub fn activate(&mut self) -> Vec<Effect> {
        self.active = true;
        let first = self.items.iter().find(|i| !i.disabled).map(|i| i.id);
        self.focused = first;
        match first {
            Some(id) => vec![Effect::SetFocus(id), Effect::RequestRedraw],
            None => Vec::new(),
        }
    }

    pub fn deactivate(&mut self) -> Vec<Effect> {
        self.active = false;
        self.focused = None;
        vec![Effect::RequestRedraw]
    }

    /// Chỉ cho phép focus các phần tử nằm bên trong trap.
    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if !self.active {
            return Vec::new();
        }
        let Some(id) = target.filter(|id| self.contains(*id)) else {
            return Vec::new();
        };
        if self.focused == Some(id) {
            return Vec::new();
        }
        self.focused = Some(id);
        vec![Effect::SetFocus(id), Effect::RequestRedraw]
    }

    /// Xử lý `Tab` (`shift = false`) và `Shift+Tab` (`shift = true`) quay vòng khép kín.
    pub fn handle_tab(&mut self, shift: bool) -> Vec<Effect> {
        if !self.active {
            return Vec::new();
        }
        let enabled: Vec<NodeId> = self
            .items
            .iter()
            .filter(|i| !i.disabled)
            .map(|i| i.id)
            .collect();
        if enabled.is_empty() {
            return Vec::new();
        }

        let next = match self
            .focused
            .and_then(|cur| enabled.iter().position(|&id| id == cur))
        {
            Some(idx) if shift => enabled[(idx + enabled.len() - 1) % enabled.len()],
            Some(idx) => enabled[(idx + 1) % enabled.len()],
            None if shift => *enabled.last().unwrap(),
            None => enabled[0],
        };

        self.focused = Some(next);
        vec![Effect::SetFocus(next), Effect::RequestRedraw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traps_tab_and_shift_tab_within_enabled_items() {
        let mut trap = FocusTrap::new(vec![
            FocusItem::enabled(NodeId(10)),
            FocusItem::disabled(NodeId(11)),
            FocusItem::enabled(NodeId(12)),
        ]);

        assert_eq!(
            trap.activate(),
            vec![Effect::SetFocus(NodeId(10)), Effect::RequestRedraw]
        );

        // Tab -> bỏ qua 11 (disabled) nhảy sang 12.
        assert_eq!(
            trap.handle_tab(false),
            vec![Effect::SetFocus(NodeId(12)), Effect::RequestRedraw]
        );
        // Tab lần nữa -> vòng lại 10 (không thoát ra ngoài!).
        assert_eq!(
            trap.handle_tab(false),
            vec![Effect::SetFocus(NodeId(10)), Effect::RequestRedraw]
        );
        // Shift+Tab -> vòng ngược về 12.
        assert_eq!(
            trap.handle_tab(true),
            vec![Effect::SetFocus(NodeId(12)), Effect::RequestRedraw]
        );
    }

    #[test]
    fn rejects_external_focus_and_ignores_tab_when_inactive() {
        let mut trap = FocusTrap::new(vec![FocusItem::enabled(NodeId(10))]);
        assert!(trap.handle_tab(false).is_empty());

        trap.activate();
        // NodeId(99) nằm ngoài trap -> từ chối, giữ nguyên focus NodeId(10).
        assert!(trap.set_focused(Some(NodeId(99))).is_empty());
        assert_eq!(trap.focused(), Some(NodeId(10)));

        trap.deactivate();
        assert!(!trap.is_active());
        assert_eq!(trap.focused(), None);
    }
}
