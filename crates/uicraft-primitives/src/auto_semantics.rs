//! **Auto-Semantics 100% (`uicraft-primitives`)**:
//! Bổ sung các phương thức `semantics_node` / `semantics_nodes` chuẩn **WAI-ARIA 1.2** trực tiếp
//! lên toàn bộ 25 primitives Wave 1–4, đảm bảo **40/40 primitives** trong `uicraft-primitives` đều có thể
//! tự xuất cây `SemanticsNode` vượt qua `audit_semantics_tree()` với **0 vi phạm**!

use std::borrow::Cow;

use uicraft_behaviors::{
    CheckedState, LiveRegion, NodeId, Orientation, PopupKind, Rect, Role, SemanticsNode,
};

use crate::{
    Accordion, AlertDialog, Button, Calendar, CalendarDate, CalendarSelectionMode, Checkbox,
    Collapsible, ColorPicker, CommandItem, CommandPalette, DatePicker, Dialog, Dropdown, Listbox,
    NumberInput, OtpInput, Popover, RadioGroup, Resizable, ScrollArea, Slider, Switch, Tabs,
    TextInput, ToastItem, ToastQueue, ToastTone, Toolbar, Tooltip, Tree,
};

impl Checkbox {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id(), Role::CheckBox, label)
            .with_bounds(bounds)
            .with_checked(self.state())
            .with_disabled(self.is_disabled())
    }
}

impl Switch {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id(), Role::Switch, label)
            .with_bounds(bounds)
            .with_checked(if self.is_on() {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            })
            .with_disabled(self.is_disabled())
    }
}

impl Slider {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id(), Role::Slider, label)
            .with_bounds(bounds)
            .with_orientation(self.orientation())
            .with_numeric(self.value(), self.min, self.max, self.step)
            .with_disabled(self.is_disabled())
    }

    pub fn semantics_node_with_value_text(
        &self,
        label: impl Into<Cow<'static, str>>,
        value_text: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let value_text: Cow<'static, str> = value_text.into();
        let node = self.semantics_node(label, bounds);
        if value_text.is_empty() {
            node
        } else {
            node.with_value_text(value_text.into_owned())
        }
    }
}

impl TextInput {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let role = if self.is_search() {
            Role::SearchBox
        } else if self.is_multiline() {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        let mut node = SemanticsNode::new(self.id(), role, label)
            .with_bounds(bounds)
            .with_text_value(self.text())
            .with_disabled(self.disabled)
            .with_read_only(self.readonly)
            .with_required(self.required);
        if let Some(purpose) = self.autocomplete() {
            node = node.with_autofill(purpose);
        }
        // `aria-errormessage` chỉ có hiệu lực khi `aria-invalid=true` (ARIA 1.2 + audit rule).
        if self.visible_validation() != crate::ValidationState::Valid
            && let Some(error_id) = self.error_message()
        {
            node = node.with_error_message(error_id);
        }
        node
    }
}

impl NumberInput {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let draft = self.draft_value();
        let node = SemanticsNode::new(self.input_id(), Role::SpinButton, label)
            .with_bounds(bounds)
            .with_numeric(
                draft.unwrap_or_else(|| self.value()),
                self.min(),
                self.max(),
                self.step(),
            )
            .with_value_text(self.text());
        if draft.is_none() {
            node.with_invalid(uicraft_behaviors::InvalidState::True)
        } else {
            node
        }
    }
}

impl Resizable {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let min = if self.is_collapsible() {
            0.0
        } else {
            self.min_size()
        };
        let value_text = if self.is_collapsed() {
            "Collapsed".to_owned()
        } else {
            format!("{} px", self.primary_size().round() as i64)
        };
        let node = SemanticsNode::new(self.handle_id, Role::Splitter, label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled())
            .with_orientation(self.separator_orientation())
            .with_numeric(self.primary_size(), min, self.max_size(), self.step())
            .with_value_text(value_text);
        if let Some(pane_id) = self.controls() {
            node.with_controls([pane_id])
        } else {
            node
        }
    }

    pub fn semantics_node_controlling(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        primary_pane_id: NodeId,
    ) -> SemanticsNode {
        self.semantics_node(label, bounds)
            .with_controls([primary_pane_id])
    }
}

impl ScrollArea {
    pub fn area_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> SemanticsNode {
        SemanticsNode::new(self.area_id, Role::Region, label)
            .with_bounds(bounds)
            .with_children(children)
    }

    pub fn vertical_scrollbar_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let max_y = self.model.max_scroll_y().max(0.0);
        let pct = (self.scroll_progress_y() * 100.0).round() as u32;
        SemanticsNode::new(self.v_thumb_id, Role::ScrollBar, label)
            .with_bounds(bounds)
            .with_orientation(Orientation::Vertical)
            .with_controls([self.area_id])
            .with_numeric(self.offset_y(), 0.0, max_y, 40.0)
            .with_value_text(format!("{pct}%"))
    }

    pub fn semantics_nodes(
        &self,
        area_label: impl Into<Cow<'static, str>>,
        area_bounds: Rect,
        thumb_bounds: Rect,
    ) -> [SemanticsNode; 2] {
        [
            self.area_semantics(area_label, area_bounds, [self.v_thumb_id]),
            self.vertical_scrollbar_semantics("Vertical Scrollbar", thumb_bounds),
        ]
    }
}

impl Collapsible {
    pub fn trigger_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let open = self.is_open();
        let mut trigger = SemanticsNode::new(self.trigger_id(), Role::Button, label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled())
            .with_expanded(open);
        if open {
            trigger = trigger.with_controls([self.content_id()]);
        }
        trigger
    }

    pub fn content_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        if !self.is_open() {
            return None;
        }
        let mut node = SemanticsNode::new(self.content_id(), Role::Region, label)
            .with_bounds(bounds)
            .with_children(children);
        if node.label.is_empty() {
            node.labelled_by.push(self.trigger_id());
        }
        Some(node)
    }

    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        content_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        content_bounds: Rect,
        content_children: impl IntoIterator<Item = NodeId>,
    ) -> Vec<SemanticsNode> {
        let mut nodes = vec![self.trigger_semantics(trigger_label, trigger_bounds)];
        nodes.extend(self.content_semantics(content_label, content_bounds, content_children));
        nodes
    }
}

impl Accordion {
    pub fn trigger_semantics(
        &self,
        trigger_id: NodeId,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        let section = self
            .sections()
            .iter()
            .find(|section| section.trigger_id == trigger_id)?;
        let open = self.is_open(trigger_id);
        let locked = self.is_locked(trigger_id);
        let mut node = SemanticsNode::new(trigger_id, Role::Button, label)
            .with_bounds(bounds)
            .with_expanded(open)
            .with_disabled(section.disabled || locked)
            .with_focusable_when_disabled(locked);
        if open {
            node = node.with_controls([section.content_id]);
        }
        Some(node)
    }

    pub fn heading_semantics(
        &self,
        heading_id: NodeId,
        trigger_id: NodeId,
        level: usize,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        self.contains(trigger_id).then(|| {
            SemanticsNode::new(heading_id, Role::Heading, "")
                .with_bounds(bounds)
                .with_level(level)
                .with_labelled_by([trigger_id])
                .with_children([trigger_id])
        })
    }

    pub fn panel_semantics(&self, trigger_id: NodeId, bounds: Rect) -> Option<SemanticsNode> {
        if !self.is_open(trigger_id) {
            return None;
        }
        let section = self
            .sections()
            .iter()
            .find(|section| section.trigger_id == trigger_id)?;
        Some(
            SemanticsNode::new(section.content_id, Role::Region, "")
                .with_bounds(bounds)
                .with_labelled_by([trigger_id]),
        )
    }

    /// Flat semantics for existing hosts. Mount heading and panel nodes with the part helpers
    /// when the host provides heading IDs and document levels.
    pub fn semantics_nodes(
        &self,
        container_id: NodeId,
        container_label: impl Into<Cow<'static, str>>,
        section_label: impl Fn(NodeId) -> Cow<'static, str>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut child_ids = Vec::with_capacity(self.sections.len() * 2);
        for sec in &self.sections {
            child_ids.push(sec.trigger_id);
            if self.is_open(sec.trigger_id) {
                child_ids.push(sec.content_id);
            }
        }
        let mut nodes = Vec::with_capacity(child_ids.len() + 1);
        nodes.push(
            SemanticsNode::new(container_id, Role::Region, container_label)
                .with_bounds(bounds_for(container_id))
                .with_children(child_ids),
        );
        for sec in &self.sections {
            nodes.extend(self.trigger_semantics(
                sec.trigger_id,
                section_label(sec.trigger_id),
                bounds_for(sec.trigger_id),
            ));
            if self.is_open(sec.trigger_id)
                && let Some(mut panel) =
                    self.panel_semantics(sec.trigger_id, bounds_for(sec.content_id))
            {
                panel.label = section_label(sec.content_id);
                nodes.push(panel);
            }
        }
        nodes
    }
}

impl Dialog {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.id(), Role::Dialog, label)
                .with_bounds(bounds)
                .with_modal(true)
                .with_children(children)
        })
    }
}

impl AlertDialog {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.id(), Role::AlertDialog, label)
                .with_bounds(bounds)
                .with_modal(true)
                .with_children(children)
        })
    }

    pub fn semantics_node_labelled(
        &self,
        title_id: NodeId,
        description_id: NodeId,
        bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.id(), Role::AlertDialog, "")
                .with_bounds(bounds)
                .with_modal(true)
                .with_labelled_by([title_id])
                .with_described_by([description_id])
                .with_children(children)
        })
    }
}

impl Popover {
    pub fn trigger_semantics_node(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
    ) -> SemanticsNode {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
            .with_bounds(trigger_bounds)
            .with_disabled(self.is_disabled())
            .with_expanded(self.is_open());
        if self.is_open() {
            trig = trig.with_controls([self.content_id]);
        }
        trig
    }

    pub fn content_semantics_node_labelled(
        &self,
        title_id: NodeId,
        description_id: NodeId,
        content_bounds: Rect,
        children: impl IntoIterator<Item = NodeId>,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.content_id, Role::Dialog, "")
                .with_bounds(content_bounds)
                .with_modal(false)
                .with_labelled_by([title_id])
                .with_described_by([description_id])
                .with_children(children)
        })
    }

    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        content_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        content_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let trig = self.trigger_semantics_node(trigger_label, trigger_bounds);
        if !self.is_open() {
            return vec![trig];
        }
        let content = SemanticsNode::new(self.content_id, Role::Dialog, content_label)
            .with_bounds(content_bounds)
            .with_modal(false)
            .with_children(self.inner_ids.iter().copied());
        vec![trig, content]
    }
}

impl Tooltip {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        self.is_open().then(|| {
            SemanticsNode::new(self.disclosure.target(), Role::Tooltip, label).with_bounds(bounds)
        })
    }

    pub fn attach_described_by(&self, mut node: SemanticsNode) -> SemanticsNode {
        if self.is_open() {
            let id = self.tooltip_id();
            if !node.described_by.contains(&id) {
                node.described_by.push(id);
            }
        }
        node
    }
}

impl ToastQueue {
    pub fn toast_semantics_node(&self, item: &ToastItem, bounds: Rect) -> SemanticsNode {
        let (role, live) = match item.tone {
            ToastTone::Error => (Role::Alert, LiveRegion::Assertive),
            ToastTone::Info | ToastTone::Success => (Role::Status, LiveRegion::Polite),
        };
        let label = match item
            .description
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
        {
            Some(desc) if !item.title.trim().is_empty() => format!("{}: {desc}", item.title),
            Some(desc) => desc.to_owned(),
            None => item.title.clone(),
        };
        let mut children = Vec::new();
        if let Some(action_id) = item.action_id {
            children.push(action_id);
        }
        if let Some(dismiss_id) = item.dismiss_id {
            children.push(dismiss_id);
        }
        SemanticsNode::new(item.id, role, label)
            .with_bounds(bounds)
            .with_live(live)
            .with_live_atomic(true)
            .with_children(children)
    }

    pub fn semantics_nodes(&self, bounds_for: impl Fn(NodeId) -> Rect) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.items().len() * 3);
        for item in self.items() {
            nodes.push(self.toast_semantics_node(item, bounds_for(item.id)));
            if let Some(action_id) = item.action_id {
                let action_label = item
                    .action_label
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Action")
                    .to_owned();
                nodes.push(
                    SemanticsNode::new(action_id, Role::Button, action_label)
                        .with_bounds(bounds_for(action_id)),
                );
            }
            if let Some(dismiss_id) = item.dismiss_id {
                nodes.push(
                    SemanticsNode::new(dismiss_id, Role::Button, "Dismiss notification")
                        .with_bounds(bounds_for(dismiss_id)),
                );
            }
        }
        nodes
    }
}

impl Toolbar {
    pub fn container_semantics(
        &self,
        toolbar_id: NodeId,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(toolbar_id, Role::Toolbar, label)
            .with_bounds(bounds)
            .with_orientation(Orientation::Horizontal)
            .with_children(self.items().iter().map(|item| item.id))
    }

    pub fn button_semantics(
        &self,
        id: NodeId,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(id, Role::Button, label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled(id))
    }

    pub fn semantics_nodes(
        &self,
        toolbar_id: NodeId,
        toolbar_label: impl Into<Cow<'static, str>>,
        items: &[(NodeId, Cow<'static, str>, bool)],
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(items.len() + 1);
        nodes.push(
            self.container_semantics(toolbar_id, toolbar_label, bounds_for(toolbar_id))
                .with_children(items.iter().map(|(id, _, _)| *id)),
        );
        for (id, label, disabled) in items {
            let mut button = self.button_semantics(*id, label.clone(), bounds_for(*id));
            button.disabled |= *disabled;
            nodes.push(button);
        }
        nodes
    }
}

impl Tabs {
    pub fn semantics_nodes(
        &self,
        tablist_id: NodeId,
        tablist_label: impl Into<Cow<'static, str>>,
        tabs: &[(NodeId, Cow<'static, str>, bool)],
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(tabs.len() + 1);
        nodes.push(
            SemanticsNode::new(tablist_id, Role::TabList, tablist_label)
                .with_bounds(bounds_for(tablist_id))
                .with_orientation(self.orientation())
                .with_children(tabs.iter().map(|(id, _, _)| *id)),
        );
        let len = tabs.len();
        for (idx, (id, label, disabled)) in tabs.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(*id, Role::Tab, label.clone())
                    .with_bounds(bounds_for(*id))
                    .with_disabled(*disabled)
                    .with_selected(self.is_selected(*id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }
}

impl RadioGroup {
    pub fn semantics_nodes(
        &self,
        group_id: NodeId,
        group_label: impl Into<Cow<'static, str>>,
        items: &[(NodeId, Cow<'static, str>, bool)],
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(items.len() + 1);
        nodes.push(
            SemanticsNode::new(group_id, Role::RadioGroup, group_label)
                .with_bounds(bounds_for(group_id))
                .with_orientation(self.orientation())
                .with_children(items.iter().map(|(id, _, _)| *id)),
        );
        let len = items.len();
        for (idx, (id, label, disabled)) in items.iter().enumerate() {
            let checked = if self.is_selected(*id) {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            };
            nodes.push(
                SemanticsNode::new(*id, Role::Radio, label.clone())
                    .with_bounds(bounds_for(*id))
                    .with_disabled(*disabled)
                    .with_checked(checked)
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }
}

impl Listbox {
    pub fn container_semantics(
        &self,
        listbox_id: NodeId,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(listbox_id, Role::Listbox, label)
            .with_bounds(bounds)
            .with_multiselectable(self.is_multiselectable())
            .with_orientation(self.orientation())
            .with_children(self.items.iter().map(|i| i.id))
            .with_set_size(self.items.len())
    }

    pub fn option_semantics(&self, index: usize, bounds: Rect) -> Option<SemanticsNode> {
        let item = self.items.get(index)?;
        Some(
            SemanticsNode::new(item.id, Role::ListboxOption, item.label.clone())
                .with_bounds(bounds)
                .with_disabled(item.disabled)
                .with_selected(self.is_selected(item.id))
                .with_pos_in_set(index + 1)
                .with_set_size(self.items.len()),
        )
    }

    pub fn semantics_nodes(
        &self,
        listbox_id: NodeId,
        listbox_label: impl Into<Cow<'static, str>>,
        multiselectable: bool,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let len = self.items.len();
        let mut nodes = Vec::with_capacity(len + 1);
        nodes.push(
            self.container_semantics(listbox_id, listbox_label, bounds_for(listbox_id))
                .with_multiselectable(multiselectable),
        );
        for (idx, item) in self.items.iter().enumerate() {
            if let Some(node) = self.option_semantics(idx, bounds_for(item.id)) {
                nodes.push(node);
            }
        }
        nodes
    }
}

impl Dropdown {
    pub fn trigger_semantics(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled())
            .with_has_popup(PopupKind::Menu)
            .with_expanded(self.is_open());
        if self.is_open() {
            trig = trig.with_controls([self.menu_id]);
        }
        trig
    }

    pub fn popup_semantics(
        &self,
        menu_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        if !self.is_open() {
            return Vec::new();
        }
        let len = self.items.len();
        let mut nodes = Vec::with_capacity(len + 1);
        nodes.push(
            SemanticsNode::new(self.menu_id, Role::Menu, menu_label)
                .with_bounds(bounds_for(self.menu_id))
                .with_children(self.items.iter().map(|i| i.id))
                .with_set_size(len),
        );
        for (idx, item) in self.items.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(item.id, Role::MenuItem, item.label.clone())
                    .with_bounds(bounds_for(item.id))
                    .with_disabled(item.disabled)
                    .with_focusable_when_disabled(item.disabled)
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }

    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let trig = self.trigger_semantics(trigger_label, bounds_for(self.trigger_id));
        if !self.is_open() {
            return vec![trig];
        }
        let mut nodes = Vec::with_capacity(self.items.len() + 2);
        nodes.push(trig);
        nodes.extend(self.popup_semantics("Dropdown Menu", bounds_for));
        nodes
    }
}

impl CommandPalette {
    pub fn semantics_nodes(
        &self,
        listbox_id: NodeId,
        dialog_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        if !self.is_open() {
            return Vec::new();
        }
        let filtered = self.filtered_commands();
        let len = filtered.len();
        let mut nodes = Vec::with_capacity(len + 2);
        nodes.push(
            SemanticsNode::new(self.palette_id, Role::Dialog, dialog_label)
                .with_bounds(bounds_for(self.palette_id))
                .with_modal(true)
                .with_children([listbox_id]),
        );
        nodes.push(
            SemanticsNode::new(listbox_id, Role::Listbox, "Commands")
                .with_bounds(bounds_for(listbox_id))
                .with_children(filtered.iter().map(|c| c.id))
                .with_set_size(len),
        );
        for (idx, cmd) in filtered.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(cmd.id, Role::ListboxOption, cmd.label.clone())
                    .with_bounds(bounds_for(cmd.id))
                    .with_disabled(cmd.disabled)
                    .with_selected(self.highlighted() == Some(cmd.id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }

    /// WAI-ARIA 1.2 Modal Dialog + Editable Combobox with List Autocomplete + Listbox semantics.
    #[allow(clippy::too_many_arguments)]
    pub fn semantics_nodes_with_combobox(
        &self,
        input_id: NodeId,
        listbox_id: NodeId,
        dialog_label: impl Into<Cow<'static, str>>,
        input_label: impl Into<Cow<'static, str>>,
        placeholder: impl Into<String>,
        visible_items: &[&CommandItem],
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        if !self.is_open() {
            return Vec::new();
        }
        let filtered = self.filtered_commands();
        let len = filtered.len();
        let close = self.close_button();
        let mut nodes = Vec::with_capacity(visible_items.len() + 5);
        nodes.push(
            SemanticsNode::new(self.palette_id, Role::Dialog, dialog_label)
                .with_bounds(bounds_for(self.palette_id))
                .with_modal(true)
                .with_children(
                    [input_id]
                        .into_iter()
                        .chain(close.map(Button::id))
                        .chain([listbox_id])
                        .chain(self.status_id()),
                ),
        );

        let placeholder = placeholder.into();
        let mut combobox = SemanticsNode::new(input_id, Role::ComboBox, input_label)
            .with_bounds(bounds_for(input_id))
            .with_focusable(true)
            .with_expanded(true)
            .with_controls([listbox_id])
            .with_text_value(self.query());
        if !placeholder.is_empty() {
            combobox = combobox.with_placeholder(placeholder);
        }
        if let Some(active) = self.active_option()
            && visible_items
                .iter()
                .any(|item| item.id == active && !item.disabled)
        {
            combobox = combobox.with_active_descendant(active);
        }
        nodes.push(combobox);

        nodes.push(
            SemanticsNode::new(listbox_id, Role::Listbox, "Commands")
                .with_bounds(bounds_for(listbox_id))
                .with_orientation(Orientation::Vertical)
                .with_set_size(len)
                .with_children(visible_items.iter().map(|item| item.id)),
        );

        for cmd in visible_items {
            let mut node = SemanticsNode::new(cmd.id, Role::ListboxOption, cmd.label.clone())
                .with_bounds(bounds_for(cmd.id))
                .with_disabled(cmd.disabled)
                .with_selected(self.highlighted() == Some(cmd.id))
                .with_set_size(len);
            if let Some(index) = filtered.iter().position(|item| item.id == cmd.id) {
                node = node.with_pos_in_set(index + 1);
            }
            nodes.push(node);
        }
        if let Some(button) = close {
            nodes.push(
                button
                    .semantics_node("Close command palette", bounds_for(button.id()))
                    .with_focusable(true),
            );
        }
        if let Some(id) = self.status_id() {
            let label = match len {
                0 => "No commands found".to_owned(),
                1 => "1 command found".to_owned(),
                count => format!("{count} commands found"),
            };
            nodes.push(
                SemanticsNode::new(id, Role::Status, label)
                    .with_bounds(bounds_for(id))
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            );
        }
        nodes
    }
}

impl Tree {
    pub fn tree_semantics(
        &self,
        tree_id: NodeId,
        tree_label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let rows = self.visible_rows();
        SemanticsNode::new(tree_id, Role::Tree, tree_label)
            .with_bounds(bounds)
            .with_orientation(Orientation::Vertical)
            .with_children(rows.iter().map(|r| r.id))
    }

    pub fn item_semantics(
        &self,
        row: &uicraft_behaviors::VisibleTreeRow,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut item = SemanticsNode::new(row.id, Role::TreeItem, label)
            .with_bounds(bounds)
            .with_disabled(row.disabled)
            .with_selected(self.is_selected(row.id))
            .with_level(row.depth + 1);
        if let Some((pos, size)) = self.sibling_position(row.id) {
            item = item.with_pos_in_set(pos).with_set_size(size);
        }
        if row.has_children {
            item = item.with_expanded(row.is_expanded);
        }
        if self.is_checkable() {
            item = item.with_checked(self.checked_state(row.id));
        }
        item
    }

    pub fn semantics_nodes(
        &self,
        tree_id: NodeId,
        tree_label: impl Into<Cow<'static, str>>,
        label_for: impl Fn(NodeId) -> Cow<'static, str>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let rows = self.visible_rows();
        let mut nodes = Vec::with_capacity(rows.len() + 1);
        nodes.push(self.tree_semantics(tree_id, tree_label, bounds_for(tree_id)));
        for row in rows {
            nodes.push(self.item_semantics(&row, label_for(row.id), bounds_for(row.id)));
        }
        nodes
    }
}

impl Calendar {
    pub fn grid_semantics(
        &self,
        grid_id: NodeId,
        label: impl Into<Cow<'static, str>>,
        labelled_by: Option<NodeId>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut node = SemanticsNode::new(grid_id, Role::Grid, label)
            .with_bounds(bounds)
            .with_multiselectable(self.mode() == CalendarSelectionMode::Range)
            .with_children((1..=self.week_count()).map(|row| self.row_id(row)));
        if let Some(label_id) = labelled_by {
            node = node.with_labelled_by([label_id]);
        }
        node
    }

    pub fn day_semantics(&self, date: CalendarDate, bounds: Rect) -> SemanticsNode {
        let disabled = self.is_date_disabled(date);
        let unavailable = self.is_date_unavailable(date);
        let today = self.today() == Some(date);
        let mut node = SemanticsNode::new(self.day_id(date), Role::GridCell, self.day_label(date))
            .with_bounds(bounds)
            .with_column_index(self.column_for_date(date) + 1)
            .with_selected(self.is_date_selected(date))
            .with_disabled(disabled || unavailable)
            .with_focusable_when_disabled(!disabled && unavailable)
            .with_current_date(today);
        node = match (today, unavailable) {
            (true, true) => node.with_description(format!(
                "{}, {}",
                self.locale().today,
                self.locale().unavailable
            )),
            (true, false) => node.with_description(self.locale().today),
            (false, true) => node.with_description(self.locale().unavailable),
            (false, false) => node,
        };
        node
    }

    pub fn week_semantics(
        &self,
        row: usize,
        dates: impl IntoIterator<Item = CalendarDate>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.row_id(row + 1), Role::GridRow, "")
            .with_bounds(bounds)
            .with_children(dates.into_iter().map(|date| self.day_id(date)))
    }

    pub fn semantics_nodes(
        &self,
        grid_id: NodeId,
        grid_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let cells = self.month_cells();
        let mut nodes = Vec::with_capacity(cells.len() + 1 + self.week_count());
        nodes.push(self.grid_semantics(grid_id, grid_label, None, bounds_for(grid_id)));
        for week in cells.chunk_by(|a, b| a.1 == b.1) {
            let row = week[0].1;
            nodes.push(self.week_semantics(
                row,
                week.iter().map(|&(date, _, _)| date),
                bounds_for(self.row_id(row + 1)),
            ));
            for &(date, _, _) in week {
                nodes.push(self.day_semantics(date, bounds_for(self.day_id(date))));
            }
        }
        nodes
    }
}

impl DatePicker {
    pub fn trigger_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::ComboBox, label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled())
            .with_expanded(self.is_open());
        let formatted = self.formatted_value();
        if !formatted.is_empty() {
            trig = trig.with_value_text(formatted);
        }
        if self.is_open() {
            trig = trig.with_controls([self.popup_id]);
        }
        trig
    }

    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        grid_id: NodeId,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let trig = self.trigger_semantics(label, bounds_for(self.trigger_id));
        if !self.is_open() {
            return vec![trig];
        }
        let mut nodes = vec![
            trig,
            SemanticsNode::new(self.popup_id, Role::Dialog, "Calendar Popup")
                .with_bounds(bounds_for(self.popup_id))
                .with_modal(false)
                .with_children([grid_id]),
        ];
        nodes.extend(
            self.calendar()
                .semantics_nodes(grid_id, "Choose Date", bounds_for),
        );
        nodes
    }
}

impl OtpInput {
    pub fn group_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.root_id(), Role::Group, label)
            .with_bounds(bounds)
            .with_children(self.slot_ids().iter().copied())
    }

    pub fn slot_semantics(&self, index: usize, bounds: Rect) -> Option<SemanticsNode> {
        let id = *self.slot_ids().get(index)?;
        let len = self.slot_ids().len();
        let role = if self.is_masked() {
            Role::PasswordInput
        } else {
            Role::TextInput
        };
        let segment = if self.numeric_only {
            "Digit"
        } else {
            "Character"
        };
        let mut node =
            SemanticsNode::new(id, role, format!("OTP {segment} {} of {len}", index + 1))
                .with_bounds(bounds)
                .with_pos_in_set(index + 1)
                .with_set_size(len);
        if self.is_masked() {
            node = node.with_secret();
        }
        if let Some(ch) = self.display_slot(index) {
            node = node.with_text_value(ch.to_string());
        }
        Some(node)
    }

    pub fn semantics_nodes(
        &self,
        group_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let len = self.slot_ids().len();
        let mut nodes = Vec::with_capacity(len + 1);
        nodes.push(self.group_semantics(group_label, bounds_for(self.root_id())));
        nodes.extend(
            self.slot_ids()
                .iter()
                .enumerate()
                .filter_map(|(index, &id)| self.slot_semantics(index, bounds_for(id))),
        );
        nodes
    }
}

impl ColorPicker {
    pub fn group_semantics_node(
        &self,
        group_id: NodeId,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(group_id, Role::Group, label)
            .with_bounds(bounds)
            .with_value_text(self.hex())
            .with_disabled(self.is_disabled())
            .with_children(self.focus_order())
    }

    pub fn area_semantics_node(&self, bounds: Rect) -> SemanticsNode {
        let sat = (self.color().s * 100.0).round() + 0.0;
        SemanticsNode::new(
            self.area_id(),
            Role::Slider,
            "Color saturation and brightness",
        )
        .with_bounds(bounds)
        .with_numeric(sat, 0.0, 100.0, 5.0)
        .with_value_text(self.area_value_text())
        .with_disabled(self.is_disabled())
    }

    pub fn hue_semantics_node(&self, bounds: Rect) -> SemanticsNode {
        self.hue_slider()
            .semantics_node_with_value_text("Hue", self.hue_value_text(), bounds)
    }

    pub fn alpha_semantics_node(&self, bounds: Rect) -> SemanticsNode {
        self.alpha_slider()
            .semantics_node_with_value_text("Alpha", self.alpha_value_text(), bounds)
    }

    pub fn semantics_nodes(
        &self,
        group_id: NodeId,
        group_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        vec![
            self.group_semantics_node(group_id, group_label, bounds_for(group_id)),
            self.area_semantics_node(bounds_for(self.area_id())),
            self.hue_semantics_node(bounds_for(self.hue_id())),
            self.alpha_semantics_node(bounds_for(self.alpha_id())),
        ]
    }
}
