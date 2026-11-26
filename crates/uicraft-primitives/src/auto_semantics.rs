//! **Auto-Semantics 100% (`uicraft-primitives`)**:
//! Bổ sung các phương thức `semantics_node` / `semantics_nodes` chuẩn **WAI-ARIA 1.2** trực tiếp
//! lên toàn bộ 25 primitives Wave 1–4, đảm bảo **40/40 primitives** trong `uicraft-primitives` đều có thể
//! tự xuất cây `SemanticsNode` vượt qua `audit_semantics_tree()` với **0 vi phạm**!

use std::borrow::Cow;

use uicraft_behaviors::{CheckedState, LiveRegion, NodeId, Orientation, Rect, Role, SemanticsNode};

use crate::{
    Accordion, AlertDialog, Calendar, Checkbox, Collapsible, ColorPicker, CommandPalette,
    DatePicker, Dialog, Dropdown, Listbox, NumberInput, OtpInput, Popover, RadioGroup, Resizable,
    ScrollArea, Slider, Switch, Tabs, TextInput, ToastQueue, Toolbar, Tooltip, Tree,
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
            .with_orientation(Orientation::Horizontal)
            .with_numeric(self.value(), self.min, self.max, self.step)
    }
}

impl TextInput {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let role = if self.is_multiline() {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        SemanticsNode::new(self.id(), role, label)
            .with_bounds(bounds)
            .with_text_value(self.text())
            .with_disabled(self.disabled)
            .with_read_only(self.readonly)
    }
}

impl NumberInput {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.input_id, Role::SpinButton, label)
            .with_bounds(bounds)
            .with_numeric(
                self.value(),
                self.spin.min(),
                self.spin.max(),
                self.spin.step(),
            )
            .with_value_text(self.text())
    }
}

impl Resizable {
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.handle_id, Role::Splitter, label)
            .with_bounds(bounds)
            .with_orientation(self.behavior.orientation())
            .with_numeric(
                self.primary_size(),
                self.behavior.min_size(),
                self.behavior.max_size(),
                self.behavior.step(),
            )
    }
}

impl ScrollArea {
    pub fn semantics_nodes(
        &self,
        area_label: impl Into<Cow<'static, str>>,
        area_bounds: Rect,
        thumb_bounds: Rect,
    ) -> [SemanticsNode; 2] {
        let max_y = self.model.max_scroll_y().max(0.0);
        [
            SemanticsNode::new(self.area_id, Role::Region, area_label)
                .with_bounds(area_bounds)
                .with_children([self.v_thumb_id]),
            SemanticsNode::new(self.v_thumb_id, Role::ScrollBar, "Vertical Scrollbar")
                .with_bounds(thumb_bounds)
                .with_orientation(Orientation::Vertical)
                .with_numeric(self.offset_y(), 0.0, max_y, 1.0),
        ]
    }
}

impl Collapsible {
    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        content_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        content_bounds: Rect,
        content_children: impl IntoIterator<Item = NodeId>,
    ) -> Vec<SemanticsNode> {
        let content_id = self.disclosure.target();
        let mut trigger = SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
            .with_bounds(trigger_bounds)
            .with_disabled(self.disabled)
            .with_expanded(self.is_open());
        if !self.is_open() {
            return vec![trigger];
        }
        trigger = trigger.with_controls([content_id]);
        let content = SemanticsNode::new(content_id, Role::Region, content_label)
            .with_bounds(content_bounds)
            .with_children(content_children);
        vec![trigger, content]
    }
}

impl Accordion {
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
            let open = self.is_open(sec.trigger_id);
            let mut trig =
                SemanticsNode::new(sec.trigger_id, Role::Button, section_label(sec.trigger_id))
                    .with_bounds(bounds_for(sec.trigger_id))
                    .with_disabled(sec.disabled)
                    .with_expanded(open);
            if open {
                trig = trig.with_controls([sec.content_id]);
            }
            nodes.push(trig);
            if open {
                nodes.push(
                    SemanticsNode::new(sec.content_id, Role::Region, section_label(sec.content_id))
                        .with_bounds(bounds_for(sec.content_id)),
                );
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
}

impl Popover {
    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        content_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        content_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
            .with_bounds(trigger_bounds)
            .with_expanded(self.is_open());
        if !self.is_open() {
            return vec![trig];
        }
        trig = trig.with_controls([self.content_id]);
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
}

impl ToastQueue {
    pub fn semantics_nodes(&self, bounds_for: impl Fn(NodeId) -> Rect) -> Vec<SemanticsNode> {
        self.items()
            .iter()
            .map(|t| {
                SemanticsNode::new(t.id, Role::Status, t.title.clone())
                    .with_bounds(bounds_for(t.id))
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true)
            })
            .collect()
    }
}

impl Toolbar {
    pub fn semantics_nodes(
        &self,
        toolbar_id: NodeId,
        toolbar_label: impl Into<Cow<'static, str>>,
        items: &[(NodeId, Cow<'static, str>, bool)],
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(items.len() + 1);
        nodes.push(
            SemanticsNode::new(toolbar_id, Role::Toolbar, toolbar_label)
                .with_bounds(bounds_for(toolbar_id))
                .with_orientation(Orientation::Horizontal)
                .with_children(items.iter().map(|(id, _, _)| *id)),
        );
        for (id, label, disabled) in items {
            nodes.push(
                SemanticsNode::new(*id, Role::Button, label.clone())
                    .with_bounds(bounds_for(*id))
                    .with_disabled(*disabled),
            );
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
                .with_orientation(Orientation::Horizontal)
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
            SemanticsNode::new(listbox_id, Role::Listbox, listbox_label)
                .with_bounds(bounds_for(listbox_id))
                .with_multiselectable(multiselectable)
                .with_children(self.items.iter().map(|i| i.id))
                .with_set_size(len),
        );
        for (idx, item) in self.items.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(item.id, Role::ListboxOption, item.label.clone())
                    .with_bounds(bounds_for(item.id))
                    .with_disabled(item.disabled)
                    .with_selected(self.is_selected(item.id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }
}

impl Dropdown {
    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
            .with_bounds(bounds_for(self.trigger_id))
            .with_expanded(self.is_open());
        if !self.is_open() {
            return vec![trig];
        }
        trig = trig.with_controls([self.menu_id]);
        let len = self.items.len();
        let mut nodes = Vec::with_capacity(len + 2);
        nodes.push(trig);
        nodes.push(
            SemanticsNode::new(self.menu_id, Role::Menu, "Dropdown Menu")
                .with_bounds(bounds_for(self.menu_id))
                .with_children(self.items.iter().map(|i| i.id))
                .with_set_size(len),
        );
        for (idx, item) in self.items.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(item.id, Role::MenuItem, item.label.clone())
                    .with_bounds(bounds_for(item.id))
                    .with_disabled(item.disabled)
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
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
}

impl Tree {
    pub fn semantics_nodes(
        &self,
        tree_id: NodeId,
        tree_label: impl Into<Cow<'static, str>>,
        label_for: impl Fn(NodeId) -> Cow<'static, str>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let rows = self.visible_rows();
        let mut nodes = Vec::with_capacity(rows.len() + 1);
        nodes.push(
            SemanticsNode::new(tree_id, Role::Tree, tree_label)
                .with_bounds(bounds_for(tree_id))
                .with_children(rows.iter().map(|r| r.id)),
        );
        for row in rows {
            let mut item = SemanticsNode::new(row.id, Role::TreeItem, label_for(row.id))
                .with_bounds(bounds_for(row.id))
                .with_disabled(row.disabled)
                .with_selected(self.is_selected(row.id))
                .with_checked(self.checked_state(row.id))
                .with_level(row.depth + 1);
            if row.has_children {
                item = item.with_expanded(row.is_expanded);
            }
            nodes.push(item);
        }
        nodes
    }
}

impl Calendar {
    pub fn semantics_nodes(
        &self,
        grid_id: NodeId,
        grid_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let cells = self.month_cells();
        let mut nodes = Vec::with_capacity(cells.len() + 1);
        nodes.push(
            SemanticsNode::new(grid_id, Role::Grid, grid_label)
                .with_bounds(bounds_for(grid_id))
                .with_children(cells.iter().map(|(d, _, _)| d.to_node_id())),
        );
        for (date, _, _) in cells {
            let id = date.to_node_id();
            nodes.push(
                SemanticsNode::new(
                    id,
                    Role::GridCell,
                    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
                )
                .with_bounds(bounds_for(id))
                .with_selected(self.is_date_selected(date)),
            );
        }
        nodes
    }
}

impl DatePicker {
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        grid_id: NodeId,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::ComboBox, label)
            .with_bounds(bounds_for(self.trigger_id))
            .with_expanded(self.is_open())
            .with_value_text(self.formatted_value());
        if !self.is_open() {
            return vec![trig];
        }
        trig = trig.with_controls([self.popup_id]);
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
    pub fn semantics_nodes(
        &self,
        group_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let len = self.slot_ids.len();
        let mut nodes = Vec::with_capacity(len + 1);
        nodes.push(
            SemanticsNode::new(self.root_id, Role::Group, group_label)
                .with_bounds(bounds_for(self.root_id))
                .with_children(self.slot_ids.iter().copied()),
        );
        for (idx, &slot_id) in self.slot_ids.iter().enumerate() {
            let role = if self.is_masked() {
                Role::PasswordInput
            } else {
                Role::TextInput
            };
            let mut slot =
                SemanticsNode::new(slot_id, role, format!("OTP Digit {} of {}", idx + 1, len))
                    .with_bounds(bounds_for(slot_id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len);
            if self.is_masked() {
                slot = slot.with_secret();
            }
            if let Some(ch) = self.slot_value(idx) {
                slot = slot.with_text_value(ch.to_string());
            }
            nodes.push(slot);
        }
        nodes
    }
}

impl ColorPicker {
    pub fn semantics_nodes(
        &self,
        group_id: NodeId,
        group_label: impl Into<Cow<'static, str>>,
        bounds_for: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let hue_id = self.hue_slider().id();
        let alpha_id = self.alpha_slider().id();
        vec![
            SemanticsNode::new(group_id, Role::Group, group_label)
                .with_bounds(bounds_for(group_id))
                .with_value_text(self.hex())
                .with_children([hue_id, alpha_id]),
            self.hue_slider().semantics_node("Hue", bounds_for(hue_id)),
            self.alpha_slider()
                .semantics_node("Alpha", bounds_for(alpha_id)),
        ]
    }
}
