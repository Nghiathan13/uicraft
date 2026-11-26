//! Behaviors `TreeCollection` & `TreeChecked`:
//! - `TreeCollection`: Lưu cây phân cấp phẳng, tính danh sách hàng đang hiện (`visible_rows`)
//!   theo trạng thái mở/đóng nhánh, và cung cấp tra cứu cha/con cho điều hướng `←/→`.
//! - `TreeChecked`: Tính trạng thái checkbox 3 nấc (`Checked` / `Unchecked` / `Indeterminate`)
//!   tự động lan truyền xuống con và cập nhật ngược lên cha!
//!
//! Spec: W3C WAI-ARIA APG Tree View Pattern + Tri-State Cascading Selection

use std::collections::{HashMap, HashSet};

use crate::{CheckedState, Effect, NodeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNodeData {
    pub id: NodeId,
    pub label: String,
    pub parent: Option<NodeId>,
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleTreeRow {
    pub id: NodeId,
    pub label: String,
    pub depth: usize,
    pub has_children: bool,
    pub is_expanded: bool,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct TreeCollection {
    nodes: Vec<TreeNodeData>,
    expanded: HashSet<NodeId>,
}

impl TreeCollection {
    pub fn new(
        nodes: Vec<TreeNodeData>,
        initial_expanded: impl IntoIterator<Item = NodeId>,
    ) -> Self {
        Self {
            nodes,
            expanded: initial_expanded.into_iter().collect(),
        }
    }

    pub fn nodes(&self) -> &[TreeNodeData] {
        &self.nodes
    }

    pub fn find(&self, id: NodeId) -> Option<&TreeNodeData> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn is_expanded(&self, id: NodeId) -> bool {
        self.expanded.contains(&id)
    }

    pub fn children_of(&self, parent: Option<NodeId>) -> Vec<&TreeNodeData> {
        self.nodes.iter().filter(|n| n.parent == parent).collect()
    }

    pub fn has_children(&self, id: NodeId) -> bool {
        self.nodes.iter().any(|n| n.parent == Some(id))
    }

    pub fn parent_of(&self, id: NodeId) -> Option<NodeId> {
        self.find(id).and_then(|n| n.parent)
    }

    pub fn first_enabled_child(&self, id: NodeId) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|n| n.parent == Some(id) && !n.disabled)
            .map(|n| n.id)
    }

    pub fn expand(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.has_children(id) || !self.expanded.insert(id) {
            return Vec::new();
        }
        vec![
            Effect::OpenChanged {
                target: id,
                open: true,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn collapse(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.expanded.remove(&id) {
            return Vec::new();
        }
        vec![
            Effect::OpenChanged {
                target: id,
                open: false,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn toggle_expand(&mut self, id: NodeId) -> Vec<Effect> {
        if self.is_expanded(id) {
            self.collapse(id)
        } else {
            self.expand(id)
        }
    }

    /// Trả danh sách các hàng đang hiển thị theo đúng thứ tự duyệt cây (DFS pre-order).
    pub fn visible_rows(&self) -> Vec<VisibleTreeRow> {
        let mut out = Vec::new();
        self.collect_visible(None, 0, &mut out);
        out
    }

    fn collect_visible(&self, parent: Option<NodeId>, depth: usize, out: &mut Vec<VisibleTreeRow>) {
        for node in self.children_of(parent) {
            let has_children = self.has_children(node.id);
            let is_expanded = has_children && self.expanded.contains(&node.id);
            out.push(VisibleTreeRow {
                id: node.id,
                label: node.label.clone(),
                depth,
                has_children,
                is_expanded,
                disabled: node.disabled,
            });
            if is_expanded {
                self.collect_visible(Some(node.id), depth + 1, out);
            }
        }
    }

    /// Gom toàn bộ con cháu không bị disabled của `id` (dùng cho cascade checkbox).
    pub fn enabled_descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            for child in self.children_of(Some(cur)) {
                if !child.disabled {
                    out.push(child.id);
                    stack.push(child.id);
                }
            }
        }
        out
    }
}

/// Quản lý trạng thái chọn 3 nấc (`Checked` / `Unchecked` / `Indeterminate`) cho cây phân cấp.
#[derive(Debug, Default, Clone)]
pub struct TreeChecked {
    /// Chỉ lưu trực tiếp trạng thái checked của các nút lá (hoặc nút không có con enabled).
    checked_leaves: HashSet<NodeId>,
}

impl TreeChecked {
    pub fn new(initial_checked: impl IntoIterator<Item = NodeId>) -> Self {
        Self {
            checked_leaves: initial_checked.into_iter().collect(),
        }
    }

    /// Tính trạng thái thực tế của `id` dựa trên chính nó hoặc các con cháu.
    pub fn state_of(&self, tree: &TreeCollection, id: NodeId) -> CheckedState {
        let descendants = tree.enabled_descendants(id);
        let leaf_descendants: Vec<NodeId> = descendants
            .into_iter()
            .filter(|&d| tree.enabled_descendants(d).is_empty())
            .collect();

        if leaf_descendants.is_empty() {
            return if self.checked_leaves.contains(&id) {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            };
        }

        let checked_count = leaf_descendants
            .iter()
            .filter(|d| self.checked_leaves.contains(d))
            .count();

        if checked_count == 0 {
            CheckedState::Unchecked
        } else if checked_count == leaf_descendants.len() {
            CheckedState::Checked
        } else {
            CheckedState::Indeterminate
        }
    }

    /// Đảo trạng thái của `id` (tự động lan truyền xuống tất cả các lá con cháu).
    pub fn toggle(&mut self, tree: &TreeCollection, id: NodeId) -> Vec<Effect> {
        if tree.find(id).is_none_or(|n| n.disabled) {
            return Vec::new();
        }

        let target_checked = self.state_of(tree, id) != CheckedState::Checked;
        let descendants = tree.enabled_descendants(id);
        let leaves: Vec<NodeId> = descendants
            .into_iter()
            .filter(|&d| tree.enabled_descendants(d).is_empty())
            .collect();

        if leaves.is_empty() {
            if target_checked {
                self.checked_leaves.insert(id);
            } else {
                self.checked_leaves.remove(&id);
            }
        } else {
            for leaf in leaves {
                if target_checked {
                    self.checked_leaves.insert(leaf);
                } else {
                    self.checked_leaves.remove(&leaf);
                }
            }
        }

        let new_state = self.state_of(tree, id);
        vec![
            Effect::CheckedChanged {
                target: id,
                state: new_state,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn all_states(&self, tree: &TreeCollection) -> HashMap<NodeId, CheckedState> {
        tree.nodes()
            .iter()
            .map(|n| (n.id, self.state_of(tree, n.id)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> TreeCollection {
        TreeCollection::new(
            vec![
                TreeNodeData {
                    id: NodeId(1),
                    label: "src".into(),
                    parent: None,
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(2),
                    label: "main.rs".into(),
                    parent: Some(NodeId(1)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(3),
                    label: "lib.rs".into(),
                    parent: Some(NodeId(1)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(4),
                    label: "Cargo.toml".into(),
                    parent: None,
                    disabled: false,
                },
            ],
            [],
        )
    }

    #[test]
    fn expand_and_collapse_updates_visible_rows() {
        let mut tree = sample_tree();
        // Đóng 'src' -> chỉ thấy 2 hàng gốc: src, Cargo.toml.
        assert_eq!(tree.visible_rows().len(), 2);

        tree.expand(NodeId(1));
        let rows = tree.visible_rows();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].id, NodeId(2));
        assert_eq!(rows[1].depth, 1);

        tree.collapse(NodeId(1));
        assert_eq!(tree.visible_rows().len(), 2);
    }

    #[test]
    fn tree_checked_cascades_and_computes_indeterminate() {
        let tree = sample_tree();
        let mut checked = TreeChecked::default();

        // Chọn 1 file con (main.rs) -> thư mục cha 'src' tự thành Indeterminate!
        checked.toggle(&tree, NodeId(2));
        assert_eq!(checked.state_of(&tree, NodeId(2)), CheckedState::Checked);
        assert_eq!(
            checked.state_of(&tree, NodeId(1)),
            CheckedState::Indeterminate
        );

        // Chọn tiếp lib.rs -> thư mục cha 'src' tự thành Checked!
        checked.toggle(&tree, NodeId(3));
        assert_eq!(checked.state_of(&tree, NodeId(1)), CheckedState::Checked);

        // Bỏ chọn thư mục cha 'src' -> tự bỏ chọn cả 2 file con!
        checked.toggle(&tree, NodeId(1));
        assert_eq!(checked.state_of(&tree, NodeId(2)), CheckedState::Unchecked);
        assert_eq!(checked.state_of(&tree, NodeId(3)), CheckedState::Unchecked);
    }
}
