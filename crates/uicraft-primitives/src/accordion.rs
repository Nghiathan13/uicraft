//! Primitives `Collapsible` & `Accordion`:
//! - `Collapsible`: 1 nút mở/đóng 1 vùng nội dung (`Disclosure` + `PressBehavior`).
//! - `Accordion`: Nhiều mục xếp dọc có `RovingFocus`, hỗ trợ chế độ `Single` (có/không cho phép
//!   đóng hết) và `Multiple` (mở nhiều mục cùng lúc).
//!
//! Spec: W3C WAI-ARIA APG Accordion & Disclosure Patterns

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton,
    PressBehavior, RovingFocus, RovingFocusOptions, SemanticAction,
};

#[derive(Debug, Clone)]
pub struct Collapsible {
    pub(crate) trigger_id: NodeId,
    pub(crate) disabled: bool,
    focused: bool,
    pub(crate) disclosure: Disclosure,
    press: PressBehavior,
}

impl Collapsible {
    pub fn new(trigger_id: NodeId, content_id: NodeId, initial_open: bool) -> Self {
        Self {
            trigger_id,
            disabled: false,
            focused: false,
            disclosure: Disclosure::new(content_id, initial_open),
            press: PressBehavior::new(),
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.set_focused(false);
        }
        self.disabled = disabled;
        self
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub fn content_id(&self) -> NodeId {
        self.disclosure.target()
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_pressed(self.trigger_id)
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled && focused {
            return Vec::new();
        }
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
        } else {
            let mut effects = self.press.cancel();
            effects.push(Effect::ClearFocus);
            effects.push(Effect::RequestRedraw);
            effects
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    let mut effects = self.set_focused(true);
                    effects.extend(self.press.pointer_down(*button, Some(self.trigger_id)));
                    effects
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    effects.extend(self.disclosure.toggle());
                }
                effects
            }
            InputEvent::KeyDown {
                key: key @ (Key::Enter | Key::Space),
                repeat,
                modifiers,
            } if self.focused && !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                self.press.key_down(key, *repeat, Some(self.trigger_id))
            }
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } => {
                let mut effects = self.press.key_up(key);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    effects.extend(self.disclosure.toggle());
                }
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            InputEvent::SemanticAction { target, action } if *target == self.trigger_id => {
                match action {
                    SemanticAction::Focus => self.set_focused(true),
                    SemanticAction::Click => {
                        let mut effects = self.press.cancel();
                        effects.push(Effect::Activated(self.trigger_id));
                        effects.extend(self.disclosure.toggle());
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccordionMode {
    /// Chỉ cho phép mở tối đa 1 mục; `collapsible = true` cho phép đóng mục đang mở để không còn mục nào mở.
    Single { collapsible: bool },
    /// Cho phép mở đồng thời nhiều mục.
    Multiple,
}

#[derive(Debug, Clone)]
pub struct AccordionSection {
    pub trigger_id: NodeId,
    pub content_id: NodeId,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct Accordion {
    pub(crate) sections: Vec<AccordionSection>,
    disclosures: Vec<Disclosure>,
    mode: AccordionMode,
    focus: RovingFocus,
    press: PressBehavior,
}

impl Accordion {
    pub fn new(
        sections: Vec<AccordionSection>,
        mode: AccordionMode,
        initial_open: &[NodeId],
    ) -> Self {
        let focus_items = sections
            .iter()
            .map(|s| FocusItem {
                id: s.trigger_id,
                disabled: s.disabled,
            })
            .collect();

        let mut opened_any = false;
        let disclosures = sections
            .iter()
            .map(|s| {
                let want_open = !s.disabled
                    && initial_open.contains(&s.trigger_id)
                    && (mode == AccordionMode::Multiple || !opened_any);
                if want_open {
                    opened_any = true;
                }
                Disclosure::new(s.content_id, want_open)
            })
            .collect();

        Self {
            sections,
            disclosures,
            mode,
            focus: RovingFocus::new(
                focus_items,
                RovingFocusOptions {
                    orientation: Orientation::Vertical,
                    loop_navigation: true,
                },
            ),
            press: PressBehavior::new(),
        }
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    pub fn sections(&self) -> &[AccordionSection] {
        &self.sections
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.sections.iter().any(|section| section.trigger_id == id)
    }

    pub fn is_disabled(&self, id: NodeId) -> bool {
        self.sections
            .iter()
            .any(|section| section.trigger_id == id && section.disabled)
    }

    /// An expanded header in non-collapsible mode stays focusable but cannot be activated.
    pub fn is_locked(&self, id: NodeId) -> bool {
        matches!(self.mode, AccordionMode::Single { collapsible: false }) && self.is_open(id)
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if target.is_some_and(|id| self.section_index(id).is_none()) || target == self.focused() {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        self.focus.set_focused_into(target, &mut effects);
        effects
    }

    pub fn is_open(&self, trigger_id: NodeId) -> bool {
        self.section_index(trigger_id)
            .is_some_and(|i| self.disclosures[i].is_open())
    }

    fn section_index(&self, trigger_id: NodeId) -> Option<usize> {
        self.sections
            .iter()
            .position(|s| s.trigger_id == trigger_id && !s.disabled)
    }

    fn toggle_section(&mut self, trigger_id: NodeId) -> Vec<Effect> {
        let Some(idx) = self.section_index(trigger_id) else {
            return Vec::new();
        };

        let currently_open = self.disclosures[idx].is_open();
        match self.mode {
            AccordionMode::Multiple => self.disclosures[idx].toggle(),
            AccordionMode::Single { collapsible } => {
                if currently_open {
                    if collapsible {
                        self.disclosures[idx].close()
                    } else {
                        Vec::new()
                    }
                } else {
                    let mut effects = Vec::new();
                    for (i, d) in self.disclosures.iter_mut().enumerate() {
                        if i == idx {
                            effects.extend(d.open());
                        } else {
                            effects.extend(d.close());
                        }
                    }
                    effects
                }
            }
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if target.is_some_and(|id| self.is_disabled(id)) {
                    return self.press.cancel();
                }
                let valid = target.filter(|id| self.section_index(*id).is_some());
                let mut effects = self.set_focused(valid);
                let actionable = valid.filter(|&id| !self.is_locked(id));
                self.press
                    .pointer_down_into(*button, actionable, &mut effects);
                effects
            }
            InputEvent::PointerUp { button, target, .. } => {
                let valid =
                    target.filter(|id| self.section_index(*id).is_some() && !self.is_locked(*id));
                let mut effects = self.press.pointer_up(*button, valid);
                if let Some(id) = valid
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.toggle_section(id));
                }
                effects
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => match key {
                Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus.handle_key_down(key));
                    effects
                }
                Key::Enter | Key::Space => {
                    let actionable = self.focused().filter(|&id| !self.is_locked(id));
                    self.press.key_down(key, *repeat, actionable)
                }
                _ => Vec::new(),
            },
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } => {
                let mut effects = self.press.key_up(key);
                if let Some(id) = self.focus.focused()
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.toggle_section(id));
                }
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            InputEvent::SemanticAction { target, action }
                if self.section_index(*target).is_some() =>
            {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click if !self.is_locked(*target) => {
                        let mut effects = self.set_focused(Some(*target));
                        effects.push(Effect::Activated(*target));
                        effects.extend(self.toggle_section(*target));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn collapsible_toggles_open_state() {
        let mut c = Collapsible::new(NodeId(1), NodeId(2), false);
        c.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        let effects = c.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(c.is_open());
        assert!(effects.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));
    }

    #[test]
    fn collapsible_cancels_armed_activation_and_exposes_the_visible_panel() {
        let trigger = NodeId(1);
        let panel = NodeId(2);
        let mut disclosure = Collapsible::new(trigger, panel, true);
        let semantic = |action| InputEvent::SemanticAction {
            target: trigger,
            action,
        };
        assert!(
            disclosure
                .handle_event(&semantic(SemanticAction::Focus))
                .contains(&Effect::SetFocus(trigger))
        );
        let keydown = |key, modifiers| InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        };
        let keyup = InputEvent::KeyUp { key: Key::Space };
        disclosure.handle_event(&keydown(
            Key::Space,
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        ));
        assert!(!disclosure.is_pressed());
        disclosure.handle_event(&keyup);
        disclosure.handle_event(&keydown(Key::Escape, Modifiers::default()));
        assert!(disclosure.is_open());

        disclosure.handle_event(&keydown(Key::Space, Modifiers::default()));
        assert!(disclosure.is_pressed());
        disclosure.handle_event(&InputEvent::WindowFocused(false));
        disclosure.handle_event(&keyup);
        assert!(disclosure.is_open());
        let node = disclosure.trigger_semantics("Details", Default::default());
        assert_eq!(node.expanded, Some(true));
        assert_eq!(node.controls, [panel]);
        let content = disclosure
            .content_semantics("", Default::default(), [])
            .unwrap();
        assert_eq!(content.labelled_by, [trigger]);

        disclosure.handle_event(&keydown(Key::Space, Modifiers::default()));
        assert!(
            disclosure
                .handle_event(&semantic(SemanticAction::Click))
                .contains(&Effect::Activated(trigger))
        );
        disclosure.handle_event(&keyup);
        assert!(!disclosure.is_open());
        let node = disclosure.trigger_semantics("Details", Default::default());
        assert_eq!(node.label, "Details");
        assert_eq!(node.expanded, Some(false));
        assert!(node.controls.is_empty());
        assert!(
            disclosure
                .content_semantics("", Default::default(), [])
                .is_none()
        );

        disclosure.handle_event(&keydown(Key::Space, Modifiers::default()));
        let mut disclosure = disclosure.with_disabled(true);
        assert!(!disclosure.is_focused() && !disclosure.is_pressed());
        for action in [SemanticAction::Focus, SemanticAction::Click] {
            assert!(disclosure.handle_event(&semantic(action)).is_empty());
        }
        let node = disclosure.trigger_semantics("Details", Default::default());
        assert!(node.disabled && !node.focusable_when_disabled);
        assert!(!disclosure.is_open());
    }

    #[test]
    fn accordion_single_mode_closes_previous_and_respects_collapsible() {
        let sections = vec![
            AccordionSection {
                trigger_id: NodeId(1),
                content_id: NodeId(11),
                disabled: false,
            },
            AccordionSection {
                trigger_id: NodeId(2),
                content_id: NodeId(12),
                disabled: false,
            },
            AccordionSection {
                trigger_id: NodeId(3),
                content_id: NodeId(13),
                disabled: true,
            },
        ];
        let mut acc = Accordion::new(
            sections,
            AccordionMode::Single { collapsible: false },
            &[NodeId(3), NodeId(1)],
        );
        assert!(acc.is_open(NodeId(1)));
        assert!(!acc.is_open(NodeId(2)));
        assert!(!acc.is_open(NodeId(3)));
        let state = acc
            .trigger_semantics(NodeId(1), "Locked", Default::default())
            .unwrap();
        assert!(state.disabled && state.focusable_when_disabled);
        assert!(
            acc.handle_event(&InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Focus,
            })
            .contains(&Effect::SetFocus(NodeId(1)))
        );
        assert!(
            acc.handle_event(&InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Click,
            })
            .is_empty()
        );

        // collapsible = false -> nhấn vào mục 1 đang mở sẽ KHÔNG đóng được.
        acc.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        acc.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(acc.is_open(NodeId(1)));

        // Nhấn ArrowDown -> Space -> mở mục 2 và tự động đóng mục 1!
        acc.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        acc.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        acc.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(!acc.is_open(NodeId(1)));
        assert!(acc.is_open(NodeId(2)));
    }
}
