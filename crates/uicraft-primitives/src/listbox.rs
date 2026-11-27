//! Primitive `Listbox`: Ghép 4 behaviors từ Tầng 2:
//! `RovingFocus` (dọc) + `PressBehavior` + `SelectionModel` + `Typeahead`.
//!
//! Spec: W3C WAI-ARIA APG Listbox Pattern

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel, TimerId, Timestamp, Typeahead,
    TypeaheadItem,
};

#[derive(Debug, Clone)]
pub struct ListboxItem {
    pub id: NodeId,
    pub label: String,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct Listbox {
    pub(crate) items: Vec<TypeaheadItem>,
    mode: SelectionMode,
    focus: RovingFocus,
    press: PressBehavior,
    selection: SelectionModel,
    typeahead: Typeahead,
}

impl Listbox {
    pub fn new(
        items: impl IntoIterator<Item = ListboxItem>,
        mode: SelectionMode,
        timer_id: TimerId,
    ) -> Self {
        let items: Vec<TypeaheadItem> = items
            .into_iter()
            .map(|item| TypeaheadItem {
                id: item.id,
                label: item.label,
                disabled: item.disabled,
            })
            .collect();

        let focus_items = items
            .iter()
            .map(|item| FocusItem {
                id: item.id,
                disabled: item.disabled,
            })
            .collect();

        let first_enabled = items.iter().find(|i| !i.disabled).map(|i| i.id);

        Self {
            items,
            mode,
            focus: RovingFocus::new(
                focus_items,
                RovingFocusOptions {
                    orientation: Orientation::Vertical,
                    loop_navigation: true,
                },
            ),
            press: PressBehavior::new(),
            selection: SelectionModel::new(mode, false).with_initial(first_enabled),
            typeahead: Typeahead::new(timer_id, 500),
        }
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.selection.first_selected()
    }

    pub fn is_focused(&self, id: NodeId) -> bool {
        self.focus.focused() == Some(id)
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn typeahead_query(&self) -> &str {
        self.typeahead.query()
    }

    fn is_enabled(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    /// Xử lý sự kiện và ghi `Effect` vào buffer `out` tái sử dụng (0 heap alloc trên các phím điều hướng & chuột!).
    pub fn handle_event_into(&mut self, event: &InputEvent, now: Timestamp, out: &mut Vec<Effect>) {
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                self.typeahead.reset_into(out);
                let valid = target.filter(|id| self.is_enabled(*id));
                if *button == PointerButton::Primary {
                    self.focus.set_focused_into(valid, out);
                    self.press.pointer_down_into(*button, valid, out);
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let start = out.len();
                let valid = target.filter(|id| self.is_enabled(*id));
                self.press.pointer_up_into(*button, valid, out);
                self.select_if_activated_since(start, out);
            }
            InputEvent::KeyDown { key, repeat, .. } => match key {
                Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End => {
                    self.typeahead.reset_into(out);
                    self.press.cancel_into(out);
                    self.focus.handle_key_down_into(key, out);
                }
                Key::Tab => {
                    self.typeahead.reset_into(out);
                    if self.focus.focused().is_none() {
                        self.focus
                            .set_focused_into(self.selection.first_selected(), out);
                    } else {
                        self.focus.handle_key_down_into(&Key::ArrowDown, out);
                    }
                }
                Key::Escape => {
                    self.typeahead.reset_into(out);
                    self.press.cancel_into(out);
                    self.focus.set_focused_into(None, out);
                }
                Key::Space | Key::Enter => {
                    self.press
                        .key_down_into(key, *repeat, self.focus.focused(), out);
                }
                Key::Character(text) if !repeat => {
                    let result =
                        self.typeahead
                            .handle_char(text, now, &self.items, self.focus.focused());
                    out.extend(result.effects);
                    if let Some(matched) = result.matched {
                        self.focus.set_focused_into(Some(matched), out);
                    }
                }
                _ => {}
            },
            InputEvent::KeyUp { key } => {
                let start = out.len();
                self.press.key_up_into(key, out);
                self.select_if_activated_since(start, out);
            }
            InputEvent::TimerFired(id) => self.typeahead.handle_timer_into(*id, out),
            InputEvent::WindowFocused(false) => {
                self.typeahead.reset_into(out);
                self.press.cancel_into(out);
            }
            _ => {}
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.handle_event_into(event, now, &mut effects);
        effects
    }

    fn select_if_activated_since(&mut self, start: usize, effects: &mut Vec<Effect>) {
        let end = effects.len();
        for i in start..end {
            if let Effect::Activated(id) = effects[i] {
                match self.mode {
                    SelectionMode::Single => effects.extend(self.selection.select(id)),
                    SelectionMode::Multiple => effects.extend(self.selection.toggle(id)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listbox_typeahead_moves_focus_and_timer_clears_query() {
        let mut lb = Listbox::new(
            [
                ListboxItem {
                    id: NodeId(1),
                    label: "General".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(2),
                    label: "Security".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(3),
                    label: "Storage".into(),
                    disabled: false,
                },
            ],
            SelectionMode::Single,
            TimerId(42),
        );

        let e1 = lb.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("s".into()),
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(100),
        );
        assert_eq!(lb.focused(), Some(NodeId(2)));
        assert_eq!(lb.typeahead_query(), "s");
        assert!(e1.contains(&Effect::ScheduleTimer {
            id: TimerId(42),
            delay_ms: 500
        }));

        lb.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("t".into()),
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(220),
        );
        assert_eq!(lb.focused(), Some(NodeId(3)));
        assert_eq!(lb.typeahead_query(), "st");

        lb.handle_event(&InputEvent::TimerFired(TimerId(42)), Timestamp(720));
        assert_eq!(lb.typeahead_query(), "");
    }
}
