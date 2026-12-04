//! Primitive `VirtualList`: Danh sách ảo hóa chiều cao biến thiên (Variable-Height Virtualization)
//! lắp ghép `VariableHeightVirtualizer` (Fenwick Tree $O(\log N)$) + `ScrollModel` + điều hướng bàn phím
//! + Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Listbox` / `Role::ListboxOption`, `set_size`, `pos_in_set`, `active_descendant`).
//!
//! Spec: W3C WAI-ARIA APG Virtualized Listbox Pattern + Fenwick Prefix-Sum Indexing

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PointerButton, Rect, Role, ScrollModel, SemanticAction,
    SemanticsNode, Size, VariableHeightVirtualizer, VirtualItemLayout,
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

    pub const fn id(&self) -> NodeId {
        self.container_id
    }

    pub const fn overscan(&self) -> usize {
        self.overscan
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

    pub fn set_focused_index(&mut self, index: Option<usize>) {
        let n = self.virtualizer.len();
        self.focused_index = if n == 0 {
            None
        } else {
            index.map(|i| i.min(n - 1))
        };
    }

    pub fn focus_index(&mut self, index: usize) -> Vec<Effect> {
        let n = self.virtualizer.len();
        if n == 0 {
            return Vec::new();
        }
        let target = index.min(n - 1);
        self.focused_index = Some(target);
        let mut effects = self.scroll_index_into_view(target);
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn select_index(&mut self, index: usize) -> Vec<Effect> {
        let n = self.virtualizer.len();
        if n == 0 {
            return Vec::new();
        }
        let target = index.min(n - 1);
        self.focused_index = Some(target);
        self.selected_index = Some(target);
        let mut effects = self.scroll_index_into_view(target);
        effects.push(Effect::Activated(self.container_id));
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn clear_selection(&mut self) -> Vec<Effect> {
        if self.selected_index.take().is_some() {
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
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

    /// Thêm một mục mới vào cuối danh sách trong $O(\log N)$ và tự đồng bộ `ScrollModel`.
    pub fn push_item(&mut self, height: f64) {
        let was_empty = self.virtualizer.is_empty();
        self.virtualizer.push(height);
        let vp = self.scroll.viewport();
        let _ = self.scroll.set_sizes(
            vp,
            Size {
                width: vp.width,
                height: self.virtualizer.total_height(),
            },
        );
        if was_empty && !self.virtualizer.is_empty() {
            self.focused_index = Some(0);
        }
    }

    /// Cuộn tới tọa độ tuyệt đối `y`.
    pub fn scroll_to_y(&mut self, y: f64) -> Vec<Effect> {
        if !y.is_finite() {
            return Vec::new();
        }
        self.scroll.scroll_to(0.0, y)
    }

    /// Cuộn tương đối một lượng `dy`.
    pub fn scroll_by_y(&mut self, dy: f64) -> Vec<Effect> {
        if !dy.is_finite() {
            return Vec::new();
        }
        self.scroll.scroll_by(0.0, dy)
    }

    /// Tính `(thumb_offset, thumb_length)` cho thanh cuộn dọc trên đường ray `track_length`.
    pub fn vertical_thumb(&self, track_length: f64, min_thumb: f64) -> Option<(f64, f64)> {
        if !track_length.is_finite() || !min_thumb.is_finite() {
            return None;
        }
        self.scroll.vertical_thumb(track_length, min_thumb)
    }

    /// Chuyển độ dịch chuyển kéo chuột `delta` trên thanh cuộn dọc sang cuộn nội dung.
    pub fn drag_vertical_thumb(
        &mut self,
        delta: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        if !delta.is_finite() || !track_length.is_finite() || !min_thumb.is_finite() {
            return Vec::new();
        }
        self.scroll
            .drag_vertical_thumb(delta, track_length, min_thumb)
    }

    /// Cuộn sao cho mép trên của thumb nằm tại `thumb_top` trên đường ray `track_length`.
    pub fn scroll_vertical_thumb_to(
        &mut self,
        thumb_top: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        if !thumb_top.is_finite() || !track_length.is_finite() || !min_thumb.is_finite() {
            return Vec::new();
        }
        self.scroll
            .scroll_vertical_thumb_to(thumb_top, track_length, min_thumb)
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

    fn push_dedup_redraw(out: &mut Vec<Effect>, start_len: usize, effects: Vec<Effect>) {
        for effect in effects {
            if !(effect == Effect::RequestRedraw
                && out[start_len..].contains(&Effect::RequestRedraw))
            {
                out.push(effect);
            }
        }
    }

    fn activate_item_into(&mut self, index: usize, target_id: NodeId, out: &mut Vec<Effect>) {
        let start_len = out.len();
        self.focused_index = Some(index);
        self.selected_index = Some(index);
        out.push(Effect::SetFocus(self.container_id));
        out.push(Effect::Activated(target_id));
        let scroll_effects = self.scroll_index_into_view(index);
        Self::push_dedup_redraw(out, start_len, scroll_effects);
        if !out[start_len..].contains(&Effect::RequestRedraw) {
            out.push(Effect::RequestRedraw);
        }
    }

    /// Xử lý sự kiện bàn phím (`ArrowUp`/`ArrowDown`/`PageUp`/`PageDown`/`Home`/`End`/`Enter`/`Space`)
    /// và cuộn bánh xe (`PointerWheel`) theo kiểu zero-alloc vào buffer `out`.
    pub fn handle_event_into(&mut self, event: &InputEvent, out: &mut Vec<Effect>) {
        let n = self.virtualizer.len();
        if n == 0 {
            return;
        }
        match event {
            InputEvent::PointerWheel {
                delta_x, delta_y, ..
            } => {
                let dx = if delta_x.is_finite() { -*delta_x } else { 0.0 };
                let dy = if delta_y.is_finite() { -*delta_y } else { 0.0 };
                out.extend(self.scroll.scroll_by(dx, dy));
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return;
                }
                let cur = self.focused_index.unwrap_or(0).min(n - 1);
                let vp_h = self.scroll.viewport().height.max(0.0);
                let next = match key {
                    Key::ArrowDown => Some((cur + 1).min(n - 1)),
                    Key::ArrowUp => Some(cur.saturating_sub(1)),
                    Key::Home => Some(0),
                    Key::End => Some(n - 1),
                    Key::PageDown => {
                        if cur + 1 < n {
                            let target_y = self.virtualizer.offset_of(cur) + vp_h;
                            let idx = self.virtualizer.index_at_offset(target_y).min(n - 1);
                            Some(idx.max(cur + 1))
                        } else {
                            Some(cur)
                        }
                    }
                    Key::PageUp => {
                        if cur > 0 {
                            let target_y = (self.virtualizer.offset_of(cur) - vp_h).max(0.0);
                            let idx = self.virtualizer.index_at_offset(target_y).min(n - 1);
                            Some(idx.min(cur - 1))
                        } else {
                            Some(0)
                        }
                    }
                    Key::Enter | Key::Space if !*repeat => {
                        self.selected_index = Some(cur);
                        out.push(Effect::Activated(self.container_id));
                        out.push(Effect::RequestRedraw);
                        return;
                    }
                    _ => None,
                };

                if let Some(target) = next {
                    let start_len = out.len();
                    if self.focused_index != Some(target) {
                        self.focused_index = Some(target);
                        out.push(Effect::RequestRedraw);
                    }
                    let scroll_effects = self.scroll_index_into_view(target);
                    Self::push_dedup_redraw(out, start_len, scroll_effects);
                }
            }
            _ => {}
        }
    }

    /// Xử lý sự kiện và trả về `Vec<Effect>` mới.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.handle_event_into(event, &mut effects);
        effects
    }

    /// Xử lý sự kiện kèm ánh xạ `NodeId -> item index` cho click chuột và `SemanticAction::{Focus, Click}`.
    pub fn handle_event_with_items_into(
        &mut self,
        event: &InputEvent,
        item_from_id: impl Fn(NodeId) -> Option<usize>,
        out: &mut Vec<Effect>,
    ) {
        let n = self.virtualizer.len();
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(tid),
                ..
            } => {
                if let Some(idx) = item_from_id(*tid).filter(|&i| i < n) {
                    self.activate_item_into(idx, *tid, out);
                } else if *tid == self.container_id {
                    out.push(Effect::SetFocus(self.container_id));
                } else {
                    self.handle_event_into(event, out);
                }
            }
            InputEvent::SemanticAction { target, action } => {
                if let Some(idx) = item_from_id(*target).filter(|&i| i < n) {
                    match action {
                        SemanticAction::Focus => {
                            let start_len = out.len();
                            out.push(Effect::SetFocus(self.container_id));
                            let eff = self.focus_index(idx);
                            Self::push_dedup_redraw(out, start_len, eff);
                        }
                        SemanticAction::Click => {
                            self.activate_item_into(idx, *target, out);
                        }
                        _ => {}
                    }
                } else if *target == self.container_id && *action == SemanticAction::Focus {
                    out.push(Effect::SetFocus(self.container_id));
                } else {
                    self.handle_event_into(event, out);
                }
            }
            _ => self.handle_event_into(event, out),
        }
    }

    /// Xử lý sự kiện kèm ánh xạ `NodeId -> item index` và trả về `Vec<Effect>` mới.
    pub fn handle_event_with_items(
        &mut self,
        event: &InputEvent,
        item_from_id: impl Fn(NodeId) -> Option<usize>,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.handle_event_with_items_into(event, item_from_id, &mut effects);
        effects
    }

    /// Sinh Auto-Semantics chuẩn WAI-ARIA 1.2 chỉ cho cửa sổ đang hiển thị (`O(visible)` thay vì `O(N)`!):
    /// node cha `Role::Listbox` (`set_size`, `active_descendant` khi mục focus hiển thị)
    /// + các con `Role::ListboxOption` kèm `set_size`, `pos_in_set` (1-based) & `selected`.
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
        let mut active_descendant = None;

        for item in visible {
            let id = item_id_fn(item.index);
            if item.focused {
                active_descendant = Some(id);
            }
            child_ids.push(id);
            let node = SemanticsNode::new(id, Role::ListboxOption, item_label_fn(item.index))
                .with_bounds(Rect {
                    x: viewport_rect.x,
                    y: viewport_rect.y + item.viewport_y,
                    width: viewport_rect.width,
                    height: item.height,
                })
                .with_pos_in_set(item.index + 1)
                .with_set_size(total)
                .with_selected(item.selected);
            item_nodes.push(node);
        }

        let mut container = SemanticsNode::new(self.container_id, Role::Listbox, label.into())
            .with_bounds(viewport_rect)
            .with_set_size(total)
            .with_children(child_ids);
        if let Some(active_id) = active_descendant {
            container = container.with_active_descendant(active_id);
        }

        let mut all = Vec::with_capacity(item_nodes.len() + 1);
        all.push(container);
        all.extend(item_nodes);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point, SemanticsTree, audit_semantics_tree};

    fn item_id(idx: usize) -> NodeId {
        NodeId(1000 + idx as u64)
    }

    fn item_from_id(id: NodeId) -> Option<usize> {
        id.0.checked_sub(1000).map(|v| v as usize)
    }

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
        assert_eq!(vl.id(), NodeId(100));
        assert_eq!(vl.overscan(), 2);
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
        assert!(eff.contains(&Effect::Activated(NodeId(100))));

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
            item_id,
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
        let container = tree.find(NodeId(100)).unwrap();
        assert_eq!(container.set_size, Some(10_000));
        assert_eq!(container.active_descendant, Some(item_id(9_999)));
        assert_eq!(tree.find(item_id(9_999)).unwrap().selected, Some(true));
        assert!(
            audit_semantics_tree(&tree).is_empty(),
            "VirtualList Auto-Semantics phải đạt 0 vi phạm WAI-ARIA"
        );
    }

    #[test]
    fn wheel_scroll_scrollbar_thumb_and_non_finite_guards() {
        let mut vl = VirtualList::with_uniform(
            NodeId(10),
            100,
            40.0,
            Size {
                width: 300.0,
                height: 200.0,
            },
        );
        assert_eq!(vl.max_scroll_y(), 3_800.0);

        // Non-finite scroll commands are ignored safely.
        assert!(vl.scroll_to_y(f64::NAN).is_empty());
        assert!(vl.scroll_by_y(f64::INFINITY).is_empty());
        assert!(vl.drag_vertical_thumb(f64::NAN, 200.0, 24.0).is_empty());
        assert!(
            vl.scroll_vertical_thumb_to(f64::NEG_INFINITY, 200.0, 24.0)
                .is_empty()
        );
        assert_eq!(vl.scroll_y(), 0.0);

        // Wheel scroll down (negative delta_y scrolls viewport down).
        let eff = vl.handle_event(&InputEvent::PointerWheel {
            delta_x: 0.0,
            delta_y: -120.0,
            target: Some(NodeId(10)),
        });
        assert!(eff.contains(&Effect::RequestRedraw));
        assert_eq!(vl.scroll_y(), 120.0);

        // Scrollbar thumb geometry and drag / thumb_to.
        let (thumb_y, thumb_h) = vl.vertical_thumb(200.0, 24.0).expect("thumb");
        assert!(thumb_h >= 24.0);
        assert!(thumb_y > 0.0);

        let drag_eff = vl.drag_vertical_thumb(50.0, 200.0, 24.0);
        assert!(drag_eff.contains(&Effect::RequestRedraw));
        assert!(vl.scroll_y() > 120.0);

        let to_eff = vl.scroll_vertical_thumb_to(200.0, 200.0, 24.0);
        assert!(to_eff.contains(&Effect::RequestRedraw));
        assert_eq!(vl.scroll_y(), vl.max_scroll_y());

        // Short list that fits inside viewport has no scrollbar thumb.
        let short = VirtualList::with_uniform(
            NodeId(11),
            3,
            40.0,
            Size {
                width: 300.0,
                height: 200.0,
            },
        );
        assert_eq!(short.vertical_thumb(200.0, 24.0), None);
    }

    #[test]
    fn modifier_chords_tall_row_paging_and_item_interactions() {
        // Tall rows (350px) taller than viewport (200px) still page forward/backward.
        let mut vl = VirtualList::new(
            NodeId(50),
            vec![350.0, 350.0, 350.0, 350.0],
            Size {
                width: 300.0,
                height: 200.0,
            },
        );

        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            let eff = vl.handle_event(&InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers,
            });
            assert!(eff.is_empty());
            assert_eq!(vl.focused_index(), Some(0));

            let enter_eff = vl.handle_event(&InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                modifiers,
            });
            assert!(enter_eff.is_empty());
            assert_eq!(vl.selected_index(), None);
        }

        // PageDown / PageUp still advance/retreat 1 item when single row > viewport height.
        vl.handle_event(&InputEvent::KeyDown {
            key: Key::PageDown,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(vl.focused_index(), Some(1));
        vl.handle_event(&InputEvent::KeyDown {
            key: Key::PageUp,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(vl.focused_index(), Some(0));

        // PointerDown on item selects, focuses container, and emits Activated(item).
        let click_eff = vl.handle_event_with_items(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(item_id(2)),
            },
            item_from_id,
        );
        assert_eq!(vl.focused_index(), Some(2));
        assert_eq!(vl.selected_index(), Some(2));
        assert!(click_eff.contains(&Effect::SetFocus(NodeId(50))));
        assert!(click_eff.contains(&Effect::Activated(item_id(2))));
        assert!(click_eff.contains(&Effect::RequestRedraw));

        // PointerDown on container focuses container without changing selection.
        let cont_eff = vl.handle_event_with_items(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(50)),
            },
            item_from_id,
        );
        assert_eq!(cont_eff, vec![Effect::SetFocus(NodeId(50))]);

        // SemanticAction::Focus focuses item without selecting.
        let sem_focus_eff = vl.handle_event_with_items(
            &InputEvent::SemanticAction {
                target: item_id(3),
                action: SemanticAction::Focus,
            },
            item_from_id,
        );
        assert_eq!(vl.focused_index(), Some(3));
        assert_eq!(vl.selected_index(), Some(2));
        assert!(sem_focus_eff.contains(&Effect::SetFocus(NodeId(50))));
        assert!(sem_focus_eff.contains(&Effect::RequestRedraw));

        // SemanticAction::Click selects item & activates it.
        let sem_click_eff = vl.handle_event_with_items(
            &InputEvent::SemanticAction {
                target: item_id(1),
                action: SemanticAction::Click,
            },
            item_from_id,
        );
        assert_eq!(vl.focused_index(), Some(1));
        assert_eq!(vl.selected_index(), Some(1));
        assert!(sem_click_eff.contains(&Effect::SetFocus(NodeId(50))));
        assert!(sem_click_eff.contains(&Effect::Activated(item_id(1))));
    }

    #[test]
    fn active_descendant_omitted_when_scrolled_off_screen_plus_push_and_clear() {
        let mut vl = VirtualList::new(
            NodeId(70),
            vec![],
            Size {
                width: 320.0,
                height: 160.0,
            },
        );
        assert!(vl.is_empty());
        assert_eq!(vl.focused_index(), None);

        // Pushing first item onto empty list initializes focused_index to 0.
        vl.push_item(40.0);
        assert_eq!(vl.len(), 1);
        assert_eq!(vl.focused_index(), Some(0));
        for _ in 1..200 {
            vl.push_item(40.0);
        }
        assert_eq!(vl.len(), 200);
        assert_eq!(vl.total_height(), 8_000.0);

        let select_eff = vl.select_index(1);
        assert_eq!(vl.focused_index(), Some(1));
        assert_eq!(vl.selected_index(), Some(1));
        assert!(select_eff.contains(&Effect::Activated(NodeId(70))));
        assert!(select_eff.contains(&Effect::RequestRedraw));

        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 320.0,
            height: 160.0,
        };
        // Focused item visible -> active_descendant set and tree passes audit.
        let visible_nodes = vl.semantics_nodes("Stream", rect, item_id, |i| format!("Row {i}"));
        let mut visible_tree = SemanticsTree::new(NodeId(70));
        for n in visible_nodes {
            visible_tree.push(n);
        }
        assert_eq!(
            visible_tree.find(NodeId(70)).unwrap().active_descendant,
            Some(item_id(1))
        );
        assert!(audit_semantics_tree(&visible_tree).is_empty());

        // Wheel-scroll far away from focused item -> active_descendant safely omitted & passes audit.
        vl.scroll_to_y(4_000.0);
        let offscreen_nodes = vl.semantics_nodes("Stream", rect, item_id, |i| format!("Row {i}"));
        let mut offscreen_tree = SemanticsTree::new(NodeId(70));
        for n in offscreen_nodes {
            offscreen_tree.push(n);
        }
        assert_eq!(
            offscreen_tree.find(NodeId(70)).unwrap().active_descendant,
            None
        );
        assert!(audit_semantics_tree(&offscreen_tree).is_empty());

        // clear_selection & set_focused_index validation.
        assert_eq!(vl.clear_selection(), vec![Effect::RequestRedraw]);
        assert!(vl.clear_selection().is_empty());
        assert_eq!(vl.selected_index(), None);
        vl.set_focused_index(Some(99_999));
        assert_eq!(vl.focused_index(), Some(199));
        vl.set_focused_index(None);
        assert_eq!(vl.focused_index(), None);
    }
}
