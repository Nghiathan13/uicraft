//! Site navigation with disclosure buttons and optional delayed hover activation.
//!
//! Spec: W3C WAI-ARIA APG Disclosure Navigation Menu Pattern + Radix NavigationMenu

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, HoverIntent, HoverTransition, InputEvent, Key, NodeId, Orientation, Point,
    PointerButton, PressBehavior, Rect, Role, RovingFocus, RovingFocusOptions, SafePolygon,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavMenuLink {
    pub id: NodeId,
    pub label: String,
}

impl NavMenuLink {
    pub fn new(id: NodeId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }

    pub fn semantics_node(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::Link, self.label.clone()).with_bounds(bounds)
    }
}

#[derive(Debug, Clone)]
pub struct NavigationMenu {
    nav_id: NodeId,
    viewport_id: NodeId,
    timer_id: TimerId,
    items: Vec<NavMenuItem>,
    links: Vec<Vec<NavMenuLink>>,
    disclosure: bool,
    active_index: Option<usize>,
    pending_open: Option<usize>,
    pending_close: bool,
    roving: RovingFocus,
    focused_link: Option<NodeId>,
    press: PressBehavior,
    intent: HoverIntent,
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
            .map(|item| FocusItem {
                id: item.trigger_id,
                disabled: item.disabled,
            })
            .collect();
        let links = vec![Vec::new(); items.len()];
        Self {
            nav_id,
            viewport_id,
            timer_id,
            items,
            links,
            disclosure: false,
            active_index: None,
            pending_open: None,
            pending_close: false,
            roving: RovingFocus::new(
                focus_items,
                RovingFocusOptions {
                    orientation: Orientation::Horizontal,
                    loop_navigation: true,
                },
            ),
            focused_link: None,
            press: PressBehavior::new(),
            intent: HoverIntent::new(viewport_id, timer_id, 200, 150),
            safe_polygon: None,
            last_pointer: Point::default(),
        }
    }

    /// Use ordinary disclosure buttons and native Tab order, without hover opening.
    pub fn with_disclosure(mut self) -> Self {
        self.disclosure = true;
        self.clear_timing();
        self
    }

    /// Register the links shown by a trigger. The host handles their Activated effects.
    pub fn with_links(
        mut self,
        trigger: NodeId,
        links: impl IntoIterator<Item = NavMenuLink>,
    ) -> Self {
        if let Some(index) = self.trigger_index(trigger) {
            self.links[index] = links.into_iter().collect();
            if self.focused_link.is_some_and(|id| !self.is_active_link(id)) {
                self.focused_link = None;
                self.press.cancel();
            }
        }
        self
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
        self.active_index.and_then(|index| self.items.get(index))
    }

    pub fn active_links(&self) -> &[NavMenuLink] {
        self.active_index
            .map_or(&[], |index| self.links[index].as_slice())
    }

    pub const fn is_open(&self) -> bool {
        self.active_index.is_some()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused_link.or_else(|| self.roving.focused())
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn cancel_pointer(&mut self) -> Vec<Effect> {
        self.press.pointer_up(PointerButton::Primary, None)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.trigger_index(id).is_some()
            || (self.is_open() && id == self.viewport_id)
            || self.active_item().is_some_and(|item| item.content_id == id)
            || self.is_active_link(id)
    }

    pub fn tab_order(&self) -> Vec<NodeId> {
        let mut stops = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            if item.disabled {
                continue;
            }
            stops.push(item.trigger_id);
            if self.active_index == Some(index) {
                stops.extend(self.active_links().iter().map(|link| link.id));
            }
        }
        stops
    }

    fn trigger_index(&self, id: NodeId) -> Option<usize> {
        self.items.iter().position(|item| item.trigger_id == id)
    }

    fn enabled_trigger(&self, id: NodeId) -> Option<usize> {
        self.trigger_index(id)
            .filter(|&index| !self.items[index].disabled)
    }

    fn is_active_link(&self, id: NodeId) -> bool {
        self.active_links().iter().any(|link| link.id == id)
    }

    fn is_focusable(&self, id: NodeId) -> bool {
        self.enabled_trigger(id).is_some() || self.is_active_link(id)
    }

    fn update_focus(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if self.focused() == target {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        if let Some(id) = target
            && self.is_active_link(id)
        {
            self.roving.set_focused(None);
            self.focused_link = Some(id);
            effects.extend([Effect::SetFocus(id), Effect::RequestRedraw]);
        } else {
            let link_had_focus = self.focused_link.take().is_some();
            self.roving.set_focused_into(target, &mut effects);
            if link_had_focus && target.is_none() {
                effects.extend([Effect::ClearFocus, Effect::RequestRedraw]);
            }
        }
        effects
    }

    /// Synchronize focus with the host. Leaving the navigation closes its disclosure.
    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if target.is_some_and(|id| !self.is_focusable(id)) {
            return Vec::new();
        }
        let mut effects = self.update_focus(target);
        if target.is_none() {
            effects.extend(self.close(false));
        } else if !effects.is_empty() || self.focused_link.is_some() {
            effects.extend(self.clear_timing());
        }
        effects
    }

    fn clear_timing(&mut self) -> Vec<Effect> {
        self.pending_open = None;
        self.pending_close = false;
        self.safe_polygon = None;
        self.intent.cancel()
    }

    fn reveal(&mut self, index: usize) -> Vec<Effect> {
        let mut effects = self.clear_timing();
        if self.active_index != Some(index) {
            self.active_index = Some(index);
            effects.extend([
                Effect::OpenChanged {
                    target: self.viewport_id,
                    open: true,
                },
                Effect::RequestRedraw,
            ]);
        }
        effects
    }

    pub fn open_index(&mut self, index: usize) -> Vec<Effect> {
        let Some(item) = self.items.get(index).filter(|item| !item.disabled) else {
            return Vec::new();
        };
        if self.active_index == Some(index) {
            return self.clear_timing();
        }
        let mut effects = self.update_focus(Some(item.trigger_id));
        effects.extend(self.reveal(index));
        effects
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        let trigger = self.active_item().map(|item| item.trigger_id);
        let mut effects = self.clear_timing();
        self.press.cancel_into(&mut effects);
        if self.active_index.take().is_some() {
            effects.extend([
                Effect::OpenChanged {
                    target: self.viewport_id,
                    open: false,
                },
                Effect::RequestRedraw,
            ]);
        }
        if restore_focus && let Some(id) = trigger {
            effects.extend(self.update_focus(Some(id)));
            if !effects.contains(&Effect::SetFocus(id)) {
                effects.push(Effect::SetFocus(id));
            }
        } else if self.focused_link.is_some() {
            effects.extend(self.update_focus(None));
        }
        effects
    }

    fn activate(&mut self, target: NodeId, toggle: bool) -> Vec<Effect> {
        if let Some(index) = self.enabled_trigger(target) {
            return if toggle && self.active_index == Some(index) {
                self.close(true)
            } else {
                self.open_index(index)
            };
        }
        if self.is_active_link(target) {
            let mut effects = self.close(false);
            effects.push(Effect::Activated(target));
            return effects;
        }
        Vec::new()
    }

    fn inside_content(
        &self,
        target: Option<NodeId>,
        position: Point,
        viewport: Option<Rect>,
    ) -> bool {
        self.is_open()
            && (target == Some(self.viewport_id)
                || self
                    .active_item()
                    .is_some_and(|item| target == Some(item.content_id))
                || target.is_some_and(|id| self.is_active_link(id))
                || viewport.is_some_and(|rect| rect.contains(position)))
    }

    fn handle_hover(
        &mut self,
        position: Point,
        target: Option<NodeId>,
        viewport: Option<Rect>,
        now: Timestamp,
    ) -> Vec<Effect> {
        let previous = std::mem::replace(&mut self.last_pointer, position);
        if self.pressed().is_some() {
            return Vec::new();
        }
        if let Some(index) = target.and_then(|id| self.enabled_trigger(id)) {
            if self.is_open() {
                return if self.focused_link.is_some() {
                    self.clear_timing()
                } else {
                    self.reveal(index)
                };
            }
            if self.pending_open != Some(index) {
                self.pending_open = Some(index);
                let (_, effects) = self.intent.pointer_enter(false, now, None);
                return effects;
            }
            return Vec::new();
        }
        if self.inside_content(target, position, viewport)
            || self.focused_link.is_some()
            || !self.is_open()
        {
            return self.clear_timing();
        }
        if let Some(viewport) = viewport {
            let trigger = Rect {
                x: previous.x - 24.0,
                y: previous.y - 16.0,
                width: 48.0,
                height: 32.0,
            };
            let polygon = self
                .safe_polygon
                .get_or_insert_with(|| SafePolygon::new(trigger, viewport, previous));
            if matches!(
                polygon.evaluate(position),
                SafePolygonHit::InsideCorridor
                    | SafePolygonHit::InsideTrigger
                    | SafePolygonHit::EnteredTarget
            ) {
                self.pending_close = false;
                return self.intent.cancel();
            }
        }
        if self.pending_close {
            return Vec::new();
        }
        self.pending_close = true;
        let (_, effects) = self.intent.pointer_leave(true, now, None);
        effects
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        viewport: Option<Rect>,
        now: Timestamp,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerMoved { position, target } if !self.disclosure => {
                self.handle_hover(*position, *target, viewport, now)
            }
            InputEvent::TimerFired(id) if *id == self.timer_id && !self.disclosure => {
                match self.intent.handle_timer(*id, now, None) {
                    HoverTransition::ShouldOpen => self
                        .pending_open
                        .take()
                        .map_or_else(Vec::new, |index| self.reveal(index)),
                    HoverTransition::ShouldClose => self.close(false),
                    HoverTransition::None => Vec::new(),
                }
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                position,
                target,
            } => {
                if let Some(id) = target.filter(|&id| self.is_focusable(id)) {
                    let mut effects = self.update_focus(Some(id));
                    effects.extend(self.clear_timing());
                    self.press
                        .pointer_down_into(PointerButton::Primary, Some(id), &mut effects);
                    effects
                } else if target.is_some_and(|id| self.trigger_index(id).is_some())
                    || self.inside_content(*target, *position, viewport)
                {
                    self.press.cancel()
                } else {
                    self.set_focused(None)
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let mut effects = self.press.pointer_up(PointerButton::Primary, *target);
                if let Some(id) = target
                    && effects.contains(&Effect::Activated(*id))
                {
                    effects.retain(|effect| *effect != Effect::Activated(*id));
                    effects.extend(self.activate(*id, true));
                }
                effects
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => match key {
                Key::Escape if self.is_open() || self.pending_open.is_some() => {
                    self.close(self.focused().is_some())
                }
                Key::Enter if !repeat => self
                    .focused()
                    .map_or_else(Vec::new, |id| self.activate(id, self.disclosure)),
                Key::Space if self.focused_link.is_none() => {
                    let target = self.focused();
                    self.press.key_down(key, *repeat, target)
                }
                Key::ArrowDown if !self.disclosure => self
                    .roving
                    .focused()
                    .and_then(|id| self.enabled_trigger(id))
                    .map_or_else(Vec::new, |index| self.open_index(index)),
                _ if !self.disclosure && self.focused_link.is_none() => {
                    let mut effects = self.roving.handle_key_down(key);
                    if !effects.is_empty() {
                        self.press.cancel_into(&mut effects);
                        if self.is_open()
                            && let Some(index) = self
                                .roving
                                .focused()
                                .and_then(|id| self.enabled_trigger(id))
                        {
                            effects.extend(self.reveal(index));
                        }
                    }
                    effects
                }
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key: Key::Space } => {
                let focused = self.focused();
                let mut effects = self.press.key_up(&Key::Space);
                if let Some(id) = focused
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.retain(|effect| *effect != Effect::Activated(id));
                    effects.extend(self.activate(id, self.disclosure));
                }
                effects
            }
            InputEvent::SemanticAction { target, action } if self.is_focusable(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => self.activate(*target, true),
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.close(false),
            _ => Vec::new(),
        }
    }

    pub fn navigation_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let children = self.items.iter().enumerate().flat_map(|(index, item)| {
            [
                Some(item.trigger_id),
                (self.active_index == Some(index)).then_some(item.content_id),
            ]
            .into_iter()
            .flatten()
        });
        SemanticsNode::new(self.nav_id, Role::Navigation, label)
            .with_bounds(bounds)
            .with_children(children)
    }

    pub fn trigger_semantics(&self, index: usize, bounds: Rect) -> Option<SemanticsNode> {
        let item = self.items.get(index)?;
        let open = self.active_index == Some(index);
        let mut node = SemanticsNode::new(item.trigger_id, Role::Button, item.label.clone())
            .with_bounds(bounds)
            .with_disabled(item.disabled)
            .with_expanded(open);
        if open {
            node = node.with_controls([item.content_id]);
        }
        Some(node)
    }

    pub fn content_semantics(&self, bounds: Rect) -> Option<SemanticsNode> {
        let item = self.active_item()?;
        Some(
            SemanticsNode::new(item.content_id, Role::Region, item.label.clone())
                .with_bounds(bounds)
                .with_children(self.active_links().iter().map(|link| link.id)),
        )
    }

    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        bar_bounds: Rect,
        trigger_bounds: &[Rect],
        viewport_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = vec![self.navigation_semantics(label, bar_bounds)];
        nodes.extend((0..self.items.len()).filter_map(|index| {
            self.trigger_semantics(
                index,
                trigger_bounds.get(index).copied().unwrap_or(bar_bounds),
            )
        }));
        nodes.extend(self.content_semantics(viewport_bounds));
        nodes.extend(
            self.active_links()
                .iter()
                .map(|link| link.semantics_node(viewport_bounds)),
        );
        nodes
    }
}
