//! Primitive `Field` (Form Field + Label + Description + Live Error — chuẩn Ark UI / React Aria / UI SDK):
//! - Kết nối tự động 1 control (`TextInput`, `Select`, `NumberInput`, `Slider`...) với `label_id`,
//!   `description_id` (tùy chọn), và `error_id` (tùy chọn).
//! - Bọc sẵn [`FormField`] từ `uicraft-behaviors` (hiển thị lỗi sau khi blur hoặc submit).
//! - Tự động bơm đầy đủ WAI-ARIA 1.2: `aria-labelledby`, `aria-describedby`, `aria-errormessage`,
//!   `aria-required`, `aria-invalid`, `aria-disabled`, `aria-readonly`, kèm vùng `Role::Alert` (`Assertive`).
//!
//! Spec: React Aria / Ark UI / Vercel UI SDK Form Field

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FormField, InputEvent, InvalidState, LiveRegion, NodeId, PressBehavior, Rect, Role,
    SemanticsNode,
};

/// Tập thông tin liên kết ngữ nghĩa của một trường nhập liệu hoàn chỉnh.
#[derive(Debug, Clone)]
pub struct Field {
    group_id: NodeId,
    label_id: NodeId,
    control_id: NodeId,
    description_id: Option<NodeId>,
    error_id: Option<NodeId>,
    label: String,
    description: Option<String>,
    required: bool,
    disabled: bool,
    read_only: bool,
    form: FormField,
    label_press: PressBehavior,
}

impl Field {
    pub fn new(
        group_id: NodeId,
        label_id: NodeId,
        control_id: NodeId,
        label: impl Into<String>,
    ) -> Self {
        Self {
            group_id,
            label_id,
            control_id,
            description_id: None,
            error_id: None,
            label: label.into(),
            description: None,
            required: false,
            disabled: false,
            read_only: false,
            form: FormField::new(control_id, false),
            label_press: PressBehavior::new(),
        }
    }

    pub fn with_description(
        mut self,
        description_id: NodeId,
        description: impl Into<String>,
    ) -> Self {
        self.description_id = Some(description_id);
        self.description = Some(description.into());
        self
    }

    pub fn with_error_slot(mut self, error_id: NodeId) -> Self {
        self.error_id = Some(error_id);
        self
    }

    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self.form = FormField::new(self.control_id, required);
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.label_press.cancel();
        }
        self.disabled = disabled;
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn group_id(&self) -> NodeId {
        self.group_id
    }

    pub fn label_id(&self) -> NodeId {
        self.label_id
    }

    pub fn control_id(&self) -> NodeId {
        self.control_id
    }

    pub fn description_id(&self) -> Option<NodeId> {
        self.description_id
    }

    pub fn error_id(&self) -> Option<NodeId> {
        self.error_id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn is_required(&self) -> bool {
        self.required
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Gắn thông báo lỗi kiểm duyệt (chỉ hiển thị sau khi `mark_blurred` hoặc `mark_submitted`).
    pub fn set_error(&mut self, error: Option<impl Into<String>>) -> Vec<Effect> {
        self.form.set_error(error.map(Into::into))
    }

    pub fn mark_changed(&mut self) -> Vec<Effect> {
        self.form.mark_changed()
    }

    pub fn mark_blurred(&mut self) -> Vec<Effect> {
        self.form.mark_blurred()
    }

    pub fn mark_submitted(&mut self) -> Vec<Effect> {
        self.form.mark_submitted()
    }

    pub fn visible_error(&self) -> Option<&str> {
        self.form.visible_error()
    }

    pub fn is_invalid(&self) -> bool {
        self.visible_error().is_some()
    }

    /// Focus the associated control when the primary pointer is released on its label.
    pub fn handle_label_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let effects = match event {
            InputEvent::PointerDown { button, target, .. } => self
                .label_press
                .pointer_down(*button, target.filter(|id| *id == self.label_id)),
            InputEvent::PointerUp { button, target, .. } => {
                self.label_press.pointer_up(*button, *target)
            }
            InputEvent::WindowFocused(false) => self.label_press.cancel(),
            _ => Vec::new(),
        };
        if effects.contains(&Effect::Activated(self.label_id)) {
            vec![Effect::SetFocus(self.control_id)]
        } else {
            Vec::new()
        }
    }

    /// Gắn toàn bộ thuộc tính ARIA 1.2 của `Field` lên `SemanticsNode` của control con.
    pub fn decorate_control(&self, node: SemanticsNode) -> SemanticsNode {
        self.decorate_control_with_messages(
            node,
            self.description_id.into_iter().chain(self.error_id),
        )
    }

    /// Decorate a control using only the configured description and error IDs that will be mounted.
    pub fn decorate_control_with_messages(
        &self,
        mut node: SemanticsNode,
        message_ids: impl IntoIterator<Item = NodeId>,
    ) -> SemanticsNode {
        node.labelled_by = vec![self.label_id];
        node.required |= self.required;
        node.disabled |= self.disabled;
        node.read_only |= self.read_only;
        node.described_by
            .retain(|id| Some(*id) != self.description_id && Some(*id) != self.error_id);
        if self.error_id.is_some() && node.error_message == self.error_id {
            node.error_message = None;
        }
        if self.is_invalid() {
            node.invalid = Some(InvalidState::True);
        }
        for id in message_ids {
            if Some(id) == self.error_id && self.is_invalid() {
                node.error_message = Some(id);
            } else if Some(id) != self.description_id {
                continue;
            }
            if !node.described_by.contains(&id) {
                node.described_by.push(id);
            }
        }
        node
    }

    pub fn label_semantics(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.label_id, Role::Label, self.label.clone()).with_bounds(bounds)
    }

    pub fn description_semantics(&self, bounds: Rect) -> Option<SemanticsNode> {
        Some(
            SemanticsNode::new(self.description_id?, Role::Label, self.description.clone()?)
                .with_bounds(bounds),
        )
    }

    pub fn error_semantics(&self, bounds: Rect) -> Option<SemanticsNode> {
        Some(
            SemanticsNode::new(
                self.error_id?,
                Role::Alert,
                self.visible_error()?.to_owned(),
            )
            .with_bounds(bounds)
            .with_live(LiveRegion::Assertive)
            .with_live_atomic(true),
        )
    }

    /// Xuất các `SemanticsNode` cho khung Field (`Group`), `Label`, `Description` (nếu có) và `Alert` lỗi (nếu đang hiện).
    pub fn semantics_nodes(
        &self,
        group_bounds: Rect,
        label_bounds: Rect,
        description_bounds: Option<Rect>,
        error_bounds: Option<Rect>,
    ) -> Vec<SemanticsNode> {
        let mut children = vec![self.label_id, self.control_id];
        if let Some(desc_id) = self.description_id {
            children.push(desc_id);
        }
        if self.visible_error().is_some()
            && let Some(err_id) = self.error_id
        {
            children.push(err_id);
        }

        let mut out = Vec::with_capacity(4);
        out.push(
            SemanticsNode::new(self.group_id, Role::Group, Cow::Owned(self.label.clone()))
                .with_bounds(group_bounds)
                .with_children(children),
        );
        out.push(self.label_semantics(label_bounds));
        out.extend(self.description_semantics(description_bounds.unwrap_or_default()));
        out.extend(self.error_semantics(error_bounds.unwrap_or_default()));
        out
    }
}
