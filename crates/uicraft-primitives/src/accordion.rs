//! Primitives `Collapsible` & `Accordion`:
//! - `Collapsible`: 1 nút mở/đóng 1 vùng nội dung (`Disclosure` + `PressBehavior`).
//! - `Accordion`: Nhiều mục xếp dọc có `RovingFocus`, hỗ trợ chế độ `Single` (có/không cho phép
//!   đóng hết) và `Multiple` (mở nhiều mục cùng lúc).
//!
//! Spec: W3C WAI-ARIA APG Accordion & Disclosure Patterns

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton,
    PressBehavior, RovingFocus, RovingFocusOptions,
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
        self.disabled = disabled;
        self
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
                ..
            } if self.focused => self.press.key_down(key, *repeat, Some(self.trigger_id)),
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
                let want_open = initial_open.contains(&s.trigger_id)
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
                let valid = target.filter(|id| self.section_index(*id).is_some());
                let mut effects = self.focus.set_focused(valid);
                effects.extend(self.press.pointer_down(*button, valid));
                effects
            }
            InputEvent::PointerUp { button, target, .. } => {
                let valid = target.filter(|id| self.section_index(*id).is_some());
                let mut effects = self.press.pointer_up(*button, valid);
                if let Some(id) = valid
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.toggle_section(id));
                }
                effects
            }
            InputEvent::KeyDown { key, repeat, .. } => match key {
                Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus.handle_key_down(key));
                    effects
                }
                Key::Enter | Key::Space => self.press.key_down(key, *repeat, self.focus.focused()),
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
        ];
        let mut acc = Accordion::new(
            sections,
            AccordionMode::Single { collapsible: false },
            &[NodeId(1)],
        );
        assert!(acc.is_open(NodeId(1)));
        assert!(!acc.is_open(NodeId(2)));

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
