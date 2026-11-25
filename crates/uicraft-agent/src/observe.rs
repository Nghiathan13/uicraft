//! **Agent Observation (`observe` / Incremental Snapshot Diff)** — tương đương `page/observe`
//! của `vercel-labs/ui`, thuần Rust & 0 dependency mới.
//!
//! Thay vì gửi lại toàn bộ `AgentSnapshot` (hàng nghìn byte) sau mỗi thao tác hoặc timer tick,
//! [`AgentObserver`] đối chiếu khung hình hiện tại với lần chụp trước và chỉ trả về [`SnapshotDelta`]
//! cực gọn (`added`, `removed`, `updated`, `focused_changed`, `live_announcements`, hoặc `unchanged: true`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uicraft_behaviors::SemanticsTree;

use crate::{
    AgentComponent, AgentError, AgentRange, AgentSnapshot, AgentTarget, snapshot, snapshot_tree,
};

fn is_false(v: &bool) -> bool {
    !*v
}

/// Tập các trường vừa thay đổi trên một `AgentComponent` đang tồn tại (chỉ serialize trường đổi).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentDelta {
    #[serde(rename = "ref")]
    pub ref_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<Option<bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<Option<bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Option<AgentRange>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invalid: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Option<usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<String>>,
}

impl ComponentDelta {
    fn diff(prev: &AgentComponent, next: &AgentComponent) -> Option<Self> {
        let mut d = Self {
            ref_id: next.ref_id.clone(),
            role: None,
            label: None,
            focused: None,
            disabled: None,
            checked: None,
            pressed: None,
            selected: None,
            expanded: None,
            value: None,
            range: None,
            required: None,
            read_only: None,
            invalid: None,
            live: None,
            level: None,
            modal: None,
            confirm: None,
            actions: None,
        };
        let mut any = false;

        if prev.role != next.role {
            d.role = Some(next.role.clone());
            any = true;
        }
        if prev.label != next.label {
            d.label = Some(next.label.clone());
            any = true;
        }
        if prev.focused != next.focused {
            d.focused = Some(next.focused);
            any = true;
        }
        if prev.disabled != next.disabled {
            d.disabled = Some(next.disabled);
            any = true;
        }
        if prev.checked != next.checked {
            d.checked = Some(next.checked.clone());
            any = true;
        }
        if prev.pressed != next.pressed {
            d.pressed = Some(next.pressed.clone());
            any = true;
        }
        if prev.selected != next.selected {
            d.selected = Some(next.selected);
            any = true;
        }
        if prev.expanded != next.expanded {
            d.expanded = Some(next.expanded);
            any = true;
        }
        if prev.value != next.value {
            d.value = Some(next.value.clone());
            any = true;
        }
        if prev.range != next.range {
            d.range = Some(next.range);
            any = true;
        }
        if prev.required != next.required {
            d.required = Some(next.required);
            any = true;
        }
        if prev.read_only != next.read_only {
            d.read_only = Some(next.read_only);
            any = true;
        }
        if prev.invalid != next.invalid {
            d.invalid = Some(next.invalid.clone());
            any = true;
        }
        if prev.live != next.live {
            d.live = Some(next.live.clone());
            any = true;
        }
        if prev.level != next.level {
            d.level = Some(next.level);
            any = true;
        }
        if prev.modal != next.modal {
            d.modal = Some(next.modal);
            any = true;
        }
        if prev.confirm != next.confirm {
            d.confirm = Some(next.confirm.clone());
            any = true;
        }
        if prev.actions != next.actions {
            d.actions = Some(next.actions.clone());
            any = true;
        }

        any.then_some(d)
    }
}

/// Bản ghi delta tối giản giữa 2 lần quan sát UI liên tiếp (`observe`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotDelta {
    /// Số thứ tự đơn điệu của lần quan sát.
    pub seq: u64,
    /// Lần đầu tiên (hoặc sau `reset`) trả về bản chụp nền đầy đủ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full: Option<AgentSnapshot>,
    /// `true` khi giao diện không thay đổi bất kỳ chi tiết nào so với lần trước.
    #[serde(skip_serializing_if = "is_false", default)]
    pub unchanged: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_changed: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focused_changed: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modal_active_changed: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub added: Vec<AgentComponent>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub removed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub updated: Vec<ComponentDelta>,
    /// Thông báo mới xuất hiện hoặc đổi nội dung từ vùng ARIA `live` (toast, status, lỗi form).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub live_announcements: Vec<String>,
}

impl SnapshotDelta {
    pub fn is_unchanged(&self) -> bool {
        self.unchanged
    }

    pub fn to_json_compact(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}

/// Tính delta thuần túy giữa hai [`AgentSnapshot`] (đã áp dụng toàn bộ Guardrails).
pub fn diff_snapshots(prev: &AgentSnapshot, next: &AgentSnapshot, seq: u64) -> SnapshotDelta {
    let window_changed = (prev.window != next.window).then(|| next.window.clone());
    let focused_changed = (prev.focused != next.focused).then(|| next.focused.clone());
    let modal_active_changed =
        (prev.modal_active != next.modal_active).then_some(next.modal_active);

    let prev_map: HashMap<&str, &AgentComponent> = prev
        .components
        .iter()
        .map(|c| (c.ref_id.as_str(), c))
        .collect();
    let next_map: HashMap<&str, &AgentComponent> = next
        .components
        .iter()
        .map(|c| (c.ref_id.as_str(), c))
        .collect();

    let mut added = Vec::new();
    let mut updated = Vec::new();
    let mut live_announcements = Vec::new();

    for c in &next.components {
        match prev_map.get(c.ref_id.as_str()) {
            None => {
                if c.live.is_some() {
                    let msg = c.value.as_deref().unwrap_or(c.label.as_str());
                    if !msg.is_empty() {
                        live_announcements.push(msg.to_string());
                    }
                }
                added.push(c.clone());
            }
            Some(old) => {
                if let Some(delta) = ComponentDelta::diff(old, c) {
                    if c.live.is_some() && (delta.label.is_some() || delta.value.is_some()) {
                        let msg = c.value.as_deref().unwrap_or(c.label.as_str());
                        if !msg.is_empty() {
                            live_announcements.push(msg.to_string());
                        }
                    }
                    updated.push(delta);
                }
            }
        }
    }

    let removed: Vec<String> = prev
        .components
        .iter()
        .filter(|c| !next_map.contains_key(c.ref_id.as_str()))
        .map(|c| c.ref_id.clone())
        .collect();

    let unchanged = window_changed.is_none()
        && focused_changed.is_none()
        && modal_active_changed.is_none()
        && added.is_empty()
        && removed.is_empty()
        && updated.is_empty();

    SnapshotDelta {
        seq,
        full: None,
        unchanged,
        window_changed,
        focused_changed,
        modal_active_changed,
        added,
        removed,
        updated,
        live_announcements,
    }
}

/// Bộ quan sát giữ trạng thái lần chụp gần nhất để sinh [`SnapshotDelta`] siêu tiết kiệm token.
#[derive(Debug, Default, Clone)]
pub struct AgentObserver {
    last: Option<AgentSnapshot>,
    seq: u64,
}

impl AgentObserver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Xóa baseline hiện tại để lần `observe` tiếp theo trả về `full` snapshot mới.
    pub fn reset(&mut self) {
        self.last = None;
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn last_snapshot(&self) -> Option<&AgentSnapshot> {
        self.last.as_ref()
    }

    /// Chụp từ [`AgentTarget`] và trả về delta so với lần quan sát trước.
    pub fn observe<T: AgentTarget>(&mut self, target: &T) -> Result<SnapshotDelta, AgentError> {
        let next = snapshot(target)?;
        Ok(self.commit(next))
    }

    /// Quan sát trực tiếp một [`SemanticsTree`] (tiện cho unit test / benchmark).
    pub fn observe_tree(&mut self, tree: &SemanticsTree) -> SnapshotDelta {
        let next = snapshot_tree(tree);
        self.commit(next)
    }

    fn commit(&mut self, next: AgentSnapshot) -> SnapshotDelta {
        self.seq = self.seq.saturating_add(1);
        let delta = match &self.last {
            None => SnapshotDelta {
                seq: self.seq,
                full: Some(next.clone()),
                unchanged: false,
                window_changed: None,
                focused_changed: None,
                modal_active_changed: None,
                added: Vec::new(),
                removed: Vec::new(),
                updated: Vec::new(),
                live_announcements: Vec::new(),
            },
            Some(prev) => diff_snapshots(prev, &next, self.seq),
        };
        self.last = Some(next);
        delta
    }
}
