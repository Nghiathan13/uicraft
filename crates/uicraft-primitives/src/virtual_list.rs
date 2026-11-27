//! Primitive `VirtualList`: Danh sách ảo hóa chiều cao biến thiên (Variable-Height Virtualization)
//! lắp ghép `VariableHeightVirtualizer` (Fenwick Tree $O(\log N)$) + `ScrollModel` + điều hướng bàn phím
//! + Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::List` / `Role::ListItem`, `set_size`, `pos_in_set`).
//!
//! Spec: W3C WAI-ARIA 1.2 (List / Feed Virtualization) + APG Keyboard List Navigation

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, Rect, Role, ScrollModel, SemanticsNode, Size,
    VariableHeightVirtualizer, VirtualItemLayout,
};

/// Mục hiển thị trong khung nhìn của [`VirtualList`], gồm cả `Rect` cục bộ theo viewport và trạng thái focus/selected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualListVisibleItem {
    pub index: usize,
    pub offset: f64,
    pub height: f64,
    pub viewport_y: f64,
    pub focused: bool,
    pub selected: bool,
}

/// Headless Primitive `VirtualList` hỗ trợ 100.000+ mục có chiều cao khác nhau với $O(\log N)$ cuộn & cập nhật chiều cao.
#[derive(Debug, Clone)]
pub struct VirtualList {
    container_id: NodeId,
    virtualizer: VariableHeightVirtualizer,
    scroll: ScrollModel,
    overscan: usize,
    focused_index: Option<usize>,
    selected_index: Option<usize>,
    scratch_items: Vec<VirtualItemLayout>,
}

impl VirtualList {
    /// Tạo `VirtualList` với danh sách chiều cao từng mục và kích thước viewport ban đầu.
    pub fn new(container_id: NodeId, heights: Vec<f64>, viewport: Size) -> Self {
        let virtualizer = VariableHeightVirtualizer::new(heights);
        let content = Size {
            width: viewport.width,
            height: virtualizer.total_height(),
        };
        let focused_index = if virtualizer.is_empty() {
            None
        } else {
            Some(0)
        };
        Self {
            container_id,
            virtualizer,
            scroll: ScrollModel::new(container_id, viewport, content),
            overscan: 2,
            focused_index,
            selected_index: None,
            scratch_items: Vec::with_capacity(64),
        }
    }

    /// Tạo nhanh `VirtualList` cho `count` mục có chiều cao ước lượng ban đầu `default_height`.
    pub fn with_uniform(
        container_id: NodeId,
        count: usize,
        default_height: f64,
        viewport: Size,
    ) -> Self {
        Self::new(container_id, vec![default_height; count], viewport)
    }

    pub fn with_overscan(mut self, overscan: usize) -> Self {
        self.overscan = overscan;
        self
    }

    pub fn len(&self) -> usize {
        self.virtualizer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.virtualizer.is_empty()
    }

    pub fn total_height(&self) -> f64 {
        self.virtualizer.total_height()
    }

    pub fn scroll_y(&self) -> f64 {
        self.scroll.offset_y()
    }

    pub fn max_scroll_y(&self) -> f64 {
        self.scroll.max_scroll_y()
    }

    pub fn focused_index(&self) -> Option<usize> {
        self.focused_index
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn virtualizer(&self) -> &VariableHeightVirtualizer {
        &self.virtualizer
    }

    pub fn scroll_model(&self) -> &ScrollModel {
        &self.scroll
    }

    /// Cập nhật kích thước viewport (vd khi resize cửa sổ).
    pub fn set_viewport(&mut self, viewport: Size) -> Vec<Effect> {
        let content = Size {
            width: viewport.width,
            height: self.virtualizer.total_height(),
        };
        self.scroll.set_sizes(viewport, content)
    }

    /// Cập nhật chiều cao đo thực tế cho 1 mục trong $O(\log N)$ và tự đồng bộ `ScrollModel`.
    pub fn set_item_height(&mut self, index: usize, height: f64) -> f64 {
        let delta = self.virtualizer.set_height(index, height);
        if delta != 0.0 {
            let vp = self.scroll.viewport();
            let _ = self.scroll.set_sizes(
                vp,
                Size {
                    width: vp.width,
                    height: self.virtualizer.total_height(),
                },
            );
        }
        delta
    }

    /// Cuộn tới tọa độ tuyệt đối `y`.
    pub fn scroll_to_y(&mut self, y: f64) -> Vec<Effect> {
        self.scroll.scroll_to(0.0, y)
    }

    /// Cuộn tương đối một lượng `dy`.
    pub fn scroll_by_y(&mut self, dy: f64) -> Vec<Effect> {
        self.scroll.scroll_by(0.0, dy)
    }

    /// Đảm bảo mục `index` nằm trọn trong viewport.
    pub fn scroll_index_into_view(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.virtualizer.len() {
            return Vec::new();
        }
        let y = self.virtualizer.offset_of(index);
        let h = self.virtualizer.height_of(index);
        self.scroll.scroll_into_view(Rect {
            x: 0.0,
            y,
            width: self.scroll.viewport().width,
            height: h,
        })
    }

    /// Ghi danh sách các mục đang hiển thị vào `out` (zero-alloc khi tái sử dụng `out`).
    pub fn visible_items_into(&mut self, out: &mut Vec<VirtualListVisibleItem>) {
        out.clear();
        let scroll_y = self.scroll.offset_y();
        let vp_h = self.scroll.viewport().height;
        self.virtualizer
            .visible_items_into(scroll_y, vp_h, self.overscan, &mut self.scratch_items);
        for item in &self.scratch_items {
            out.push(VirtualListVisibleItem {
                index: item.index,
                offset: item.offset,
                height: item.height,
                viewport_y: item.offset - scroll_y,
                focused: self.focused_index == Some(item.index),
                selected: self.selected_index == Some(item.index),
            });
        }
    }

    /// Trả về danh sách các mục đang hiển thị trong viewport hiện tại.
    pub fn visible_items(&mut self) -> Vec<VirtualListVisibleItem> {
        let mut out = Vec::new();
        self.visible_items_into(&mut out);
        out
    }

    /// Xử lý sự kiện bàn phím (`ArrowUp`/`ArrowDown`/`PageUp`/`PageDown`/`Home`/`End`/`Enter`/`Space`)
    /// theo kiểu zero-alloc bằng cách đẩy `Effect` vào buffer `out` có sẵn.
    pub fn handle_event_into(&mut self, event: &InputEvent, out: &mut Vec<Effect>) {
        let n = self.virtualizer.len();
        if n == 0 {
            return;
        }
        if let InputEvent::KeyDown { key, .. } = event {
            let cur = self.focused_index.unwrap_or(0).min(n - 1);
            let next = match key {
                Key::ArrowDown => Some((cur + 1).min(n - 1)),
                Key::ArrowUp => Some(cur.saturating_sub(1)),
                Key::Home => Some(0),
                Key::End => Some(n - 1),
                Key::PageDown => {
                    let target_y = self.virtualizer.offset_of(cur) + self.scroll.viewport().height;
                    Some(self.virtualizer.index_at_offset(target_y).min(n - 1))
                }
                Key::PageUp => {
                    let target_y =
                        (self.virtualizer.offset_of(cur) - self.scroll.viewport().height).max(0.0);
                    Some(self.virtualizer.index_at_offset(target_y).min(n - 1))
                }
                Key::Enter | Key::Space => {
                    self.selected_index = Some(cur);
                    out.push(Effect::RequestRedraw);
                    return;
                }
                _ => None,
            };

            if let Some(target) = next {
                if self.focused_index != Some(target) {
                    self.focused_index = Some(target);
                    out.push(Effect::RequestRedraw);
                }
                let scroll_effects = self.scroll_index_into_view(target);
                out.extend(scroll_effects);
            }
        }
    }

    /// Xử lý sự kiện và trả về `Vec<Effect>` mới.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.handle_event_into(event, &mut effects);
        effects
    }

    /// Sinh Auto-Semantics chuẩn WAI-ARIA 1.2 chỉ cho cửa sổ đang hiển thị (`O(visible)` thay vì `O(N)`!):
    /// node cha `Role::Listbox` + các con `Role::ListboxOption` kèm `set_size` & `pos_in_set` (1-based).
    pub fn semantics_nodes(
        &mut self,
        label: impl Into<String>,
        viewport_rect: Rect,
        mut item_id_fn: impl FnMut(usize) -> NodeId,
        mut item_label_fn: impl FnMut(usize) -> String,
    ) -> Vec<SemanticsNode> {
        let visible = self.visible_items();
        let total = self.virtualizer.len();
        let mut child_ids = Vec::with_capacity(visible.len());
        let mut item_nodes = Vec::with_capacity(visible.len());

        for item in visible {
            let id = item_id_fn(item.index);
            child_ids.push(id);
            let mut node = SemanticsNode::new(id, Role::ListboxOption, item_label_fn(item.index))
                .with_bounds(Rect {
                    x: viewport_rect.x,
                    y: viewport_rect.y + item.viewport_y,
                    width: viewport_rect.width,
                    height: item.height,
                })
                .with_pos_in_set(item.index + 1)
                .with_set_size(total);
            if item.selected {
                node = node.with_selected(true);
            }
            item_nodes.push(node);
        }

        let mut all = Vec::with_capacity(item_nodes.len() + 1);
        all.push(
            SemanticsNode::new(self.container_id, Role::Listbox, label.into())
                .with_bounds(viewport_rect)
                .with_children(child_ids),
        );
        all.extend(item_nodes);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, SemanticsTree, audit_semantics_tree};

    #[test]
    fn virtual_list_keyboard_scroll_variable_heights_and_auto_semantics() {
        let heights: Vec<f64> = (0..10_000)
            .map(|i| if i % 3 == 0 { 64.0 } else { 32.0 })
            .collect();
        let mut vl = VirtualList::new(
            NodeId(100),
            heights,
            Size {
                width: 400.0,
                height: 300.0,
            },
        );
        assert_eq!(vl.len(), 10_000);
        assert_eq!(vl.focused_index(), Some(0));

        // Nhấn End -> nhảy xuống mục cuối 9999 và tự cuộn xuống đáy
        let mut eff = Vec::new();
        vl.handle_event_into(
            &InputEvent::KeyDown {
                key: Key::End,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            &mut eff,
        );
        assert_eq!(vl.focused_index(), Some(9_999));
        assert!(vl.scroll_y() > 0.0);
        assert!(!eff.is_empty());

        // Nhấn Enter -> chọn mục 9999
        eff.clear();
        vl.handle_event_into(
            &InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            &mut eff,
        );
        assert_eq!(vl.selected_index(), Some(9_999));

        // Cập nhật chiều cao động mục cuối (9999 % 3 == 0 -> chiều cao ban đầu 64.0 -> delta = +64.0)
        let delta = vl.set_item_height(9_999, 128.0);
        assert!((delta - 64.0).abs() < 1e-6);

        // Auto-Semantics chỉ sinh đúng cửa sổ hiển thị và đạt 0 vi phạm WAI-ARIA!
        let nodes = vl.semantics_nodes(
            "Log Stream",
            Rect {
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 300.0,
            },
            |i| NodeId(1000 + i as u64),
            |i| format!("Row #{i}"),
        );
        assert!(
            nodes.len() < 25,
            "Chỉ nên xuất semantics cho cửa sổ nhìn thấy"
        );
        let mut tree = SemanticsTree::new(NodeId(100));
        for n in nodes {
            tree.push(n);
        }
        assert!(
            audit_semantics_tree(&tree).is_empty(),
            "VirtualList Auto-Semantics phải đạt 0 vi phạm WAI-ARIA"
        );
    }
}
