//! `uicraft-agent`: Cổng tương tác cho AI Agent (`snapshot`, `query`, `act` + Guardrails)
//! xây dựng trực tiếp trên `uicraft-behaviors::SemanticsTree` — KHÔNG cần chụp màn hình hay click tọa độ!
//!
//! Lấy cảm hứng từ `@ui-sdk/core/agent` của `vercel-labs/ui`, nhưng thuần Rust và siêu nhẹ
//! (không phụ thuộc `winit`, `tiny-skia` hay bất kỳ renderer nào).

use std::collections::HashSet;

pub mod cli;
pub mod mcp;
pub mod mcp_http;
pub mod observe;

pub use mcp_http::{McpHttpConfig, McpHttpServer};
pub use observe::{AgentObserver, ComponentDelta, SnapshotDelta, diff_snapshots};

use serde::{Deserialize, Serialize};
use uicraft_behaviors::{
    CheckedState, InvalidState, LiveRegion, NodeId, Role, SemanticAction, SemanticsNode,
    SemanticsTree,
};

/// Giao diện kết nối tối giản để `uicraft-agent` điều khiển bất kỳ ứng dụng nào (cửa sổ thật,
/// `TestHarness` headless, hoặc qua MCP server `stdio` / Streamable HTTP).
pub trait AgentTarget {
    fn semantics(&self) -> Option<SemanticsTree>;
    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction);

    /// Tùy chọn: trả về byte ảnh PNG hiện tại để phục vụ công cụ MCP `take_screenshot`
    /// (Multimodal AI Agent / visual verification). Mặc định trả `None`.
    fn capture_screenshot_png(&mut self) -> Option<Vec<u8>> {
        None
    }
}

/// Bộ mã hóa Base64 chuẩn RFC 4648 thuần Rust (**0 dependency**).
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for &[a, b, c] in chunks {
        let n = ((a as u32) << 16) | ((b as u32) << 8) | (c as u32);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(n & 0x3F) as usize] as char);
    }
    match rem {
        [a] => {
            let n = (*a as u32) << 16;
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        [a, b] => {
            let n = ((*a as u32) << 16) | ((*b as u32) << 8);
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Một phần tử UI được thu gọn tối đa token để gửi cho AI Agent (JSON).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentComponent {
    #[serde(rename = "ref")]
    pub ref_id: String,
    pub role: String,
    pub label: String,
    #[serde(skip_serializing_if = "is_false", default)]
    pub focused: bool,
    #[serde(skip_serializing_if = "is_false", default)]
    pub disabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<AgentRange>,
    #[serde(skip_serializing_if = "is_false", default)]
    pub required: bool,
    #[serde(skip_serializing_if = "is_false", default)]
    pub read_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invalid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<usize>,
    /// Mục đích autofill (`autocomplete`), vd `"email"` — WCAG 1.3.5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autofill: Option<String>,
    #[serde(skip_serializing_if = "is_false", default)]
    pub modal: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AgentRange {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// Bản chụp trạng thái toàn màn hình siêu gọn cho AI Agent (`snapshot()`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentSnapshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focused: Option<String>,
    #[serde(skip_serializing_if = "is_false", default)]
    pub modal_active: bool,
    pub components: Vec<AgentComponent>,
}

impl AgentSnapshot {
    /// Xuất chuỗi JSON gọn (hoặc đẹp để đọc debug).
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn to_json_compact(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
}

/// Bộ lọc tìm kiếm cho công cụ `query()`.
#[derive(Debug, Clone, Default)]
pub struct AgentQuery {
    pub role: Option<Role>,
    pub text: Option<String>,
    pub only_enabled: bool,
}

/// Hành động AI Agent muốn thực thi trên một `ref_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentAction {
    Click,
    Focus,
    Increment,
    Decrement,
    SetValue { value: f64 },
    SetText { text: String },
}

/// Một bước thao tác truyền vào `act()`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActStep {
    #[serde(rename = "ref")]
    pub ref_id: String,
    pub action: AgentAction,
    /// Bắt buộc `true` đối với phần tử có guardrail `confirm` sau khi con người đã đồng ý.
    #[serde(default)]
    pub confirmed: bool,
}

/// Kết quả thành công của `act()`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ActOutcome {
    /// Đã thực thi xong và trả kèm `snapshot` mới nhất sau thay đổi!
    Applied { snapshot: AgentSnapshot },
    /// Bị tạm dừng bởi Guardrail `confirm`: cần con người xác nhận rồi gọi lại với `confirmed: true`.
    NeedsConfirmation {
        #[serde(rename = "ref")]
        ref_id: String,
        reason: String,
    },
}

/// Lỗi khi Agent cố gọi thao tác không hợp lệ hoặc vi phạm Guardrails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentError {
    NoSemanticsTree,
    InvalidRef(String),
    NotFound(String),
    OffLimits(String),
    Disabled(String),
    UnsupportedAction { ref_id: String, role: String },
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSemanticsTree => write!(f, "Application did not provide a SemanticsTree"),
            Self::InvalidRef(r) => write!(f, "Invalid component ref `{r}`"),
            Self::NotFound(r) => write!(f, "Component `{r}` not found"),
            Self::OffLimits(r) => write!(f, "Component `{r}` is off_limits"),
            Self::Disabled(r) => write!(f, "Component `{r}` is disabled"),
            Self::UnsupportedAction { ref_id, role } => {
                write!(f, "Action unsupported for `{ref_id}` (role `{role}`)")
            }
        }
    }
}

impl std::error::Error for AgentError {}

fn is_false(b: &bool) -> bool {
    !*b
}

pub fn format_ref(id: NodeId) -> String {
    format!("n{}", id.0)
}

pub fn parse_ref(ref_id: &str) -> Option<NodeId> {
    ref_id
        .strip_prefix('n')
        .and_then(|digits| digits.parse::<u64>().ok())
        .map(NodeId)
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Window => "window",
        Role::Group => "group",
        Role::Region => "region",
        Role::Navigation => "navigation",
        Role::Toolbar => "toolbar",
        Role::Heading => "heading",
        Role::Link => "link",
        Role::Button => "button",
        Role::CheckBox => "checkbox",
        Role::Switch => "switch",
        Role::RadioGroup => "radiogroup",
        Role::Radio => "radio",
        Role::TabList => "tablist",
        Role::Tab => "tab",
        Role::TabPanel => "tabpanel",
        Role::Listbox => "listbox",
        Role::ListboxOption => "option",
        Role::MenuBar => "menubar",
        Role::Menu => "menu",
        Role::MenuItem => "menuitem",
        Role::MenuItemCheckBox => "menuitemcheckbox",
        Role::MenuItemRadio => "menuitemradio",
        Role::Tree => "tree",
        Role::TreeItem => "treeitem",
        Role::Grid => "grid",
        Role::GridRow => "row",
        Role::GridCell => "gridcell",
        Role::ColumnHeader => "columnheader",
        Role::RowHeader => "rowheader",
        Role::ComboBox => "combobox",
        Role::SearchBox => "searchbox",
        Role::SpinButton => "spinbutton",
        Role::Splitter => "splitter",
        Role::Slider => "slider",
        Role::ProgressIndicator => "progressbar",
        Role::Meter => "meter",
        Role::TextInput => "textbox",
        Role::MultilineTextInput => "textarea",
        Role::PasswordInput => "password",
        Role::ScrollBar => "scrollbar",
        Role::Tooltip => "tooltip",
        Role::Dialog => "dialog",
        Role::AlertDialog => "alertdialog",
        Role::Alert => "alert",
        Role::Status => "status",
        Role::Label => "label",
        Role::Image => "img",
        Role::Separator => "separator",
        Role::List => "list",
        Role::ListItem => "listitem",
        Role::DescriptionList => "descriptionlist",
        Role::Term => "term",
        Role::Definition => "definition",
    }
}

/// Chuyển chuỗi tên role chuẩn (`"button"`, `"textbox"`, `"slider"`, ...) sang [`Role`].
pub fn parse_role_name(name: &str) -> Option<Role> {
    match name.trim().to_ascii_lowercase().as_str() {
        "window" => Some(Role::Window),
        "group" => Some(Role::Group),
        "region" => Some(Role::Region),
        "navigation" => Some(Role::Navigation),
        "toolbar" => Some(Role::Toolbar),
        "heading" => Some(Role::Heading),
        "link" => Some(Role::Link),
        "button" => Some(Role::Button),
        "checkbox" => Some(Role::CheckBox),
        "switch" => Some(Role::Switch),
        "radiogroup" => Some(Role::RadioGroup),
        "radio" => Some(Role::Radio),
        "tablist" => Some(Role::TabList),
        "tab" => Some(Role::Tab),
        "tabpanel" => Some(Role::TabPanel),
        "listbox" => Some(Role::Listbox),
        "option" | "listboxoption" => Some(Role::ListboxOption),
        "menubar" => Some(Role::MenuBar),
        "menu" => Some(Role::Menu),
        "menuitem" => Some(Role::MenuItem),
        "menuitemcheckbox" => Some(Role::MenuItemCheckBox),
        "menuitemradio" => Some(Role::MenuItemRadio),
        "tree" => Some(Role::Tree),
        "treeitem" => Some(Role::TreeItem),
        "grid" => Some(Role::Grid),
        "row" | "gridrow" => Some(Role::GridRow),
        "gridcell" => Some(Role::GridCell),
        "columnheader" => Some(Role::ColumnHeader),
        "rowheader" => Some(Role::RowHeader),
        "combobox" => Some(Role::ComboBox),
        "searchbox" => Some(Role::SearchBox),
        "spinbutton" => Some(Role::SpinButton),
        "splitter" => Some(Role::Splitter),
        "slider" => Some(Role::Slider),
        "progressbar" | "progress" => Some(Role::ProgressIndicator),
        "meter" => Some(Role::Meter),
        "textbox" | "textinput" => Some(Role::TextInput),
        "textarea" | "multilinetextinput" => Some(Role::MultilineTextInput),
        "password" | "passwordinput" => Some(Role::PasswordInput),
        "scrollbar" => Some(Role::ScrollBar),
        "tooltip" => Some(Role::Tooltip),
        "dialog" => Some(Role::Dialog),
        "alertdialog" => Some(Role::AlertDialog),
        "alert" => Some(Role::Alert),
        "status" => Some(Role::Status),
        "label" => Some(Role::Label),
        "img" | "image" => Some(Role::Image),
        "separator" => Some(Role::Separator),
        "list" => Some(Role::List),
        "listitem" => Some(Role::ListItem),
        "descriptionlist" => Some(Role::DescriptionList),
        "term" => Some(Role::Term),
        "definition" => Some(Role::Definition),
        _ => None,
    }
}

fn supported_actions(node: &SemanticsNode) -> Vec<String> {
    if node.disabled {
        return if node.focusable_when_disabled {
            vec!["focus".into()]
        } else {
            Vec::new()
        };
    }
    match node.role {
        Role::ColumnHeader | Role::RowHeader => {
            if node.focusable && node.children.is_empty() {
                vec!["click".into(), "focus".into()]
            } else if node.focusable {
                vec!["focus".into()]
            } else {
                Vec::new()
            }
        }
        Role::Button
        | Role::Link
        | Role::CheckBox
        | Role::Switch
        | Role::Radio
        | Role::Tab
        | Role::ListboxOption
        | Role::MenuItem
        | Role::MenuItemCheckBox
        | Role::MenuItemRadio
        | Role::TreeItem
        | Role::GridCell
        | Role::ComboBox => {
            vec!["click".into(), "focus".into()]
        }
        Role::Slider | Role::SpinButton | Role::Splitter => vec![
            "set_value".into(),
            "increment".into(),
            "decrement".into(),
            "focus".into(),
        ],
        Role::TextInput | Role::MultilineTextInput | Role::PasswordInput | Role::SearchBox => {
            if node.read_only {
                vec!["focus".into()]
            } else {
                vec!["set_text".into(), "focus".into()]
            }
        }
        _ if node.focusable => vec!["focus".into()],
        _ => Vec::new(),
    }
}

fn action_supported_by_role(node: &SemanticsNode, action: &AgentAction) -> bool {
    match node.role {
        Role::ColumnHeader | Role::RowHeader => {
            node.focusable && node.children.is_empty() && matches!(action, AgentAction::Click)
        }
        Role::Button
        | Role::Link
        | Role::CheckBox
        | Role::Switch
        | Role::Radio
        | Role::Tab
        | Role::ListboxOption
        | Role::MenuItem
        | Role::MenuItemCheckBox
        | Role::MenuItemRadio
        | Role::TreeItem
        | Role::GridCell
        | Role::ComboBox => {
            matches!(action, AgentAction::Click | AgentAction::Focus)
        }
        Role::Slider | Role::SpinButton | Role::Splitter => matches!(
            action,
            AgentAction::Focus
                | AgentAction::Increment
                | AgentAction::Decrement
                | AgentAction::SetValue { .. }
        ),
        Role::TextInput | Role::MultilineTextInput | Role::PasswordInput | Role::SearchBox => {
            matches!(action, AgentAction::Focus | AgentAction::SetText { .. })
        }
        _ => false,
    }
}

/// Gom toàn bộ `NodeId` bị ẩn bởi `off_limits` (kể cả toàn bộ nhánh con của nó).
fn collect_off_limits(tree: &SemanticsTree) -> HashSet<NodeId> {
    let mut blocked = HashSet::new();
    let mut stack: Vec<NodeId> = tree
        .nodes
        .iter()
        .filter(|n| n.agent.off_limits)
        .map(|n| n.id)
        .collect();

    while let Some(id) = stack.pop() {
        if blocked.insert(id)
            && let Some(node) = tree.find(id)
        {
            stack.extend(node.children.iter().copied());
        }
    }
    blocked
}

fn is_agent_visible(node: &SemanticsNode) -> bool {
    node.focusable
        || !matches!(
            node.role,
            Role::Window
                | Role::Group
                | Role::Region
                | Role::Navigation
                | Role::Toolbar
                | Role::RadioGroup
                | Role::TabList
                | Role::TabPanel
                | Role::Listbox
                | Role::List
                | Role::MenuBar
                | Role::Menu
                | Role::Tree
                | Role::Grid
                | Role::GridRow
        )
}

fn format_checked_state(c: CheckedState) -> String {
    match c {
        CheckedState::Unchecked => "false".to_string(),
        CheckedState::Checked => "true".to_string(),
        CheckedState::Indeterminate => "mixed".to_string(),
    }
}

fn to_agent_component(node: &SemanticsNode, focused: Option<NodeId>) -> AgentComponent {
    let checked = if node.agent.secret {
        node.checked.map(|_| "[redacted]".to_string())
    } else {
        node.checked.map(format_checked_state)
    };

    let pressed = if node.agent.secret {
        node.pressed.map(|_| "[redacted]".to_string())
    } else {
        node.pressed.map(format_checked_state)
    };

    let value = if node.agent.secret {
        if node.value.is_some() || node.text_value.is_some() || node.value_text.is_some() {
            Some("[redacted]".to_string())
        } else {
            None
        }
    } else if let Some(vt) = &node.value_text {
        Some(vt.clone())
    } else if let Some(text) = &node.text_value {
        Some(text.clone())
    } else {
        node.value.map(|v| format!("{v}"))
    };

    let range = if node.agent.secret {
        None
    } else {
        node.range.map(|r| AgentRange {
            min: r.min,
            max: r.max,
            step: r.step,
        })
    };

    let invalid = node.invalid.map(|inv| {
        match inv {
            InvalidState::True => "true",
            InvalidState::Grammar => "grammar",
            InvalidState::Spelling => "spelling",
        }
        .to_string()
    });

    let live = match node.live {
        LiveRegion::Off => None,
        LiveRegion::Polite => Some("polite".to_string()),
        LiveRegion::Assertive => Some("assertive".to_string()),
    };

    AgentComponent {
        ref_id: format_ref(node.id),
        role: role_name(node.role).to_string(),
        label: node.label.as_ref().to_string(),
        focused: focused == Some(node.id),
        disabled: node.disabled,
        checked,
        pressed,
        selected: node.selected,
        expanded: node.expanded,
        value,
        range,
        required: node.required,
        read_only: node.read_only,
        invalid,
        live,
        level: node.level,
        autofill: node.autofill.map(|purpose| purpose.as_str().to_owned()),
        modal: node.modal,
        confirm: node.agent.confirm.clone(),
        actions: supported_actions(node),
    }
}

/// Tool 1: **`snapshot`** — Chụp bản tóm tắt JSON gọn nhất của màn hình hiện tại cho AI Agent.
/// Tự động loại bỏ mọi node `off_limits` và che giá trị của node `secret`.
pub fn snapshot_tree(tree: &SemanticsTree) -> AgentSnapshot {
    let blocked = collect_off_limits(tree);
    let window = tree.find(tree.root).map(|n| n.label.as_ref().to_string());
    let focused = tree
        .focused
        .filter(|id| !blocked.contains(id) && tree.find(*id).is_some())
        .map(format_ref);
    let modal_active = tree
        .nodes
        .iter()
        .any(|n| n.modal && !blocked.contains(&n.id));

    let mut components = Vec::new();
    // Duyệt theo thứ tự cây từ root để danh sách ổn định và dễ đọc.
    let mut visited = HashSet::new();
    let mut stack = vec![tree.root];
    let mut ordered_ids = Vec::new();
    while let Some(id) = stack.pop() {
        if blocked.contains(&id) || !visited.insert(id) {
            continue;
        }
        ordered_ids.push(id);
        if let Some(node) = tree.find(id) {
            for &child in node.children.iter().rev() {
                stack.push(child);
            }
        }
    }

    for id in ordered_ids {
        if let Some(node) = tree.find(id)
            && is_agent_visible(node)
        {
            components.push(to_agent_component(node, tree.focused));
        }
    }

    AgentSnapshot {
        window,
        focused,
        modal_active,
        components,
    }
}

pub fn snapshot<T: AgentTarget>(target: &T) -> Result<AgentSnapshot, AgentError> {
    let tree = target.semantics().ok_or(AgentError::NoSemanticsTree)?;
    Ok(snapshot_tree(&tree))
}

/// Tool 2: **`query`** — Tìm kiếm phần tử theo `role`, chuỗi `text` (không phân biệt hoa/thường),
/// và trạng thái `only_enabled`.
pub fn query<T: AgentTarget>(
    target: &T,
    filter: &AgentQuery,
) -> Result<Vec<AgentComponent>, AgentError> {
    let tree = target.semantics().ok_or(AgentError::NoSemanticsTree)?;
    let blocked = collect_off_limits(&tree);
    let needle = filter.text.as_deref().map(str::to_lowercase);

    let results = tree
        .nodes
        .iter()
        .filter(|n| !blocked.contains(&n.id) && is_agent_visible(n))
        .filter(|n| filter.role.is_none_or(|r| n.role == r))
        .filter(|n| !filter.only_enabled || !n.disabled)
        .filter(|n| {
            needle
                .as_deref()
                .is_none_or(|q| n.label.to_lowercase().contains(q))
        })
        .map(|n| to_agent_component(n, tree.focused))
        .collect();

    Ok(results)
}

/// Tool 3: **`act`** — Thực thi hành động trực tiếp lên component qua `ref_id`
/// kèm kiểm tra đầy đủ Guardrails (`off_limits`, `disabled`, `confirm`).
pub fn act<T: AgentTarget>(target: &mut T, step: ActStep) -> Result<ActOutcome, AgentError> {
    let node_id =
        parse_ref(&step.ref_id).ok_or_else(|| AgentError::InvalidRef(step.ref_id.clone()))?;
    let tree = target.semantics().ok_or(AgentError::NoSemanticsTree)?;
    let blocked = collect_off_limits(&tree);

    if blocked.contains(&node_id) {
        return Err(AgentError::OffLimits(step.ref_id));
    }

    let node = tree
        .find(node_id)
        .ok_or_else(|| AgentError::NotFound(step.ref_id.clone()))?;

    if node.disabled && !(node.focusable_when_disabled && matches!(step.action, AgentAction::Focus))
    {
        return Err(AgentError::Disabled(step.ref_id));
    }

    let explicit_focus = node.focusable && matches!(step.action, AgentAction::Focus);
    if (!explicit_focus && !action_supported_by_role(node, &step.action))
        || (node.read_only && matches!(step.action, AgentAction::SetText { .. }))
    {
        return Err(AgentError::UnsupportedAction {
            ref_id: step.ref_id,
            role: role_name(node.role).to_string(),
        });
    }

    // Kiểm tra Guardrail `confirm` (trừ thao tác chỉ xem/focus).
    if !matches!(step.action, AgentAction::Focus)
        && let Some(reason) = &node.agent.confirm
        && !step.confirmed
    {
        return Ok(ActOutcome::NeedsConfirmation {
            ref_id: step.ref_id,
            reason: reason.clone(),
        });
    }

    let semantic_action = match step.action {
        AgentAction::Click => SemanticAction::Click,
        AgentAction::Focus => SemanticAction::Focus,
        AgentAction::Increment => SemanticAction::Increment,
        AgentAction::Decrement => SemanticAction::Decrement,
        AgentAction::SetValue { value } => SemanticAction::SetValue(value),
        AgentAction::SetText { text } => SemanticAction::SetText(text),
    };

    target.perform_semantic_action(node_id, semantic_action);

    let updated = snapshot(target)?;
    Ok(ActOutcome::Applied { snapshot: updated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::SemanticsNode;

    struct MockTarget {
        tree: SemanticsTree,
        log: Vec<(NodeId, SemanticAction)>,
    }

    impl AgentTarget for MockTarget {
        fn semantics(&self) -> Option<SemanticsTree> {
            Some(self.tree.clone())
        }

        fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
            self.log.push((target, action.clone()));
            if let SemanticAction::SetValue(v) = action
                && let Some(node) = self.tree.nodes.iter_mut().find(|n| n.id == target)
            {
                node.value = Some(v);
            }
        }
    }

    fn sample_target() -> MockTarget {
        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(1)));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Settings").with_children([
                NodeId(1),
                NodeId(2),
                NodeId(3),
                NodeId(4),
                NodeId(5),
            ]),
        );
        tree.push(
            SemanticsNode::new(NodeId(1), Role::Slider, "Volume")
                .with_numeric(50.0, 0.0, 100.0, 5.0),
        );
        tree.push(
            SemanticsNode::new(NodeId(2), Role::Slider, "Secret PIN")
                .with_numeric(1234.0, 0.0, 9999.0, 1.0)
                .with_secret(),
        );
        tree.push(
            SemanticsNode::new(NodeId(3), Role::Button, "Admin Danger Zone").with_off_limits(),
        );
        tree.push(
            SemanticsNode::new(NodeId(4), Role::Button, "Delete Account")
                .with_confirm("Hành động này không thể hoàn tác"),
        );
        tree.push(SemanticsNode::new(NodeId(5), Role::Button, "Save").with_disabled(true));

        MockTarget {
            tree,
            log: Vec::new(),
        }
    }

    #[test]
    fn disabled_focusable_control_allows_focus_only() {
        let mut target = sample_target();
        let node = target
            .tree
            .nodes
            .iter_mut()
            .find(|node| node.id == NodeId(5))
            .unwrap();
        node.focusable_when_disabled = true;
        let snapshot = snapshot(&target).unwrap();
        let component = snapshot
            .components
            .iter()
            .find(|node| node.ref_id == "n5")
            .unwrap();
        assert_eq!(component.actions, ["focus"]);
        let step = |action| ActStep {
            ref_id: "n5".into(),
            action,
            confirmed: false,
        };
        assert!(matches!(
            act(&mut target, step(AgentAction::Click)),
            Err(AgentError::Disabled(_))
        ));
        assert!(matches!(
            act(&mut target, step(AgentAction::Focus)),
            Ok(ActOutcome::Applied { .. })
        ));
        assert_eq!(target.log, [(NodeId(5), SemanticAction::Focus)]);
    }

    #[test]
    fn explicitly_focusable_tab_panel_allows_focus_only() {
        let mut target = sample_target();
        let panel = NodeId(6);
        target.tree.nodes[0].children.push(panel);
        target
            .tree
            .push(SemanticsNode::new(panel, Role::TabPanel, "Highlights").with_focusable(true));
        assert!(uicraft_behaviors::audit_semantics_tree(&target.tree).is_empty());
        let snapshot = snapshot(&target).unwrap();
        let component = snapshot
            .components
            .iter()
            .find(|node| node.ref_id == "n6")
            .unwrap();
        assert_eq!(component.actions, ["focus"]);
        let step = |action| ActStep {
            ref_id: "n6".into(),
            action,
            confirmed: false,
        };
        assert!(matches!(
            act(&mut target, step(AgentAction::Click)),
            Err(AgentError::UnsupportedAction { .. })
        ));
        assert!(matches!(
            act(&mut target, step(AgentAction::Focus)),
            Ok(ActOutcome::Applied { .. })
        ));
        assert_eq!(target.log, [(panel, SemanticAction::Focus)]);
    }

    #[test]
    fn snapshot_redacts_secret_and_hides_off_limits() {
        let target = sample_target();
        let snap = snapshot(&target).unwrap();

        // Off-limits (NodeId 3) bị loại bỏ hoàn toàn.
        assert!(snap.components.iter().all(|c| c.ref_id != "n3"));

        // Secret (NodeId 2) bị che giá trị thành "[redacted]" và giấu range.
        let secret = snap.components.iter().find(|c| c.ref_id == "n2").unwrap();
        assert_eq!(secret.value.as_deref(), Some("[redacted]"));
        assert!(secret.range.is_none());

        // Slider bình thường hiển thị đủ giá trị & actions.
        let vol = snap.components.iter().find(|c| c.ref_id == "n1").unwrap();
        assert_eq!(vol.value.as_deref(), Some("50"));
        assert!(vol.focused);
        assert!(vol.actions.contains(&"set_value".to_string()));
    }

    #[test]
    fn query_filters_by_text_role_and_enabled() {
        let target = sample_target();

        let buttons = query(
            &target,
            &AgentQuery {
                role: Some(Role::Button),
                text: None,
                only_enabled: true,
            },
        )
        .unwrap();
        // Chỉ còn "Delete Account" (vì Admin là off-limits, Save là disabled!).
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0].label, "Delete Account");

        let vol = query(
            &target,
            &AgentQuery {
                role: None,
                text: Some("vol".into()),
                only_enabled: false,
            },
        )
        .unwrap();
        assert_eq!(vol.len(), 1);
        assert_eq!(vol[0].ref_id, "n1");
    }

    #[test]
    fn act_enforces_guardrails_and_returns_fresh_snapshot() {
        let mut target = sample_target();

        // 1. Off-limits -> bị chặn.
        assert_eq!(
            act(
                &mut target,
                ActStep {
                    ref_id: "n3".into(),
                    action: AgentAction::Click,
                    confirmed: true,
                }
            ),
            Err(AgentError::OffLimits("n3".into()))
        );

        // 2. Disabled -> bị chặn.
        assert_eq!(
            act(
                &mut target,
                ActStep {
                    ref_id: "n5".into(),
                    action: AgentAction::Click,
                    confirmed: false,
                }
            ),
            Err(AgentError::Disabled("n5".into()))
        );

        // 3. Confirm guardrail -> trả NeedsConfirmation nếu `confirmed: false`.
        let needs = act(
            &mut target,
            ActStep {
                ref_id: "n4".into(),
                action: AgentAction::Click,
                confirmed: false,
            },
        )
        .unwrap();
        assert!(matches!(needs, ActOutcome::NeedsConfirmation { .. }));
        assert!(target.log.is_empty());

        // 4. Gọi lại với `confirmed: true` -> thực thi thành công!
        let ok = act(
            &mut target,
            ActStep {
                ref_id: "n4".into(),
                action: AgentAction::Click,
                confirmed: true,
            },
        )
        .unwrap();
        assert!(matches!(ok, ActOutcome::Applied { .. }));
        assert_eq!(target.log, vec![(NodeId(4), SemanticAction::Click)]);

        // 5. SetValue trên Slider -> trả về snapshot đã cập nhật giá trị mới!
        let updated = act(
            &mut target,
            ActStep {
                ref_id: "n1".into(),
                action: AgentAction::SetValue { value: 85.0 },
                confirmed: false,
            },
        )
        .unwrap();
        if let ActOutcome::Applied { snapshot } = updated {
            let vol = snapshot
                .components
                .iter()
                .find(|c| c.ref_id == "n1")
                .unwrap();
            assert_eq!(vol.value.as_deref(), Some("85"));
        } else {
            panic!("Phải trả ActOutcome::Applied");
        }
    }

    #[test]
    fn snapshot_exposes_autofill_purpose_and_omits_it_when_absent() {
        let node = SemanticsNode::new(NodeId(7), Role::TextInput, "Email")
            .with_autofill(uicraft_behaviors::AutofillPurpose::Email);
        let component = to_agent_component(&node, None);
        assert_eq!(component.autofill.as_deref(), Some("email"));
        let json = serde_json::to_string(&component).unwrap();
        assert!(json.contains("\"autofill\":\"email\""), "{json}");

        let plain = to_agent_component(
            &SemanticsNode::new(NodeId(8), Role::TextInput, "Name"),
            None,
        );
        assert_eq!(plain.autofill, None);
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("autofill"), "{json}");
    }
}
