//! Primitive `Carousel` (Khung trượt Slide chuẩn WAI-ARIA APG / Ark UI):
//! - Hỗ trợ `loop_slides`, nút `prev` / `next`, chỉ báo chấm `dots` (`Role::Tab`), phím `ArrowLeft`/`ArrowRight`/`Home`/`End`.
//! - Hỗ trợ Autoplay dùng đồng hồ ảo (`TimerId`) và **tự động tạm dừng khi hover hoặc focus** (đúng chuẩn WAI-ARIA APG!).
//!
//! Spec: W3C WAI-ARIA APG Carousel Pattern + Reka UI Carousel

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, LiveRegion, NodeId, PointerButton, Rect, Role, SemanticAction,
    SemanticsNode, TimerId,
};

#[derive(Debug, Clone)]
pub struct Carousel {
    region_id: NodeId,
    prev_id: NodeId,
    next_id: NodeId,
    status_id: NodeId,
    tablist_id: NodeId,
    dot_ids: Vec<NodeId>,
    active_index: usize,
    loop_slides: bool,
    autoplay_timer: Option<(TimerId, u64)>,
    paused_by_user: bool,
    hovered: bool,
    focused: bool,
}

impl Carousel {
    pub fn new(
        region_id: NodeId,
        prev_id: NodeId,
        next_id: NodeId,
        status_id: NodeId,
        tablist_id: NodeId,
        dot_ids: Vec<NodeId>,
    ) -> Self {
        Self {
            region_id,
            prev_id,
            next_id,
            status_id,
            tablist_id,
            dot_ids,
            active_index: 0,
            loop_slides: true,
            autoplay_timer: None,
            paused_by_user: false,
            hovered: false,
            focused: false,
        }
    }

    pub const fn with_loop(mut self, loop_slides: bool) -> Self {
        self.loop_slides = loop_slides;
        self
    }

    pub const fn with_autoplay(mut self, timer_id: TimerId, interval_ms: u64) -> Self {
        self.autoplay_timer = Some((timer_id, interval_ms));
        self
    }

    pub fn slide_count(&self) -> usize {
        self.dot_ids.len()
    }

    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    pub const fn is_autoplay_paused(&self) -> bool {
        self.paused_by_user || self.hovered || self.focused
    }

    pub fn can_prev(&self) -> bool {
        self.slide_count() > 1 && (self.loop_slides || self.active_index > 0)
    }

    pub fn can_next(&self) -> bool {
        self.slide_count() > 1 && (self.loop_slides || self.active_index + 1 < self.slide_count())
    }

    /// Khởi động bộ hẹn giờ autoplay ban đầu (nếu `with_autoplay` được bật).
    pub fn start_autoplay(&self) -> Vec<Effect> {
        if let Some((tid, ms)) = self.autoplay_timer
            && !self.is_autoplay_paused()
            && self.slide_count() > 1
        {
            vec![Effect::ScheduleTimer {
                id: tid,
                delay_ms: ms,
            }]
        } else {
            Vec::new()
        }
    }

    pub fn set_paused(&mut self, paused: bool) -> Vec<Effect> {
        self.paused_by_user = paused;
        if let Some((tid, ms)) = self.autoplay_timer {
            if self.is_autoplay_paused() {
                vec![Effect::CancelTimer(tid), Effect::RequestRedraw]
            } else {
                vec![
                    Effect::ScheduleTimer {
                        id: tid,
                        delay_ms: ms,
                    },
                    Effect::RequestRedraw,
                ]
            }
        } else {
            vec![Effect::RequestRedraw]
        }
    }

    pub fn go_to(&mut self, index: usize) -> Vec<Effect> {
        if self.dot_ids.is_empty() {
            return Vec::new();
        }
        let next = index.min(self.dot_ids.len() - 1);
        if next == self.active_index {
            return Vec::new();
        }
        self.active_index = next;
        let mut eff = vec![
            Effect::SelectionChanged(vec![self.dot_ids[next]]),
            Effect::RequestRedraw,
        ];
        if let Some((tid, ms)) = self.autoplay_timer
            && !self.is_autoplay_paused()
        {
            eff.push(Effect::ScheduleTimer {
                id: tid,
                delay_ms: ms,
            });
        }
        eff
    }

    pub fn next_slide(&mut self) -> Vec<Effect> {
        let n = self.slide_count();
        if n <= 1 {
            return Vec::new();
        }
        let target = if self.active_index + 1 < n {
            self.active_index + 1
        } else if self.loop_slides {
            0
        } else {
            return Vec::new();
        };
        self.go_to(target)
    }

    pub fn prev_slide(&mut self) -> Vec<Effect> {
        let n = self.slide_count();
        if n <= 1 {
            return Vec::new();
        }
        let target = if self.active_index > 0 {
            self.active_index - 1
        } else if self.loop_slides {
            n - 1
        } else {
            return Vec::new();
        };
        self.go_to(target)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        let mut eff = vec![Effect::RequestRedraw];
        if let Some((tid, ms)) = self.autoplay_timer {
            if self.is_autoplay_paused() {
                eff.push(Effect::CancelTimer(tid));
            } else {
                eff.push(Effect::ScheduleTimer {
                    id: tid,
                    delay_ms: ms,
                });
            }
        }
        eff
    }

    fn owns_node(&self, id: NodeId) -> bool {
        id == self.region_id
            || id == self.prev_id
            || id == self.next_id
            || self.dot_ids.contains(&id)
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { target, .. } => {
                let now_hovered = target.is_some_and(|id| self.owns_node(id));
                if now_hovered != self.hovered {
                    self.hovered = now_hovered;
                    if let Some((tid, ms)) = self.autoplay_timer {
                        return if self.is_autoplay_paused() {
                            vec![Effect::CancelTimer(tid)]
                        } else {
                            vec![Effect::ScheduleTimer {
                                id: tid,
                                delay_ms: ms,
                            }]
                        };
                    }
                }
                Vec::new()
            }
            InputEvent::TimerFired(tid) => {
                if let Some((auto_id, _)) = self.autoplay_timer
                    && *tid == auto_id
                    && !self.is_autoplay_paused()
                {
                    return self.next_slide();
                }
                Vec::new()
            }
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.prev_id) {
                    return self.prev_slide();
                }
                if *target == Some(self.next_id) {
                    return self.next_slide();
                }
                if let Some(tid) = *target
                    && let Some(idx) = self.dot_ids.iter().position(|&d| d == tid)
                {
                    return self.go_to(idx);
                }
                Vec::new()
            }
            InputEvent::KeyDown { key, .. } if self.focused => match key {
                Key::ArrowLeft => self.prev_slide(),
                Key::ArrowRight => self.next_slide(),
                Key::Home => self.go_to(0),
                Key::End => self.go_to(self.slide_count().saturating_sub(1)),
                _ => Vec::new(),
            },
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Click => {
                    if *target == self.prev_id {
                        self.prev_slide()
                    } else if *target == self.next_id {
                        self.next_slide()
                    } else if let Some(idx) = self.dot_ids.iter().position(|&d| d == *target) {
                        self.go_to(idx)
                    } else {
                        Vec::new()
                    }
                }
                SemanticAction::Focus if self.owns_node(*target) => self.set_focused(true),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: `Role::Region` + Prev/Next `Button` + `Status` + `TabList` -> Dots `Tab`.
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        region_bounds: Rect,
        prev_bounds: Rect,
        next_bounds: Rect,
        dot_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let children = vec![self.prev_id, self.next_id, self.status_id, self.tablist_id];

        let mut nodes = Vec::with_capacity(self.dot_ids.len() + 5);
        nodes.push(
            SemanticsNode::new(self.region_id, Role::Region, label)
                .with_bounds(region_bounds)
                .with_children(children),
        );
        nodes.push(
            SemanticsNode::new(self.prev_id, Role::Button, "Previous Slide")
                .with_bounds(prev_bounds)
                .with_disabled(!self.can_prev()),
        );
        nodes.push(
            SemanticsNode::new(self.next_id, Role::Button, "Next Slide")
                .with_bounds(next_bounds)
                .with_disabled(!self.can_next()),
        );
        let total = self.slide_count();
        let current = if total == 0 { 0 } else { self.active_index + 1 };
        nodes.push(
            SemanticsNode::new(
                self.status_id,
                Role::Status,
                format!("Slide {current} of {total}"),
            )
            .with_bounds(region_bounds)
            .with_live(LiveRegion::Polite),
        );
        nodes.push(
            SemanticsNode::new(self.tablist_id, Role::TabList, "Slides")
                .with_bounds(region_bounds)
                .with_children(self.dot_ids.clone()),
        );
        for (i, &dot_id) in self.dot_ids.iter().enumerate() {
            let b = dot_bounds.get(i).copied().unwrap_or(region_bounds);
            nodes.push(
                SemanticsNode::new(dot_id, Role::Tab, format!("Slide {}", i + 1))
                    .with_bounds(b)
                    .with_selected(i == self.active_index),
            );
        }
        nodes
    }
}
