//! Hành vi `CrossContainerDnd` (Kéo-Thả đa vùng chứa chuẩn Kanban / Thư mục, 0 dependencies).
//!
//! Spec: Atlassian Pragmatic Drag and Drop + dnd-kit + React Aria DnD
//!
//! Mở rộng từ `ReorderBehavior` (1 danh sách) sang **nhiều container** (vd các cột Kanban
//! `Todo -> Doing -> Done` hoặc kéo tập tin thả vào thư mục `IntoItem(folder_id)`):
//! - Hỗ trợ cả **Pointer Drag** (với ngưỡng kích hoạt `threshold_px` + `CapturePointer`/`ReleasePointer`)
//!   và **Keyboard Accessible Drag** (`Space`/`Enter` nhấc mục, mũi tên chuyển vị trí/cột, `Escape` hủy).
//! - Tự chặn thả vào chính mục đang kéo hoặc vào container không hợp lệ.
//! - Kèm hàm tiện ích [`apply_cross_container_transfer`] chuyển dữ liệu giữa 2 `Vec<T>` không bao giờ lệch chỉ số.

use crate::{Effect, Key, NodeId, Point, PointerButton};

/// Định danh một vùng chứa (vd cột Kanban, danh sách, ngăn chứa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContainerId(pub u64);

/// Vị trí đích khi thả phần tử vào một vùng chứa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropPosition {
    /// Chèn vào chỉ số `index` (trước phần tử hiện tại ở vị trí đó).
    AtIndex(usize),
    /// Đẩy vào cuối vùng chứa.
    Append,
    /// Thả lồng vào bên trong một phần tử đích (vd thả tập tin vào thư mục).
    IntoItem(NodeId),
}

/// Đích thả đầy đủ gồm vùng chứa và vị trí cụ thể.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DropTarget {
    pub container: ContainerId,
    pub position: DropPosition,
}

/// Trạng thái một phiên kéo đang diễn ra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveCrossDrag {
    pub item: NodeId,
    pub source_container: ContainerId,
    pub source_index: usize,
    pub target: DropTarget,
    pub via_keyboard: bool,
}

/// Kết quả khi chốt thả phần tử thành công.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossDropOutcome {
    pub item: NodeId,
    pub from_container: ContainerId,
    pub from_index: usize,
    pub to: DropTarget,
}

/// Thông tin mô tả 1 container cho chế độ điều hướng bàn phím đa cột.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainerDescriptor {
    pub id: ContainerId,
    pub item_count: usize,
    pub disabled: bool,
}

/// Bộ máy kéo-thả đa vùng chứa (Kanban / Thư mục).
#[derive(Debug, Clone)]
pub struct CrossContainerDnd {
    threshold_px: f64,
    capture_on_drag: bool,
    pending_pointer: Option<(NodeId, ContainerId, usize, Point)>,
    active: Option<ActiveCrossDrag>,
    pointer_over_target: bool,
}

impl Default for CrossContainerDnd {
    fn default() -> Self {
        Self::new()
    }
}

impl CrossContainerDnd {
    pub const fn new() -> Self {
        Self {
            threshold_px: 4.0,
            capture_on_drag: false,
            pending_pointer: None,
            active: None,
            pointer_over_target: false,
        }
    }

    pub fn with_threshold(mut self, threshold_px: f64) -> Self {
        self.threshold_px = threshold_px.max(0.0);
        self
    }

    /// Wait for the drag threshold before capturing the pointer, allowing ordinary clicks.
    pub const fn with_capture_on_drag(mut self) -> Self {
        self.capture_on_drag = true;
        self
    }

    pub const fn active(&self) -> Option<&ActiveCrossDrag> {
        self.active.as_ref()
    }

    pub const fn is_dragging(&self) -> bool {
        self.active.is_some()
    }

    pub fn pointer_source(&self) -> Option<NodeId> {
        self.pending_pointer_item().or_else(|| {
            self.active
                .filter(|drag| !drag.via_keyboard)
                .map(|drag| drag.item)
        })
    }

    pub fn pending_pointer_item(&self) -> Option<NodeId> {
        self.pending_pointer.map(|(item, _, _, _)| item)
    }

    /// The target currently indicated by the keyboard or the physical pointer.
    pub fn drop_target(&self) -> Option<DropTarget> {
        self.active
            .filter(|drag| drag.via_keyboard || self.pointer_over_target)
            .map(|drag| drag.target)
    }

    /// Bắt đầu nhấn chuột lên 1 phần tử có thể kéo.
    pub fn pointer_down(
        &mut self,
        button: PointerButton,
        item: NodeId,
        source_container: ContainerId,
        source_index: usize,
        position: Point,
    ) -> Vec<Effect> {
        if button != PointerButton::Primary {
            return Vec::new();
        }
        self.pending_pointer = Some((item, source_container, source_index, position));
        if self.capture_on_drag {
            Vec::new()
        } else {
            vec![Effect::CapturePointer(item)]
        }
    }

    /// Di chuyển chuột trong lúc kéo. `hovered_target` do tầng layout/hit-test cung cấp.
    pub fn pointer_move(
        &mut self,
        position: Point,
        hovered_target: Option<DropTarget>,
    ) -> Vec<Effect> {
        if let Some((item, src_c, src_idx, start_pt)) = self.pending_pointer {
            let dx = position.x - start_pt.x;
            let dy = position.y - start_pt.y;
            if (dx * dx + dy * dy).sqrt() >= self.threshold_px {
                self.pending_pointer = None;
                let initial = hovered_target.filter(|t| is_valid_drop(item, *t));
                self.pointer_over_target = initial.is_some();
                let initial = initial.unwrap_or(DropTarget {
                    container: src_c,
                    position: DropPosition::AtIndex(src_idx),
                });
                self.active = Some(ActiveCrossDrag {
                    item,
                    source_container: src_c,
                    source_index: src_idx,
                    target: initial,
                    via_keyboard: false,
                });
                let mut effects = vec![Effect::RequestRedraw];
                if self.capture_on_drag {
                    effects.push(Effect::CapturePointer(item));
                }
                return effects;
            }
            return Vec::new();
        }

        let previous = self.drop_target();
        if let Some(drag) = self.active.as_mut().filter(|drag| !drag.via_keyboard) {
            let next = hovered_target.filter(|&target| is_valid_drop(drag.item, target));
            self.pointer_over_target = next.is_some();
            if let Some(target) = next {
                drag.target = target;
            }
            if previous != next {
                return vec![Effect::RequestRedraw];
            }
        }

        Vec::new()
    }

    /// Thả chuột: chốt di chuyển nếu đang kéo và đích khác nguồn (hoặc thả vào thư mục).
    pub fn pointer_up(&mut self, button: PointerButton) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        if button != PointerButton::Primary {
            return (None, Vec::new());
        }

        if let Some((item, _, _, _)) = self.pending_pointer.take() {
            let effects = if self.capture_on_drag {
                Vec::new()
            } else {
                vec![Effect::ReleasePointer(item)]
            };
            return (None, effects);
        }

        let Some(drag) = self.active.take() else {
            return (None, Vec::new());
        };
        let mut effects = vec![Effect::ReleasePointer(drag.item), Effect::RequestRedraw];
        let outcome = finalize_outcome(drag);
        if let Some(out) = outcome
            && out.from_container == out.to.container
            && let DropPosition::AtIndex(to_idx) = out.to.position
        {
            effects.push(Effect::Reordered {
                item: out.item,
                from: out.from_index,
                to: to_idx,
            });
        }
        (outcome, effects)
    }

    /// Commit using the actual location at release. Releasing away from a valid target cancels.
    pub fn pointer_up_at(
        &mut self,
        button: PointerButton,
        target: Option<DropTarget>,
    ) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        if button != PointerButton::Primary || self.active.is_some_and(|drag| drag.via_keyboard) {
            return (None, Vec::new());
        }
        if let Some(drag) = &mut self.active {
            let Some(target) = target.filter(|&target| is_valid_drop(drag.item, target)) else {
                return (None, self.cancel());
            };
            drag.target = target;
        }
        self.pointer_up(button)
    }

    /// Hủy phiên kéo (vd nhấn `Escape` hoặc cửa sổ mất tiêu điểm).
    pub fn cancel(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        if let Some((item, _, _, _)) = self.pending_pointer.take()
            && !self.capture_on_drag
        {
            effects.push(Effect::ReleasePointer(item));
        }
        if let Some(drag) = self.active.take() {
            if !drag.via_keyboard {
                effects.push(Effect::ReleasePointer(drag.item));
            }
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    /// Chế độ kéo-thả bằng bàn phím (chuẩn Accessibility):
    /// - `Space` / `Enter` khi chưa kéo: nhấc `focused_item`.
    /// - `ArrowUp` / `ArrowDown`: đổi vị trí trong cùng container hiện tại.
    /// - `ArrowLeft` / `ArrowRight`: chuyển sang container kế bên (bỏ qua container bị `disabled`).
    /// - `Space` / `Enter` khi đang kéo: chốt thả và trả về [`CrossDropOutcome`].
    /// - `Escape`: hủy và trả phần tử về vị trí cũ.
    pub fn handle_key_down(
        &mut self,
        key: &Key,
        focused: Option<(NodeId, ContainerId, usize)>,
        containers: &[ContainerDescriptor],
    ) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        match key {
            Key::Space | Key::Enter => {
                if let Some(drag) = self.active.take() {
                    let mut effects = vec![Effect::RequestRedraw];
                    let outcome = finalize_outcome(drag);
                    if let Some(out) = outcome
                        && out.from_container == out.to.container
                        && let DropPosition::AtIndex(to_idx) = out.to.position
                    {
                        effects.push(Effect::Reordered {
                            item: out.item,
                            from: out.from_index,
                            to: to_idx,
                        });
                    }
                    return (outcome, effects);
                }

                if let Some((item, src_c, src_idx)) = focused {
                    self.active = Some(ActiveCrossDrag {
                        item,
                        source_container: src_c,
                        source_index: src_idx,
                        target: DropTarget {
                            container: src_c,
                            position: DropPosition::AtIndex(src_idx),
                        },
                        via_keyboard: true,
                    });
                    return (None, vec![Effect::RequestRedraw]);
                }
                (None, Vec::new())
            }
            Key::Escape => (None, self.cancel()),
            Key::ArrowUp | Key::ArrowDown => {
                let Some(drag) = self.active.as_mut() else {
                    return (None, Vec::new());
                };
                let max_idx = containers
                    .iter()
                    .find(|c| c.id == drag.target.container)
                    .map(|c| {
                        if drag.target.container == drag.source_container {
                            c.item_count.saturating_sub(1)
                        } else {
                            c.item_count
                        }
                    })
                    .unwrap_or(0);
                let cur_idx = match drag.target.position {
                    DropPosition::AtIndex(i) => i,
                    DropPosition::Append => max_idx,
                    DropPosition::IntoItem(_) => 0,
                };
                let next_idx = if matches!(key, Key::ArrowUp) {
                    cur_idx.saturating_sub(1)
                } else {
                    (cur_idx + 1).min(max_idx)
                };
                if next_idx != cur_idx || !matches!(drag.target.position, DropPosition::AtIndex(_))
                {
                    drag.target.position = DropPosition::AtIndex(next_idx);
                    return (None, vec![Effect::RequestRedraw]);
                }
                (None, Vec::new())
            }
            Key::ArrowLeft | Key::ArrowRight => {
                let Some(drag) = self.active.as_mut() else {
                    return (None, Vec::new());
                };
                let Some(cur_pos) = containers
                    .iter()
                    .position(|c| c.id == drag.target.container)
                else {
                    return (None, Vec::new());
                };
                let step: isize = if matches!(key, Key::ArrowRight) {
                    1
                } else {
                    -1
                };
                let mut probe = cur_pos as isize + step;
                while probe >= 0 && (probe as usize) < containers.len() {
                    let cand = containers[probe as usize];
                    if !cand.disabled {
                        let cur_idx = match drag.target.position {
                            DropPosition::AtIndex(i) => i,
                            DropPosition::Append => cand.item_count,
                            DropPosition::IntoItem(_) => 0,
                        };
                        let clamped = if cand.id == drag.source_container {
                            cur_idx.min(cand.item_count.saturating_sub(1))
                        } else {
                            cur_idx.min(cand.item_count)
                        };
                        drag.target = DropTarget {
                            container: cand.id,
                            position: DropPosition::AtIndex(clamped),
                        };
                        return (None, vec![Effect::RequestRedraw]);
                    }
                    probe += step;
                }
                (None, Vec::new())
            }
            _ => (None, Vec::new()),
        }
    }
}

#[inline]
fn is_valid_drop(dragged_item: NodeId, target: DropTarget) -> bool {
    // Cấm thả lồng phần tử vào chính nó!
    !matches!(target.position, DropPosition::IntoItem(id) if id == dragged_item)
}

fn finalize_outcome(drag: ActiveCrossDrag) -> Option<CrossDropOutcome> {
    if !is_valid_drop(drag.item, drag.target) {
        return None;
    }
    let unchanged = drag.target.container == drag.source_container
        && drag.target.position == DropPosition::AtIndex(drag.source_index);
    if unchanged {
        return None;
    }
    Some(CrossDropOutcome {
        item: drag.item,
        from_container: drag.source_container,
        from_index: drag.source_index,
        to: drag.target,
    })
}

/// Áp dụng an toàn kết quả di chuyển phần tử trong cùng 1 `Vec<T>` (tránh lệch chỉ số).
pub fn apply_same_container_move<T>(
    items: &mut Vec<T>,
    from: usize,
    position: DropPosition,
) -> bool {
    if from >= items.len() {
        return false;
    }
    let elem = items.remove(from);
    let insert_at = match position {
        DropPosition::AtIndex(idx) => idx.min(items.len()),
        DropPosition::Append => items.len(),
        DropPosition::IntoItem(_) => {
            items.insert(from, elem);
            return false;
        }
    };
    items.insert(insert_at, elem);
    true
}

/// Áp dụng an toàn kết quả chuyển phần tử giữa 2 danh sách khác nhau `src` -> `dst`.
pub fn apply_cross_container_transfer<T>(
    src: &mut Vec<T>,
    dst: &mut Vec<T>,
    from_index: usize,
    position: DropPosition,
) -> bool {
    if from_index >= src.len() {
        return false;
    }
    match position {
        DropPosition::AtIndex(idx) => {
            let elem = src.remove(from_index);
            let at = idx.min(dst.len());
            dst.insert(at, elem);
            true
        }
        DropPosition::Append => {
            let elem = src.remove(from_index);
            dst.push(elem);
            true
        }
        DropPosition::IntoItem(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delayed_capture_uses_release_location_and_cancels_outside() {
        let mut dnd = CrossContainerDnd::new().with_capture_on_drag();
        let card = NodeId(10);
        let origin = ContainerId(1);
        let destination = DropTarget {
            container: ContainerId(2),
            position: DropPosition::AtIndex(0),
        };
        let start = Point { x: 10.0, y: 10.0 };
        let across = Point { x: 20.0, y: 10.0 };

        assert!(
            dnd.pointer_down(PointerButton::Primary, card, origin, 0, start)
                .is_empty()
        );
        assert_eq!(dnd.pending_pointer_item(), Some(card));
        assert!(dnd.pointer_move(start, Some(destination)).is_empty());
        assert!(
            dnd.pointer_move(across, Some(destination))
                .contains(&Effect::CapturePointer(card))
        );
        assert_eq!(dnd.drop_target(), Some(destination));
        assert_eq!(dnd.pointer_move(across, None), [Effect::RequestRedraw]);
        assert_eq!(dnd.drop_target(), None);
        let (outcome, effects) = dnd.pointer_up_at(PointerButton::Primary, None);
        assert_eq!(outcome, None);
        assert!(effects.contains(&Effect::ReleasePointer(card)));

        dnd.pointer_down(PointerButton::Primary, card, origin, 0, start);
        dnd.pointer_move(across, None);
        let (outcome, _) = dnd.pointer_up_at(PointerButton::Primary, Some(destination));
        assert_eq!(outcome.unwrap().to, destination);
    }

    #[test]
    fn pointer_drag_moves_item_between_kanban_columns_and_blocks_self_drop() {
        let mut dnd = CrossContainerDnd::new().with_threshold(4.0);
        let col_todo = ContainerId(1);
        let col_done = ContainerId(2);
        let card = NodeId(10);

        let eff = dnd.pointer_down(
            PointerButton::Primary,
            card,
            col_todo,
            1,
            Point { x: 10.0, y: 10.0 },
        );
        assert_eq!(eff, vec![Effect::CapturePointer(card)]);
        assert!(!dnd.is_dragging());

        // Di chuyển vượt ngưỡng -> bắt đầu kéo và cố thả vào chính nó (bị chặn!)
        let _ = dnd.pointer_move(
            Point { x: 20.0, y: 10.0 },
            Some(DropTarget {
                container: col_todo,
                position: DropPosition::IntoItem(card),
            }),
        );
        assert!(dnd.is_dragging());
        assert_eq!(
            dnd.active().unwrap().target,
            DropTarget {
                container: col_todo,
                position: DropPosition::AtIndex(1),
            }
        );

        // Di chuyển sang cột Done ở vị trí 0
        let _ = dnd.pointer_move(
            Point { x: 240.0, y: 30.0 },
            Some(DropTarget {
                container: col_done,
                position: DropPosition::AtIndex(0),
            }),
        );
        let (outcome, up_eff) = dnd.pointer_up(PointerButton::Primary);
        assert!(up_eff.contains(&Effect::ReleasePointer(card)));
        let outcome = outcome.expect("Phải chốt di chuyển sang cột Done");
        assert_eq!(outcome.from_container, col_todo);
        assert_eq!(outcome.to.container, col_done);

        let mut todo = vec!["A", "B", "C"];
        let mut done = vec!["X"];
        assert!(apply_cross_container_transfer(
            &mut todo,
            &mut done,
            outcome.from_index,
            outcome.to.position
        ));
        assert_eq!(todo, vec!["A", "C"]);
        assert_eq!(done, vec!["B", "X"]);
    }

    #[test]
    fn keyboard_drag_skips_disabled_column_and_escape_cancels() {
        let mut dnd = CrossContainerDnd::new();
        let cols = [
            ContainerDescriptor {
                id: ContainerId(1),
                item_count: 3,
                disabled: false,
            },
            ContainerDescriptor {
                id: ContainerId(2),
                item_count: 2,
                disabled: true, // Cột bị khóa -> phải bỏ qua!
            },
            ContainerDescriptor {
                id: ContainerId(3),
                item_count: 1,
                disabled: false,
            },
        ];

        // Nhấc mục bằng Space
        let (out, _) =
            dnd.handle_key_down(&Key::Space, Some((NodeId(5), ContainerId(1), 2)), &cols);
        assert!(out.is_none());
        assert!(dnd.is_dragging());

        // ArrowRight -> nhảy qua cột 2 (disabled) tới cột 3!
        let _ = dnd.handle_key_down(&Key::ArrowRight, None, &cols);
        assert_eq!(dnd.active().unwrap().target.container, ContainerId(3));
        // Index tự clamp về item_count=1 của cột 3
        assert_eq!(
            dnd.active().unwrap().target.position,
            DropPosition::AtIndex(1)
        );

        // Enter -> chốt thả
        let (drop, _) = dnd.handle_key_down(&Key::Enter, None, &cols);
        let drop = drop.expect("Phải chốt drop sang cột 3");
        assert_eq!(drop.to.container, ContainerId(3));
        assert!(!dnd.is_dragging());

        // Nhấc lại rồi Escape -> hủy hoàn toàn
        let _ = dnd.handle_key_down(&Key::Space, Some((NodeId(5), ContainerId(3), 1)), &cols);
        let (cancelled, _) = dnd.handle_key_down(&Key::Escape, None, &cols);
        assert!(cancelled.is_none());
        assert!(!dnd.is_dragging());
    }
}
