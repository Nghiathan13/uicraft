//! Primitive `ScrollArea`: Ghép `ScrollModel` + `DragBehavior` (kéo thanh trượt dọc bằng Pointer Capture)
//! + xử lý cuộn chuột/trackpad (`PointerWheel`) + phím `PageUp`/`PageDown`/`Home`/`End`
//! + hàm ảo hóa danh sách `visible_range(...)`.
//!
//! Spec: Radix `ScrollArea` + W3C CSSOM View Module + WAI-ARIA APG Feed

use std::ops::Range;

use uicraft_behaviors::{
    DragBehavior, Effect, InputEvent, Key, NodeId, Point, PointerButton, Rect, ScrollModel,
    SemanticAction, Size, virtual_visible_range,
};

const SCROLL_KEY_STEP: f64 = 40.0;
const SCROLL_MIN_THUMB: f64 = 24.0;

#[derive(Debug, Clone)]
pub struct ScrollArea {
    pub(crate) area_id: NodeId,
    pub(crate) v_thumb_id: NodeId,
    pub(crate) h_thumb_id: Option<NodeId>,
    pub(crate) v_track_id: Option<NodeId>,
    pub(crate) h_track_id: Option<NodeId>,
    pub(crate) model: ScrollModel,
    drag_from_vertical_track: bool,
    thumb_drag: DragBehavior,
    h_drag: DragBehavior,
    vertical_grab: f64,
    horizontal_grab: f64,
    focused: bool,
}

impl ScrollArea {
    pub fn new(area_id: NodeId, v_thumb_id: NodeId, viewport: Size, content: Size) -> Self {
        Self {
            area_id,
            v_thumb_id,
            h_thumb_id: None,
            v_track_id: None,
            h_track_id: None,
            model: ScrollModel::new(area_id, viewport, content),
            drag_from_vertical_track: false,
            thumb_drag: DragBehavior::new(),
            h_drag: DragBehavior::new(),
            vertical_grab: 0.0,
            horizontal_grab: 0.0,
            focused: false,
        }
    }

    pub const fn with_horizontal_thumb(mut self, h_thumb_id: NodeId) -> Self {
        self.h_thumb_id = Some(h_thumb_id);
        self
    }

    pub const fn with_vertical_track(mut self, v_track_id: NodeId) -> Self {
        self.v_track_id = Some(v_track_id);
        self
    }

    /// Jump toward a primary press on the vertical track and continue dragging the thumb.
    /// Register the interactive track with [`Self::with_vertical_track`] and pass its bounds to
    /// [`Self::handle_event_on_tracks`].
    pub const fn with_vertical_track_drag(mut self, enabled: bool) -> Self {
        self.drag_from_vertical_track = enabled;
        self
    }

    pub const fn vertical_track_drag_enabled(&self) -> bool {
        self.drag_from_vertical_track
    }

    pub const fn with_horizontal_track(mut self, h_track_id: NodeId) -> Self {
        self.h_track_id = Some(h_track_id);
        self
    }

    pub const fn area_id(&self) -> NodeId {
        self.area_id
    }

    pub const fn v_thumb_id(&self) -> NodeId {
        self.v_thumb_id
    }

    pub const fn h_thumb_id(&self) -> Option<NodeId> {
        self.h_thumb_id
    }

    pub const fn v_track_id(&self) -> Option<NodeId> {
        self.v_track_id
    }

    pub const fn h_track_id(&self) -> Option<NodeId> {
        self.h_track_id
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id == self.area_id
            || id == self.v_thumb_id
            || Some(id) == self.h_thumb_id
            || Some(id) == self.v_track_id
            || Some(id) == self.h_track_id
    }

    pub const fn wheel_step(&self) -> f64 {
        SCROLL_KEY_STEP
    }

    pub fn model(&self) -> &ScrollModel {
        &self.model
    }

    pub fn viewport(&self) -> Size {
        self.model.viewport()
    }

    pub fn content(&self) -> Size {
        self.model.content()
    }

    pub fn max_scroll_x(&self) -> f64 {
        self.model.max_scroll_x()
    }

    pub fn max_scroll_y(&self) -> f64 {
        self.model.max_scroll_y()
    }

    pub fn scroll_progress_y(&self) -> f64 {
        let max_y = self.model.max_scroll_y();
        if max_y <= 0.0 {
            0.0
        } else {
            (self.model.offset_y() / max_y).clamp(0.0, 1.0)
        }
    }

    pub fn scroll_progress_x(&self) -> f64 {
        let max_x = self.model.max_scroll_x();
        if max_x <= 0.0 {
            0.0
        } else {
            (self.model.offset_x() / max_x).clamp(0.0, 1.0)
        }
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn is_dragging(&self) -> bool {
        self.thumb_drag.is_dragging() || self.h_drag.is_dragging()
    }

    pub fn is_dragging_vertical(&self) -> bool {
        self.thumb_drag.is_dragging()
    }

    pub fn is_dragging_horizontal(&self) -> bool {
        self.h_drag.is_dragging()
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

    pub fn scroll_to(&mut self, x: f64, y: f64) -> Vec<Effect> {
        self.model.scroll_to(x, y)
    }

    pub fn scroll_by(&mut self, dx: f64, dy: f64) -> Vec<Effect> {
        self.model.scroll_by(dx, dy)
    }

    pub fn scroll_into_view(&mut self, item_rect: Rect) -> Vec<Effect> {
        self.model.scroll_into_view(item_rect)
    }

    pub fn vertical_thumb(&self, track_length: f64) -> Option<(f64, f64)> {
        self.model.vertical_thumb(track_length, SCROLL_MIN_THUMB)
    }

    pub fn scroll_vertical_thumb_to(
        &mut self,
        thumb_offset: f64,
        track_length: f64,
    ) -> Vec<Effect> {
        self.model
            .scroll_vertical_thumb_to(thumb_offset, track_length, SCROLL_MIN_THUMB)
    }

    pub fn horizontal_thumb(&self, track_length: f64) -> Option<(f64, f64)> {
        self.model.horizontal_thumb(track_length, SCROLL_MIN_THUMB)
    }

    pub fn scroll_horizontal_thumb_to(
        &mut self,
        thumb_offset: f64,
        track_length: f64,
    ) -> Vec<Effect> {
        self.model
            .scroll_horizontal_thumb_to(thumb_offset, track_length, SCROLL_MIN_THUMB)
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
        self.handle_event_on_tracks(
            event,
            Rect {
                height: v_track_length,
                ..Rect::default()
            },
            Rect {
                width: self.viewport().width,
                ..Rect::default()
            },
        )
    }

    /// Use the current painted tracks in the same coordinate space as the pointer.
    pub fn handle_event_on_tracks(
        &mut self,
        event: &InputEvent,
        vertical_track: Rect,
        horizontal_track: Rect,
    ) -> Vec<Effect> {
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
                    self.begin_vertical_thumb_drag(*position, vertical_track)
                } else if self.drag_from_vertical_track
                    && self.v_track_id.is_some()
                    && *target == self.v_track_id
                    && let Some((_, thumb_height)) = self.vertical_thumb(vertical_track.height)
                    && thumb_height < vertical_track.height
                {
                    let thumb_top = position.y - vertical_track.y - thumb_height * 0.5;
                    let mut effects =
                        self.scroll_vertical_thumb_to(thumb_top, vertical_track.height);
                    // At an end of the track the thumb may clamp before reaching the pointer's center.
                    effects.extend(self.begin_vertical_thumb_drag(*position, vertical_track));
                    effects
                } else if let Some(h_id) = self.h_thumb_id
                    && *target == Some(h_id)
                {
                    let thumb_left = self
                        .horizontal_thumb(horizontal_track.width)
                        .map_or(0.0, |(left, _)| left);
                    self.horizontal_grab = position.x - horizontal_track.x - thumb_left;
                    self.focused = true;
                    let mut effects = vec![Effect::SetFocus(h_id)];
                    effects.extend(self.h_drag.pointer_down(*button, h_id, *position));
                    effects
                } else if *target == Some(self.area_id)
                    || (self.v_track_id.is_some() && *target == self.v_track_id)
                    || (self.h_track_id.is_some() && *target == self.h_track_id)
                {
                    self.focused = true;
                    vec![Effect::SetFocus(self.area_id)]
                } else {
                    self.focused = false;
                    Vec::new()
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                self.move_thumb(*position, vertical_track, horizontal_track)
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                position,
                ..
            } => {
                let mut effects = self.move_thumb(*position, vertical_track, horizontal_track);
                effects.extend(self.thumb_drag.pointer_up(PointerButton::Primary));
                effects.extend(self.h_drag.pointer_up(PointerButton::Primary));
                effects
            }
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                ..
            } if self.is_dragging() && !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                self.cancel_drag()
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                let page_step = (vertical_track.height * 0.85).max(SCROLL_KEY_STEP);
                match key {
                    Key::ArrowDown => self.model.scroll_by(0.0, SCROLL_KEY_STEP),
                    Key::ArrowUp => self.model.scroll_by(0.0, -SCROLL_KEY_STEP),
                    Key::ArrowRight => self.model.scroll_by(SCROLL_KEY_STEP, 0.0),
                    Key::ArrowLeft => self.model.scroll_by(-SCROLL_KEY_STEP, 0.0),
                    Key::PageDown => self.model.scroll_by(0.0, page_step),
                    Key::PageUp => self.model.scroll_by(0.0, -page_step),
                    Key::Space => {
                        let dy = if modifiers.shift {
                            -page_step
                        } else {
                            page_step
                        };
                        self.model.scroll_by(0.0, dy)
                    }
                    Key::Home => self.model.scroll_to(0.0, 0.0),
                    Key::End => self.model.scroll_to(0.0, self.model.max_scroll_y()),
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action }
                if *target == self.area_id
                    || *target == self.v_thumb_id
                    || self.h_thumb_id == Some(*target) =>
            {
                match action {
                    SemanticAction::Focus => {
                        self.focused = true;
                        vec![Effect::SetFocus(*target), Effect::RequestRedraw]
                    }
                    SemanticAction::Increment if *target == self.v_thumb_id => {
                        self.model.scroll_by(0.0, SCROLL_KEY_STEP)
                    }
                    SemanticAction::Decrement if *target == self.v_thumb_id => {
                        self.model.scroll_by(0.0, -SCROLL_KEY_STEP)
                    }
                    SemanticAction::SetValue(val) if *target == self.v_thumb_id => {
                        self.model.scroll_to(self.offset_x(), *val)
                    }
                    SemanticAction::Increment if self.h_thumb_id == Some(*target) => {
                        self.model.scroll_by(SCROLL_KEY_STEP, 0.0)
                    }
                    SemanticAction::Decrement if self.h_thumb_id == Some(*target) => {
                        self.model.scroll_by(-SCROLL_KEY_STEP, 0.0)
                    }
                    SemanticAction::SetValue(val) if self.h_thumb_id == Some(*target) => {
                        self.model.scroll_to(*val, self.offset_y())
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.cancel_drag(),
            _ => Vec::new(),
        }
    }

    fn begin_vertical_thumb_drag(&mut self, position: Point, track: Rect) -> Vec<Effect> {
        let thumb_top = self
            .vertical_thumb(track.height)
            .map_or(0.0, |(top, _)| top);
        self.vertical_grab = position.y - track.y - thumb_top;
        self.focused = true;
        let mut effects = vec![Effect::SetFocus(self.v_thumb_id)];
        effects.extend(self.thumb_drag.pointer_down(
            PointerButton::Primary,
            self.v_thumb_id,
            position,
        ));
        effects
    }

    fn cancel_drag(&mut self) -> Vec<Effect> {
        let mut effects = self.thumb_drag.cancel();
        effects.extend(self.h_drag.cancel());
        effects
    }

    fn move_thumb(
        &mut self,
        pointer: Point,
        vertical_track: Rect,
        horizontal_track: Rect,
    ) -> Vec<Effect> {
        if self.thumb_drag.is_dragging() {
            self.scroll_vertical_thumb_to(
                pointer.y - vertical_track.y - self.vertical_grab,
                vertical_track.height,
            )
        } else if self.h_drag.is_dragging() {
            self.scroll_horizontal_thumb_to(
                pointer.x - horizontal_track.x - self.horizontal_grab,
                horizontal_track.width,
            )
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Orientation, Point, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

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
        assert!(down.contains(&Effect::SetFocus(NodeId(2))));
        assert!(area.is_dragging());
        assert!(area.is_dragging_vertical());
        assert!(!area.is_dragging_horizontal());

        area.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 295.0, y: 70.0 },
                target: Some(NodeId(2)),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 320.0);
    }

    #[test]
    fn keyboard_scrolling_modifier_guards_and_semantic_actions() {
        let mut area = ScrollArea::new(
            NodeId(10),
            NodeId(11),
            Size {
                width: 300.0,
                height: 200.0,
            },
            Size {
                width: 900.0,
                height: 1000.0,
            },
        )
        .with_horizontal_thumb(NodeId(12))
        .with_vertical_track(NodeId(13))
        .with_horizontal_track(NodeId(14));

        assert_eq!(area.area_id(), NodeId(10));
        assert_eq!(area.v_thumb_id(), NodeId(11));
        assert_eq!(area.h_thumb_id(), Some(NodeId(12)));
        assert_eq!(area.v_track_id(), Some(NodeId(13)));
        assert_eq!(area.h_track_id(), Some(NodeId(14)));
        assert_eq!(area.viewport().width, 300.0);
        assert_eq!(area.content().height, 1000.0);
        assert_eq!(area.max_scroll_x(), 600.0);
        assert_eq!(area.max_scroll_y(), 800.0);
        assert_eq!(area.scroll_progress_y(), 0.0);

        // Unfocused key events do nothing.
        assert!(
            area.handle_event(
                &InputEvent::KeyDown {
                    key: Key::ArrowDown,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                200.0,
            )
            .is_empty()
        );
        assert_eq!(area.offset_y(), 0.0);

        // Click area focuses it.
        let focus_eff = area.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 50.0, y: 50.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            200.0,
        );
        assert_eq!(focus_eff, vec![Effect::SetFocus(NodeId(10))]);
        assert!(area.is_focused());

        // Modifier guard blocks Ctrl/Alt/Meta + ArrowDown.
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
            assert!(
                area.handle_event(
                    &InputEvent::KeyDown {
                        key: Key::ArrowDown,
                        repeat: false,
                        modifiers,
                    },
                    200.0,
                )
                .is_empty()
            );
        }

        // Arrow keys (40px steps).
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 40.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowUp,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 0.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowRight,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_x(), 40.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowLeft,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_x(), 0.0);

        // PageDown / PageUp / Space / Shift+Space (85% of 200 = 170px).
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::PageDown,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 170.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::Space,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 340.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::Space,
                repeat: false,
                modifiers: Modifiers {
                    shift: true,
                    ..Default::default()
                },
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 170.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::PageUp,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 0.0);

        // End / Home + progress.
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::End,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 800.0);
        assert_eq!(area.scroll_progress_y(), 1.0);
        area.handle_event(
            &InputEvent::KeyDown {
                key: Key::Home,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 0.0);
        assert_eq!(area.scroll_progress_y(), 0.0);

        // Clicking unrelated target clears focus.
        area.handle_event(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(999)),
            },
            200.0,
        );
        assert!(!area.is_focused());

        // SemanticAction::{Focus, Increment, Decrement, SetValue}.
        let sem_focus = area.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::Focus,
            },
            200.0,
        );
        assert_eq!(
            sem_focus,
            vec![Effect::SetFocus(NodeId(11)), Effect::RequestRedraw]
        );
        assert!(area.is_focused());

        area.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::Increment,
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 40.0);
        area.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::Decrement,
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 0.0);
        area.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::SetValue(400.0),
            },
            200.0,
        );
        assert_eq!(area.offset_y(), 400.0);
        assert!((area.scroll_progress_y() - 0.5).abs() < 1e-6);

        // WindowFocused(false) cancels active thumb drag cleanly.
        area.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 295.0, y: 100.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(11)),
            },
            200.0,
        );
        assert!(area.is_dragging_vertical());
        let cancel = area.handle_event(&InputEvent::WindowFocused(false), 200.0);
        assert!(cancel.contains(&Effect::ReleasePointer(NodeId(11))));
        assert!(!area.is_dragging());

        // Auto-semantics passes audit_semantics_tree with 0 violations.
        let area_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 200.0,
        };
        let thumb_rect = Rect {
            x: 292.0,
            y: 80.0,
            width: 6.0,
            height: 40.0,
        };
        let [region, scrollbar] = area.semantics_nodes("Changelog", area_rect, thumb_rect);
        assert_eq!(region.role, Role::Region);
        assert_eq!(region.children, [NodeId(11)]);
        assert_eq!(scrollbar.role, Role::ScrollBar);
        assert_eq!(scrollbar.orientation, Some(Orientation::Vertical));
        assert_eq!(scrollbar.controls, [NodeId(10)]);
        assert_eq!(scrollbar.value, Some(400.0));
        assert_eq!(scrollbar.value_text.as_deref(), Some("50%"));

        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([NodeId(10)]));
        tree.push(region);
        tree.push(scrollbar);
        assert!(audit_semantics_tree(&tree).is_empty());
    }

    #[test]
    fn horizontal_thumb_helpers_and_drag_work_cleanly() {
        let mut area = ScrollArea::new(
            NodeId(20),
            NodeId(21),
            Size {
                width: 200.0,
                height: 200.0,
            },
            Size {
                width: 1000.0,
                height: 200.0,
            },
        )
        .with_horizontal_thumb(NodeId(22));

        assert!(area.vertical_thumb(200.0).is_none());
        let (hx, hw) = area.horizontal_thumb(200.0).unwrap();
        assert_eq!(hx, 0.0);
        assert_eq!(hw, 40.0);

        let down = area.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 20.0, y: 195.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(22)),
            },
            200.0,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(22))));
        assert!(area.is_dragging_horizontal());
        assert!(!area.is_dragging_vertical());

        area.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 60.0, y: 195.0 },
                target: Some(NodeId(22)),
            },
            200.0,
        );
        assert!((area.offset_x() - 200.0).abs() < 1e-6);

        for x in [260.0, 250.0] {
            area.handle_event(
                &InputEvent::PointerMoved {
                    position: Point { x, y: 195.0 },
                    target: None,
                },
                200.0,
            );
            assert_eq!(area.offset_x(), 800.0);
        }

        area.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 70.0, y: 195.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(22)),
            },
            200.0,
        );
        assert!(!area.is_dragging());
        assert!((area.offset_x() - 250.0).abs() < 1e-6);

        area.scroll_horizontal_thumb_to(160.0, 200.0);
        assert!((area.offset_x() - 800.0).abs() < 1e-6);
        assert_eq!(area.scroll_progress_x(), 1.0);
    }
}
