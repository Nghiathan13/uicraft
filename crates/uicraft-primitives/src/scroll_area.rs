//! Primitive `ScrollArea`: Ghép `ScrollModel` + `DragBehavior` (kéo thanh trượt dọc bằng Pointer Capture)
//! + xử lý cuộn chuột/trackpad (`PointerWheel`) + phím `PageUp`/`PageDown`/`Home`/`End`
//! + hàm ảo hóa danh sách `visible_range(...)`.
//!
//! Spec: Radix `ScrollArea` + W3C CSSOM View Module + WAI-ARIA APG Feed

use std::ops::Range;

use uicraft_behaviors::{
    DragBehavior, Effect, InputEvent, Key, NodeId, PointerButton, Rect, ScrollModel, Size,
    virtual_visible_range,
};

#[derive(Debug, Clone)]
pub struct ScrollArea {
    pub(crate) area_id: NodeId,
    pub(crate) v_thumb_id: NodeId,
    pub(crate) model: ScrollModel,
    thumb_drag: DragBehavior,
    focused: bool,
}

impl ScrollArea {
    pub fn new(area_id: NodeId, v_thumb_id: NodeId, viewport: Size, content: Size) -> Self {
        Self {
            area_id,
            v_thumb_id,
            model: ScrollModel::new(area_id, viewport, content),
            thumb_drag: DragBehavior::new(),
            focused: false,
        }
    }

    pub fn offset_x(&self) -> f64 {
        self.model.offset_x()
    }

    pub fn offset_y(&self) -> f64 {
        self.model.offset_y()
    }

    pub fn set_sizes(&mut self, viewport: Size, content: Size) -> Vec<Effect> {
        self.model.set_sizes(viewport, content)
    }

    pub fn scroll_into_view(&mut self, item_rect: Rect) -> Vec<Effect> {
        self.model.scroll_into_view(item_rect)
    }

    pub fn vertical_thumb(&self, track_length: f64) -> Option<(f64, f64)> {
        self.model.vertical_thumb(track_length, 24.0)
    }

    pub fn visible_range(
        &self,
        total_items: usize,
        item_height: f64,
        viewport_height: f64,
        overscan: usize,
    ) -> Range<usize> {
        virtual_visible_range(
            total_items,
            item_height,
            self.model.offset_y(),
            viewport_height,
            overscan,
        )
    }

    pub fn handle_event(&mut self, event: &InputEvent, v_track_length: f64) -> Vec<Effect> {
        match event {
            InputEvent::PointerWheel {
                delta_x, delta_y, ..
            } => self.model.scroll_by(-delta_x, -delta_y),
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.v_thumb_id) {
                    self.focused = true;
                    self.thumb_drag
                        .pointer_down(*button, self.v_thumb_id, *position)
                } else {
                    self.focused = *target == Some(self.area_id);
                    Vec::new()
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                if let Some(delta) = self.thumb_drag.pointer_move(*position) {
                    self.model
                        .drag_vertical_thumb(delta.dy, v_track_length, 24.0)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp { button, .. } => self.thumb_drag.pointer_up(*button),
            InputEvent::KeyDown { key, .. } if self.focused => match key {
                Key::PageDown => self.model.scroll_by(0.0, v_track_length * 0.85),
                Key::PageUp => self.model.scroll_by(0.0, -v_track_length * 0.85),
                Key::Home => self.model.scroll_to(0.0, 0.0),
                Key::End => self.model.scroll_to(0.0, self.model.max_scroll_y()),
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => self.thumb_drag.cancel(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Point;

    #[test]
    fn scroll_area_handles_wheel_and_scrollbar_thumb_drag() {
        let mut area = ScrollArea::new(
            NodeId(1),
            NodeId(2),
            Size {
                width: 300.0,
                height: 200.0,
            },
            Size {
                width: 300.0,
                height: 1000.0,
            },
        );

        // Cuộn chuột xuống 120px (delta_y âm = cuộn nội dung xuống).
        area.handle_event(
            &InputEvent::PointerWheel {
                delta_x: 0.0,
                delta_y: -120.0,
                target: Some(NodeId(1)),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 120.0);

        // Kéo thanh trượt dọc thêm 40px -> tổng hành trình thumb = 160px, max_scroll = 800 -> tăng thêm 200px!
        let down = area.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 295.0, y: 30.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            200.0,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(2))));

        area.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 295.0, y: 70.0 },
                target: Some(NodeId(2)),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 320.0);
    }
}
