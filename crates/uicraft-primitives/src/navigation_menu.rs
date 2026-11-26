//! Primitive `NavigationMenu` (Mega-Menu thanh điều hướng ngang chuẩn Radix / Reka UI):
//! - Ghép `RovingFocus (Horizontal)` + `HoverIntent` + `SafePolygon` + `FocusRecovery`.
//! - Chuyển tức thì giữa các mục menu khi viewport đang mở (zero delay), bảo vệ chuột đi chéo vào
//!   vùng nội dung qua `SafePolygon`, đóng bằng `Escape` hoặc click ngoài.
//!
//! Spec: Radix / Reka UI `NavigationMenu` + Floating UI `safePolygon`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, FocusRecovery, HoverIntent, HoverTransition, InputEvent, Key, NodeId,
    Orientation, Point, PointerButton, Rect, Role, RovingFocus, RovingFocusOptions, SafePolygon,
    SafePolygonHit, SemanticAction, SemanticsNode, TimerId, Timestamp,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavMenuItem {
    pub trigger_id: NodeId,
    pub content_id: NodeId,
    pub label: String,
    pub disabled: bool,
}

impl NavMenuItem {
    pub fn new(trigger_id: NodeId, content_id: NodeId, label: impl Into<String>) -> Self {
        Self {
            trigger_id,
            content_id,
            label: label.into(),
            disabled: false,
        }
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Debug, Clone)]
pub struct NavigationMenu {
    nav_id: NodeId,
    viewport_id: NodeId,
    timer_id: TimerId,
    items: Vec<NavMenuItem>,
    active_index: Option<usize>,
    pending_open: Option<usize>,
    roving: RovingFocus,
    intent: HoverIntent,
    recovery: FocusRecovery,
    safe_polygon: Option<SafePolygon>,
    last_pointer: Point,
}

impl NavigationMenu {
    pub fn new(
        nav_id: NodeId,
        viewport_id: NodeId,
        timer_id: TimerId,
        items: Vec<NavMenuItem>,
    ) -> Self {
        let focus_items = items
            .iter()
            .map(|it| FocusItem {
                id: it.trigger_id,
                disabled: it.disabled,
            })
            .collect();
        let roving = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation: Orientation::Horizontal,
                loop_navigation: true,
            },
        );
        Self {
            nav_id,
            viewport_id,
            timer_id,
            items,
            active_index: None,
            pending_open: None,
            roving,
            intent: HoverIntent::new(viewport_id, timer_id, 200, 150),
            recovery: FocusRecovery::new(),
            safe_polygon: None,
            last_pointer: Point::default(),
        }
    }

    pub const fn nav_id(&self) -> NodeId {
        self.nav_id
    }

    pub const fn viewport_id(&self) -> NodeId {
        self.viewport_id
    }

    pub fn items(&self) -> &[NavMenuItem] {
        &self.items
    }

    pub const fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    pub fn active_item(&self) -> Option<&NavMenuItem> {
        self.active_index.and_then(|i| self.items.get(i))
    }

    pub const fn is_open(&self) -> bool {
        self.active_index.is_some()
    }

    pub fn open_index(&mut self, index: usize) -> Vec<Effect> {
        let Some(item) = self.items.get(index) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let was_open = self.active_index.is_some();
        if self.active_index == Some(index) {
            return Vec::new();
        }
        if !was_open {
            self.recovery.capture(Some(item.trigger_id));
        }
        self.active_index = Some(index);
        self.pending_open = None;
        self.safe_polygon = None;
        let mut eff = self.roving.set_focused(Some(item.trigger_id));
        eff.push(Effect::OpenChanged {
            target: self.viewport_id,
            open: true,
        });
        eff.push(Effect::RequestRedraw);
        eff
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if self.active_index.is_none() && self.pending_open.is_none() {
            return Vec::new();
        }
        self.active_index = None;
        self.pending_open = None;
        self.safe_polygon = None;
        let mut eff = vec![
            Effect::CancelTimer(self.timer_id),
            Effect::OpenChanged {
                target: self.viewport_id,
                open: false,
            },
            Effect::RequestRedraw,
        ];
        if restore_focus {
            eff.extend(self.recovery.restore());
        } else {
            self.recovery.clear();
        }
        eff
    }

    /// Xử lý sự kiện với tùy chọn `viewport_rect` để kích hoạt hành lang `SafePolygon` chống đóng nhầm.
    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        viewport_rect: Option<Rect>,
        now: Timestamp,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { position, target } => {
                let prev_pt = self.last_pointer;
                self.last_pointer = *position;
                if let Some(tid) = *target
                    && let Some(idx) = self.items.iter().position(|it| it.trigger_id == tid)
                {
                    if self.items[idx].disabled {
                        return Vec::new();
                    }
                    // Nếu đang mở rồi thì đổi sang mục mới ngay lập tức (0 delay kiểu Radix/Reka!)
                    if self.active_index.is_some() {
                        return self.open_index(idx);
                    }
                    self.pending_open = Some(idx);
                    let (_tr, eff) = self.intent.pointer_enter(false, now, None);
                    return eff;
                }

                let inside_content = *target == Some(self.viewport_id)
                    || self
                        .active_item()
                        .is_some_and(|it| *target == Some(it.content_id));
                if inside_content {
                    self.safe_polygon = None;
                    let (_tr, eff) = self.intent.pointer_enter(self.is_open(), now, None);
                    return eff;
                }

                if self.active_index.is_some() {
                    if let Some(vrect) = viewport_rect {
                        let trigger_rect = Rect {
                            x: prev_pt.x - 24.0,
                            y: prev_pt.y - 16.0,
                            width: 48.0,
                            height: 32.0,
                        };
                        let poly = self
                            .safe_polygon
                            .get_or_insert_with(|| SafePolygon::new(trigger_rect, vrect, prev_pt));
                        if matches!(
                            poly.evaluate(*position),
                            SafePolygonHit::InsideCorridor
                                | SafePolygonHit::InsideTrigger
                                | SafePolygonHit::EnteredTarget
                        ) {
                            return Vec::new();
                        }
                    }
                    let (_tr, eff) = self.intent.pointer_leave(true, now, None);
                    return eff;
                }
                Vec::new()
            }
            InputEvent::TimerFired(id) if *id == self.timer_id => {
                let transition = self.intent.handle_timer(*id, now, None);
                match transition {
                    HoverTransition::ShouldOpen => {
                        if let Some(idx) = self.pending_open.take() {
                            self.open_index(idx)
                        } else {
                            Vec::new()
                        }
                    }
                    HoverTransition::ShouldClose => self.close(false),
                    HoverTransition::None => Vec::new(),
                }
            }
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if let Some(tid) = *target
                    && let Some(idx) = self.items.iter().position(|it| it.trigger_id == tid)
                {
                    return if self.active_index == Some(idx) {
                        self.close(true)
                    } else {
                        self.open_index(idx)
                    };
                }
                let inside_content = *target == Some(self.viewport_id)
                    || self
                        .active_item()
                        .is_some_and(|it| *target == Some(it.content_id));
                if !inside_content && self.active_index.is_some() {
                    return self.close(false);
                }
                Vec::new()
            }
            InputEvent::KeyDown { key, .. } => match key {
                Key::Escape if self.active_index.is_some() => self.close(true),
                Key::Enter | Key::Space | Key::ArrowDown => {
                    if let Some(fid) = self.roving.focused()
                        && let Some(idx) = self.items.iter().position(|it| it.trigger_id == fid)
                    {
                        return self.open_index(idx);
                    }
                    Vec::new()
                }
                _ => {
                    let mut eff = self.roving.handle_key_down(key);
                    if self.active_index.is_some()
                        && let Some(fid) = self.roving.focused()
                        && let Some(idx) = self.items.iter().position(|it| it.trigger_id == fid)
                    {
                        eff.extend(self.open_index(idx));
                    }
                    eff
                }
            },
            InputEvent::SemanticAction { target, action } => {
                if let Some(idx) = self.items.iter().position(|it| it.trigger_id == *target) {
                    match action {
                        SemanticAction::Click => {
                            if self.active_index == Some(idx) {
                                self.close(true)
                            } else {
                                self.open_index(idx)
                            }
                        }
                        SemanticAction::Focus => self.roving.set_focused(Some(*target)),
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Navigation` + triggers `Role::Button` + active content `Role::Region`).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        bar_bounds: Rect,
        trigger_bounds: &[Rect],
        viewport_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut child_ids: Vec<NodeId> = self.items.iter().map(|it| it.trigger_id).collect();
        if let Some(active) = self.active_item() {
            child_ids.push(active.content_id);
        }

        let mut nodes = Vec::with_capacity(self.items.len() + 2);
        nodes.push(
            SemanticsNode::new(self.nav_id, Role::Navigation, label)
                .with_bounds(bar_bounds)
                .with_children(child_ids),
        );
        for (i, it) in self.items.iter().enumerate() {
            let b = trigger_bounds.get(i).copied().unwrap_or(bar_bounds);
            nodes.push(
                SemanticsNode::new(it.trigger_id, Role::Button, it.label.clone())
                    .with_bounds(b)
                    .with_disabled(it.disabled)
                    .with_expanded(self.active_index == Some(i)),
            );
        }
        if let Some(active) = self.active_item() {
            nodes.push(
                SemanticsNode::new(active.content_id, Role::Region, active.label.clone())
                    .with_bounds(viewport_bounds),
            );
        }
        nodes
    }
}
