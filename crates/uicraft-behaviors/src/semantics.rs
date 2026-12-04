//! Mô hình Ngữ nghĩa (`Semantics`) chuẩn **WAI-ARIA 1.2** ở Tầng 2 (0 dependencies).
//! Một nguồn dữ liệu duy nhất phục vụ cả 2 đích:
//! 1. OS Accessibility (`AccessKit` -> VoiceOver / Narrator / Orca).
//! 2. AI Agent Bridge (`uicraft-agent`: `snapshot` / `query` / `act` + Guardrails).
//!
//! Spec: W3C WAI-ARIA 1.2 + W3C ACT Rules + `uicraft-agent` Guardrails
//!
//! Kèm trình kiểm định tự động [`audit_semantics_tree`] dựa theo WAI-ARIA 1.2 & W3C ACT Rules.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::{CheckedState, NodeId, Orientation, Rect};

/// Vai trò ngữ nghĩa chuẩn (tương đương WAI-ARIA 1.2 roles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Window,
    Group,
    Region,
    Navigation,
    Toolbar,
    Heading,
    Link,
    Button,
    CheckBox,
    Switch,
    RadioGroup,
    Radio,
    TabList,
    Tab,
    TabPanel,
    Listbox,
    ListboxOption,
    MenuBar,
    Menu,
    MenuItem,
    MenuItemCheckBox,
    MenuItemRadio,
    Tree,
    TreeItem,
    Grid,
    GridRow,
    GridCell,
    ColumnHeader,
    RowHeader,
    ComboBox,
    SearchBox,
    SpinButton,
    Splitter,
    Slider,
    ProgressIndicator,
    Meter,
    TextInput,
    MultilineTextInput,
    PasswordInput,
    ScrollBar,
    Tooltip,
    Dialog,
    AlertDialog,
    Alert,
    Status,
    Label,
    Image,
    Separator,
    List,
    ListItem,
    DescriptionList,
    Term,
    Definition,
}

/// Mức độ ưu tiên đọc thông báo động (`aria-live` trong WAI-ARIA 1.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LiveRegion {
    #[default]
    Off,
    Polite,
    Assertive,
}

macro_rules! autofill_purposes {
    ($($variant:ident => $token:literal),+ $(,)?) => {
        /// Mục đích autofill của field (`autocomplete` của HTML Living Standard §4.10.19.7.1).
        ///
        /// Đây là **metadata cho WCAG 1.3.5 Identify Input Purpose** + agent, KHÔNG phải
        /// `aria-autocomplete` (thuộc tính gợi ý của combobox).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum AutofillPurpose {
            $($variant),+
        }

        impl AutofillPurpose {
            /// Toàn bộ token hợp lệ theo spec (đúng thứ tự bảng của HTML Standard).
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Token viết thường dùng trong thuộc tính `autocomplete`.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $token),+
                }
            }

            /// Phân tích token `autocomplete` (case-insensitive), `None` nếu không hợp lệ.
            pub fn from_token(token: &str) -> Option<Self> {
                let lowered = token.to_ascii_lowercase();
                Some(match lowered.as_str() {
                    $($token => Self::$variant,)+
                    _ => return None,
                })
            }
        }
    };
}

autofill_purposes! {
    Name => "name",
    HonorificPrefix => "honorific-prefix",
    GivenName => "given-name",
    AdditionalName => "additional-name",
    FamilyName => "family-name",
    HonorificSuffix => "honorific-suffix",
    Nickname => "nickname",
    Username => "username",
    NewPassword => "new-password",
    CurrentPassword => "current-password",
    OneTimeCode => "one-time-code",
    OrganizationTitle => "organization-title",
    Organization => "organization",
    StreetAddress => "street-address",
    AddressLine1 => "address-line1",
    AddressLine2 => "address-line2",
    AddressLine3 => "address-line3",
    AddressLevel4 => "address-level4",
    AddressLevel3 => "address-level3",
    AddressLevel2 => "address-level2",
    AddressLevel1 => "address-level1",
    Country => "country",
    CountryName => "country-name",
    PostalCode => "postal-code",
    CcName => "cc-name",
    CcGivenName => "cc-given-name",
    CcAdditionalName => "cc-additional-name",
    CcFamilyName => "cc-family-name",
    CcNumber => "cc-number",
    CcExp => "cc-exp",
    CcExpMonth => "cc-exp-month",
    CcExpYear => "cc-exp-year",
    CcCsc => "cc-csc",
    CcType => "cc-type",
    TransactionCurrency => "transaction-currency",
    TransactionAmount => "transaction-amount",
    Language => "language",
    Birthday => "bday",
    BirthdayDay => "bday-day",
    BirthdayMonth => "bday-month",
    BirthdayYear => "bday-year",
    Sex => "sex",
    Url => "url",
    Photo => "photo",
    Tel => "tel",
    TelCountryCode => "tel-country-code",
    TelNational => "tel-national",
    TelAreaCode => "tel-area-code",
    TelLocal => "tel-local",
    TelLocalPrefix => "tel-local-prefix",
    TelLocalSuffix => "tel-local-suffix",
    TelExtension => "tel-extension",
    Email => "email",
    Impp => "impp",
}

/// Trạng thái lỗi hợp lệ dữ liệu (`aria-invalid` trong WAI-ARIA 1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidState {
    True,
    Grammar,
    Spelling,
}

/// Direction announced for the currently sorted header (`aria-sort`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnSortDirection {
    Ascending,
    Descending,
}

/// Dải giá trị số (dùng cho `Slider`, `SpinButton`, `ScrollBar`, `ProgressIndicator`, `Meter`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericRange {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// Rào chắn an toàn (Guardrails) dành cho AI Agent tương tự `marks` trong `@ui-sdk/core/agent`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentMark {
    /// Che giá trị nhạy cảm (vd: mật khẩu, số thẻ) trong `snapshot()` thành `"[redacted]"`.
    pub secret: bool,
    /// Cấm hoàn toàn AI Agent đọc hoặc tương tác (ẩn khỏi `snapshot()` và từ chối `act()`).
    pub off_limits: bool,
    /// Yêu cầu xác nhận rõ ràng từ con người trước khi Agent được phép thực thi.
    pub confirm: Option<String>,
}

/// Lệnh thao tác theo ngữ nghĩa (không cần tọa độ chuột!), đến từ Screen Reader (OS) hoặc AI Agent.
#[derive(Debug, Clone, PartialEq)]
pub enum SemanticAction {
    Click,
    Focus,
    Increment,
    Decrement,
    SetValue(f64),
    SetText(String),
}

/// The type of an interactive popup opened by a control (`aria-haspopup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupKind {
    Menu,
    Listbox,
    Tree,
    Grid,
    Dialog,
}

/// Mô tả ngữ nghĩa WAI-ARIA 1.2 đầy đủ của 1 phần tử UI đang sống trên màn hình.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticsNode {
    pub id: NodeId,
    pub role: Role,
    /// Optional human-readable name for a specialized use of the role (`aria-roledescription`).
    pub role_description: Option<Cow<'static, str>>,
    pub description: Option<Cow<'static, str>>,
    /// Nhãn dễ tiếp cận (`Cow<'static, str>` giúp nhãn tĩnh **0 cấp phát heap** mỗi frame!).
    pub label: Cow<'static, str>,
    pub bounds: Rect,
    pub children: Vec<NodeId>,

    // === 1. WAI-ARIA 1.2 Widget States & Properties ===
    pub disabled: bool,
    /// Allow focus on a node whose role does not normally receive focus, such as a static tab panel.
    pub focusable: bool,
    /// A disabled control can still receive focus, such as an expanded accordion header.
    pub focusable_when_disabled: bool,
    pub checked: Option<CheckedState>,
    pub pressed: Option<CheckedState>,
    pub selected: Option<bool>,
    /// This node represents the current page within a set (`aria-current="page"`).
    pub current_page: bool,
    /// This node represents the current step within a stepper (`aria-current="step"`).
    pub current_step: bool,
    /// This cell represents today's date (`aria-current="date"`).
    pub current_date: bool,
    pub expanded: Option<bool>,
    pub has_popup: Option<PopupKind>,
    pub value: Option<f64>,
    pub text_value: Option<String>,
    /// Chuỗi mô tả giá trị dễ đọc (`aria-valuetext`, vd: `"65%"`, `"205°"`).
    pub value_text: Option<String>,
    pub range: Option<NumericRange>,
    pub modal: bool,
    pub orientation: Option<Orientation>,
    pub multiselectable: bool,
    pub invalid: Option<InvalidState>,
    pub sort_direction: Option<ColumnSortDirection>,
    pub required: bool,
    pub read_only: bool,
    pub placeholder: Option<String>,
    /// Mục đích autofill (`autocomplete` của HTML) — WCAG 1.3.5.
    pub autofill: Option<AutofillPurpose>,
    /// Cấp độ phân cấp 1-based theo WAI-ARIA (`aria-level`: Heading 1..=6, TreeItem >= 1).
    pub level: Option<usize>,

    // === 2. WAI-ARIA 1.2 Live Region Attributes ===
    pub live: LiveRegion,
    pub live_atomic: bool,
    /// The region is being updated (`aria-busy`).
    pub busy: bool,

    // === 3. WAI-ARIA 1.2 Relationship Attributes ===
    pub labelled_by: Vec<NodeId>,
    pub described_by: Vec<NodeId>,
    pub controls: Vec<NodeId>,
    pub active_descendant: Option<NodeId>,
    pub error_message: Option<NodeId>,
    /// Vị trí 1-based trong tập hợp (`aria-posinset`, cực quan trọng cho danh sách ảo hóa).
    pub pos_in_set: Option<usize>,
    /// Tổng số phần tử trong tập hợp (`aria-setsize`).
    pub set_size: Option<usize>,
    /// One-based column position in a grid, including any omitted cells before this one.
    pub column_index: Option<usize>,

    // === 4. AI Agent Guardrails ===
    pub agent: AgentMark,
}

impl SemanticsNode {
    pub fn new(id: NodeId, role: Role, label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            id,
            role,
            role_description: None,
            description: None,
            label: label.into(),
            bounds: Rect::default(),
            children: Vec::new(),
            disabled: false,
            focusable: false,
            focusable_when_disabled: false,
            checked: None,
            pressed: None,
            selected: None,
            current_page: false,
            current_step: false,
            current_date: false,
            expanded: None,
            has_popup: None,
            value: None,
            text_value: None,
            value_text: None,
            range: None,
            modal: false,
            orientation: None,
            multiselectable: false,
            invalid: None,
            sort_direction: None,
            required: false,
            read_only: false,
            placeholder: None,
            autofill: None,
            level: None,
            live: LiveRegion::Off,
            live_atomic: false,
            busy: false,
            labelled_by: Vec::new(),
            described_by: Vec::new(),
            controls: Vec::new(),
            active_descendant: None,
            error_message: None,
            pos_in_set: None,
            set_size: None,
            column_index: None,
            agent: AgentMark::default(),
        }
    }

    pub fn with_role_description(mut self, description: impl Into<Cow<'static, str>>) -> Self {
        let description = description.into();
        self.role_description = (!description.trim().is_empty()).then_some(description);
        self
    }

    pub fn with_description(mut self, description: impl Into<Cow<'static, str>>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_bounds(mut self, bounds: Rect) -> Self {
        self.bounds = bounds;
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = NodeId>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    pub fn with_current_page(mut self, current: bool) -> Self {
        self.current_page = current;
        self
    }

    pub fn with_current_step(mut self, current: bool) -> Self {
        self.current_step = current;
        self
    }

    pub fn with_current_date(mut self, current: bool) -> Self {
        self.current_date = current;
        self
    }

    pub fn with_column_index(mut self, column: usize) -> Self {
        self.column_index = Some(column);
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    pub fn with_focusable_when_disabled(mut self, focusable: bool) -> Self {
        self.focusable_when_disabled = focusable;
        self
    }

    pub fn with_checked(mut self, checked: CheckedState) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn with_pressed(mut self, pressed: CheckedState) -> Self {
        self.pressed = Some(pressed);
        self
    }

    pub fn with_selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn with_has_popup(mut self, kind: PopupKind) -> Self {
        self.has_popup = Some(kind);
        self
    }

    pub fn with_numeric(mut self, value: f64, min: f64, max: f64, step: f64) -> Self {
        self.value = Some(value);
        self.range = Some(NumericRange { min, max, step });
        self
    }

    pub fn with_text_value(mut self, text: impl Into<String>) -> Self {
        self.text_value = Some(text.into());
        self
    }

    pub fn with_value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    pub fn with_modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = Some(orientation);
        self
    }

    pub fn with_multiselectable(mut self, multiselectable: bool) -> Self {
        self.multiselectable = multiselectable;
        self
    }

    pub fn with_invalid(mut self, invalid: InvalidState) -> Self {
        self.invalid = Some(invalid);
        self
    }

    pub fn with_sort_direction(mut self, direction: ColumnSortDirection) -> Self {
        self.sort_direction = Some(direction);
        self
    }

    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Đặt mục đích autofill (WCAG 1.3.5 Identify Input Purpose).
    pub fn with_autofill(mut self, purpose: AutofillPurpose) -> Self {
        self.autofill = Some(purpose);
        self
    }

    pub fn with_level(mut self, level: usize) -> Self {
        self.level = Some(level);
        self
    }

    pub fn with_live(mut self, live: LiveRegion) -> Self {
        self.live = live;
        self
    }

    pub fn with_live_atomic(mut self, atomic: bool) -> Self {
        self.live_atomic = atomic;
        self
    }

    pub fn with_busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn with_labelled_by(mut self, ids: impl IntoIterator<Item = NodeId>) -> Self {
        self.labelled_by = ids.into_iter().collect();
        self
    }

    pub fn with_described_by(mut self, ids: impl IntoIterator<Item = NodeId>) -> Self {
        self.described_by = ids.into_iter().collect();
        self
    }

    pub fn with_controls(mut self, ids: impl IntoIterator<Item = NodeId>) -> Self {
        self.controls = ids.into_iter().collect();
        self
    }

    pub fn with_active_descendant(mut self, id: NodeId) -> Self {
        self.active_descendant = Some(id);
        self
    }

    pub fn with_error_message(mut self, id: NodeId) -> Self {
        self.error_message = Some(id);
        self
    }

    pub fn with_pos_in_set(mut self, pos: usize) -> Self {
        self.pos_in_set = Some(pos);
        self
    }

    pub fn with_set_size(mut self, size: usize) -> Self {
        self.set_size = Some(size);
        self
    }

    pub fn with_secret(mut self) -> Self {
        self.agent.secret = true;
        self
    }

    pub fn with_off_limits(mut self) -> Self {
        self.agent.off_limits = true;
        self
    }

    pub fn with_confirm(mut self, reason: impl Into<String>) -> Self {
        self.agent.confirm = Some(reason.into());
        self
    }
}

/// Cây ngữ nghĩa hoàn chỉnh của cửa sổ tại thời điểm hiện tại.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticsTree {
    pub root: NodeId,
    pub focused: Option<NodeId>,
    pub nodes: Vec<SemanticsNode>,
}

impl SemanticsTree {
    pub fn new(root: NodeId) -> Self {
        Self {
            root,
            focused: None,
            nodes: Vec::new(),
        }
    }

    /// Khởi tạo cây với dung lượng cấp phát sẵn cho các màn hình nhiều widget.
    pub fn with_capacity(root: NodeId, capacity: usize) -> Self {
        Self {
            root,
            focused: None,
            nodes: Vec::with_capacity(capacity),
        }
    }

    /// Xóa sạch danh sách node nhưng **giữ nguyên bộ nhớ đã cấp phát** để tái sử dụng giữa các frame!
    pub fn reset(&mut self, root: NodeId, focused: Option<NodeId>) {
        self.root = root;
        self.focused = focused;
        self.nodes.clear();
    }

    pub fn with_focus(mut self, focused: Option<NodeId>) -> Self {
        self.focused = focused;
        self
    }

    pub fn push(&mut self, node: SemanticsNode) {
        self.nodes.push(node);
    }

    pub fn find(&self, id: NodeId) -> Option<&SemanticsNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Kiểm tra nhanh cấu trúc cơ bản: root tồn tại và mọi `child` đều có mặt trong `nodes`.
    pub fn is_valid(&self) -> bool {
        if self.find(self.root).is_none() {
            return false;
        }
        self.nodes
            .iter()
            .all(|node| node.children.iter().all(|cid| self.find(*cid).is_some()))
    }

    /// Kiểm định toàn diện cây theo chuẩn WAI-ARIA 1.2 + W3C ACT Rules.
    pub fn audit(&self) -> Vec<AriaViolation> {
        audit_semantics_tree(self)
    }
}

/// Phân loại lỗi vi phạm chuẩn WAI-ARIA 1.2 / W3C ACT Rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AriaViolationKind {
    MissingRoot,
    DuplicateNodeId,
    DanglingChild(NodeId),
    MultipleParentsOrCycle,
    OrphanNode,
    InvalidFocus,
    FocusedDisabledNode,
    MissingAccessibleName,
    MissingRequiredState(&'static str),
    InvalidRequiredContext {
        expected: &'static str,
        actual_parent: Option<Role>,
    },
    DanglingRelation {
        relation: &'static str,
        target: NodeId,
    },
    DisabledActiveDescendant(NodeId),
    InvalidRange,
    InvalidLevel(usize),
    InvalidSetPosition {
        pos: usize,
        size: Option<usize>,
    },
    ErrorMessageWithoutInvalid,
}

/// Một vi phạm cụ thể do [`audit_semantics_tree`] phát hiện.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AriaViolation {
    pub node: NodeId,
    pub kind: AriaViolationKind,
}

impl AriaViolation {
    fn new(node: NodeId, kind: AriaViolationKind) -> Self {
        Self { node, kind }
    }
}

fn requires_accessible_name(role: Role) -> bool {
    matches!(
        role,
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
            | Role::ColumnHeader
            | Role::RowHeader
            | Role::ComboBox
            | Role::SearchBox
            | Role::SpinButton
            | Role::Slider
            | Role::ProgressIndicator
            | Role::Meter
            | Role::Image
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::PasswordInput
            | Role::Dialog
            | Role::AlertDialog
            | Role::Heading
    )
}

/// Kiểm tra tổ tiên có chứa ít nhất một role thuộc `allowed` hay không (dùng cho Group lồng bên trong).
fn has_ancestor_role(
    start_parent: Option<NodeId>,
    parent_map: &HashMap<NodeId, NodeId>,
    nodes_by_id: &HashMap<NodeId, &SemanticsNode>,
    allowed: &[Role],
) -> bool {
    let mut cur = start_parent;
    let mut guard = 0usize;
    while let Some(pid) = cur {
        guard += 1;
        if guard > nodes_by_id.len() {
            break;
        }
        if let Some(pnode) = nodes_by_id.get(&pid) {
            if allowed.contains(&pnode.role) {
                return true;
            }
            if pnode.role != Role::Group {
                return false;
            }
            cur = parent_map.get(&pid).copied();
        } else {
            break;
        }
    }
    false
}

/// Trình kiểm định (Linter) tự động chuẩn **WAI-ARIA 1.2 & W3C ACT Rules** trên [`SemanticsTree`].
/// Trả về `Vec::new()` khi cây đạt chuẩn 100%.
pub fn audit_semantics_tree(tree: &SemanticsTree) -> Vec<AriaViolation> {
    let mut violations = Vec::new();
    let mut nodes_by_id: HashMap<NodeId, &SemanticsNode> = HashMap::with_capacity(tree.nodes.len());

    // 1. Trùng ID & tồn tại root
    for node in &tree.nodes {
        if nodes_by_id.insert(node.id, node).is_some() {
            violations.push(AriaViolation::new(
                node.id,
                AriaViolationKind::DuplicateNodeId,
            ));
        }
    }

    if !nodes_by_id.contains_key(&tree.root) {
        violations.push(AriaViolation::new(
            tree.root,
            AriaViolationKind::MissingRoot,
        ));
        return violations;
    }

    // 2. Xây bảng cha-con, phát hiện dangling child & multiple parents / cycle
    let mut parent_map: HashMap<NodeId, NodeId> = HashMap::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        for &cid in &node.children {
            if !nodes_by_id.contains_key(&cid) {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DanglingChild(cid),
                ));
                continue;
            }
            if cid == tree.root || parent_map.insert(cid, node.id).is_some() {
                violations.push(AriaViolation::new(
                    cid,
                    AriaViolationKind::MultipleParentsOrCycle,
                ));
            }
        }
    }

    // 3. Duyệt từ root để phát hiện node mồ côi (orphan) hoặc chu trình rời
    let mut reachable = HashSet::with_capacity(tree.nodes.len());
    let mut stack = vec![tree.root];
    while let Some(id) = stack.pop() {
        if !reachable.insert(id) {
            continue;
        }
        if let Some(node) = nodes_by_id.get(&id) {
            for &cid in &node.children {
                if nodes_by_id.contains_key(&cid) {
                    stack.push(cid);
                }
            }
        }
    }
    for node in &tree.nodes {
        if !reachable.contains(&node.id) {
            violations.push(AriaViolation::new(node.id, AriaViolationKind::OrphanNode));
        }
    }

    // 4. Kiểm tra Focus hợp lệ
    if let Some(fid) = tree.focused {
        match nodes_by_id.get(&fid) {
            None => violations.push(AriaViolation::new(fid, AriaViolationKind::InvalidFocus)),
            Some(fnode) if fnode.disabled && !fnode.focusable_when_disabled => violations.push(
                AriaViolation::new(fid, AriaViolationKind::FocusedDisabledNode),
            ),
            _ => {}
        }
    }

    // 5. Kiểm tra từng node theo WAI-ARIA 1.2 Roles, States, Context & Relationships
    for node in &tree.nodes {
        // 5a. Accessible Name
        if requires_accessible_name(node.role)
            && node.label.trim().is_empty()
            && node.labelled_by.is_empty()
        {
            violations.push(AriaViolation::new(
                node.id,
                AriaViolationKind::MissingAccessibleName,
            ));
        }

        // 5b. Required States & Properties (WAI-ARIA 1.2 Section 5.4)
        match node.role {
            Role::CheckBox | Role::Switch | Role::Radio if node.checked.is_none() => {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::MissingRequiredState("checked"),
                ));
            }
            Role::ComboBox if node.expanded.is_none() => {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::MissingRequiredState("expanded"),
                ));
            }
            Role::Tab if node.selected.is_none() => {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::MissingRequiredState("selected"),
                ));
            }
            Role::Slider | Role::SpinButton | Role::ScrollBar | Role::Meter => {
                if node.value.is_none() {
                    violations.push(AriaViolation::new(
                        node.id,
                        AriaViolationKind::MissingRequiredState("value"),
                    ));
                }
                if node.range.is_none() {
                    violations.push(AriaViolation::new(
                        node.id,
                        AriaViolationKind::MissingRequiredState("range"),
                    ));
                }
            }
            Role::Heading if node.level.is_none() => {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::MissingRequiredState("level"),
                ));
            }
            _ => {}
        }

        // Kiểm tra giá trị số & range hợp lệ
        if let Some(val) = node.value
            && !val.is_finite()
        {
            violations.push(AriaViolation::new(node.id, AriaViolationKind::InvalidRange));
        }
        if let Some(r) = node.range
            && (!r.min.is_finite()
                || !r.max.is_finite()
                || !r.step.is_finite()
                || r.min > r.max
                || r.step < 0.0)
        {
            violations.push(AriaViolation::new(node.id, AriaViolationKind::InvalidRange));
        }

        // Kiểm tra aria-level (1-based; Heading 1..=6, vai trò khác >= 1)
        if let Some(lvl) = node.level {
            let valid = match node.role {
                Role::Heading => (1..=6).contains(&lvl),
                _ => lvl >= 1,
            };
            if !valid {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::InvalidLevel(lvl),
                ));
            }
        }

        // Kiểm tra aria-posinset & aria-setsize (1-based)
        let parent_id = parent_map.get(&node.id).copied();
        let parent_node = parent_id.and_then(|pid| nodes_by_id.get(&pid).copied());
        if let Some(pos) = node.pos_in_set {
            let effective_size = node
                .set_size
                .or_else(|| parent_node.and_then(|p| p.set_size));
            if pos == 0 || effective_size.is_some_and(|sz| pos > sz) {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::InvalidSetPosition {
                        pos,
                        size: effective_size,
                    },
                ));
            }
        }

        // 5c. Required Context Role (quan hệ cha-con bắt buộc theo WAI-ARIA 1.2)
        let parent_role = parent_node.map(|p| p.role);
        let context_ok: Option<&'static str> = match node.role {
            Role::Tab if parent_role != Some(Role::TabList) => Some("TabList"),
            Role::ListItem
                if !has_ancestor_role(parent_id, &parent_map, &nodes_by_id, &[Role::List]) =>
            {
                Some("List")
            }
            Role::ListboxOption
                if !has_ancestor_role(parent_id, &parent_map, &nodes_by_id, &[Role::Listbox]) =>
            {
                Some("Listbox")
            }
            Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio
                if !has_ancestor_role(
                    parent_id,
                    &parent_map,
                    &nodes_by_id,
                    &[Role::Menu, Role::MenuBar],
                ) =>
            {
                Some("Menu or MenuBar")
            }
            Role::TreeItem
                if !has_ancestor_role(
                    parent_id,
                    &parent_map,
                    &nodes_by_id,
                    &[Role::Tree, Role::TreeItem],
                ) =>
            {
                Some("Tree or TreeItem")
            }
            Role::GridCell | Role::ColumnHeader | Role::RowHeader
                if parent_role != Some(Role::GridRow) =>
            {
                Some("GridRow")
            }
            Role::GridRow
                if !has_ancestor_role(parent_id, &parent_map, &nodes_by_id, &[Role::Grid]) =>
            {
                Some("Grid")
            }
            Role::Radio
                if !has_ancestor_role(
                    parent_id,
                    &parent_map,
                    &nodes_by_id,
                    &[Role::RadioGroup],
                ) =>
            {
                Some("RadioGroup")
            }
            _ => None,
        };
        if let Some(expected) = context_ok {
            violations.push(AriaViolation::new(
                node.id,
                AriaViolationKind::InvalidRequiredContext {
                    expected,
                    actual_parent: parent_role,
                },
            ));
        }

        // 5d. Relationships integrity (không được trỏ tới NodeId không tồn tại)
        for &target in &node.labelled_by {
            if !nodes_by_id.contains_key(&target) {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DanglingRelation {
                        relation: "labelled_by",
                        target,
                    },
                ));
            }
        }
        for &target in &node.described_by {
            if !nodes_by_id.contains_key(&target) {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DanglingRelation {
                        relation: "described_by",
                        target,
                    },
                ));
            }
        }
        for &target in &node.controls {
            if !nodes_by_id.contains_key(&target) {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DanglingRelation {
                        relation: "controls",
                        target,
                    },
                ));
            }
        }
        if let Some(target) = node.active_descendant {
            match nodes_by_id.get(&target) {
                None => violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DanglingRelation {
                        relation: "active_descendant",
                        target,
                    },
                )),
                Some(t) if t.disabled => violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DisabledActiveDescendant(target),
                )),
                _ => {}
            }
        }
        if let Some(target) = node.error_message {
            if !nodes_by_id.contains_key(&target) {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::DanglingRelation {
                        relation: "error_message",
                        target,
                    },
                ));
            }
            if node.invalid.is_none() {
                violations.push(AriaViolation::new(
                    node.id,
                    AriaViolationKind::ErrorMessageWithoutInvalid,
                ));
            }
        }
    }

    violations
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_audits_valid_aria_1_2_semantics_tree() {
        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(1)));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([
                NodeId(1),
                NodeId(2),
                NodeId(3),
            ]),
        );
        tree.push(
            SemanticsNode::new(NodeId(1), Role::Slider, "Volume")
                .with_numeric(65.0, 0.0, 100.0, 1.0)
                .with_value_text("65%")
                .with_orientation(Orientation::Horizontal)
                .with_confirm("Đổi âm lượng hệ thống"),
        );
        tree.push(
            SemanticsNode::new(NodeId(2), Role::CheckBox, "Accept terms")
                .with_checked(CheckedState::Indeterminate)
                .with_required(true),
        );
        tree.push(
            SemanticsNode::new(NodeId(3), Role::Status, "Saved")
                .with_live(LiveRegion::Polite)
                .with_live_atomic(true),
        );

        assert!(tree.is_valid());
        assert!(
            tree.audit().is_empty(),
            "Audit phải sạch: {:?}",
            tree.audit()
        );
        let slider = tree.find(NodeId(1)).unwrap();
        assert_eq!(slider.role, Role::Slider);
        assert_eq!(slider.value, Some(65.0));
        assert_eq!(slider.value_text.as_deref(), Some("65%"));
        assert_eq!(
            slider.agent.confirm.as_deref(),
            Some("Đổi âm lượng hệ thống")
        );
        assert_eq!(
            tree.find(NodeId(2)).unwrap().checked,
            Some(CheckedState::Indeterminate)
        );
    }

    #[test]
    fn autofill_purposes_round_trip_every_html_token() {
        assert_eq!(AutofillPurpose::ALL.len(), 54);
        for purpose in AutofillPurpose::ALL {
            let token = purpose.as_str();
            assert_eq!(
                AutofillPurpose::from_token(token),
                Some(*purpose),
                "token={token}"
            );
            assert_eq!(
                AutofillPurpose::from_token(&token.to_ascii_uppercase()),
                Some(*purpose),
                "token phải parse case-insensitive"
            );
            assert!(!token.is_empty() && !token.contains(' '), "token={token}");
        }

        // `comment` từng bị ghi sai trong docs: HTML không có token này.
        assert_eq!(AutofillPurpose::from_token("comment"), None);
        assert_eq!(AutofillPurpose::from_token(""), None);

        let node = SemanticsNode::new(NodeId(9), Role::TextInput, "Email")
            .with_autofill(AutofillPurpose::Email);
        assert_eq!(node.autofill, Some(AutofillPurpose::Email));
    }
}
