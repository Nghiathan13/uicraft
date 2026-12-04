//! Primitive `Listbox`: Ghép 4 behaviors từ Tầng 2:
//! `RovingFocus` (dọc) + `PressBehavior` + `SelectionModel` + `Typeahead`.
//!
//! Spec: W3C WAI-ARIA APG Listbox Pattern

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel, SemanticAction, TimerId,
    Timestamp, Typeahead, TypeaheadItem,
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
    orientation: Orientation,
    focus: RovingFocus,
    press: PressBehavior,
    selection: SelectionModel,
    typeahead: Typeahead,
}

fn build_roving_focus(items: &[TypeaheadItem], orientation: Orientation) -> RovingFocus {
    let focus_items = items
        .iter()
        .map(|item| FocusItem {
            id: item.id,
            disabled: item.disabled,
        })
        .collect();
    RovingFocus::new(
        focus_items,
        RovingFocusOptions {
            orientation,
            loop_navigation: true,
        },
    )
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

        let orientation = Orientation::Vertical;
        let first_enabled = items.iter().find(|i| !i.disabled).map(|i| i.id);

        Self {
            focus: build_roving_focus(&items, orientation),
            items,
            mode,
            orientation,
            press: PressBehavior::new(),
            selection: SelectionModel::new(mode, false).with_initial(first_enabled),
            typeahead: Typeahead::new(timer_id, 500),
        }
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        let focused = self.focus.focused();
        self.orientation = orientation;
        self.focus = build_roving_focus(&self.items, orientation);
        let _ = self.focus.set_focused(focused);
        self
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn with_allow_empty(mut self, allow_empty: bool) -> Self {
        let selected: Vec<NodeId> = self.selection.selected().to_vec();
        self.selection = SelectionModel::new(self.mode, allow_empty).with_initial(selected);
        self
    }

    pub const fn mode(&self) -> SelectionMode {
        self.mode
    }

    pub const fn is_multiselectable(&self) -> bool {
        matches!(self.mode, SelectionMode::Multiple)
    }

    pub fn items(&self) -> &[TypeaheadItem] {
        &self.items
    }

    pub fn selected_ids(&self) -> &[NodeId] {
        self.selection.selected()
    }

    pub fn selected_count(&self) -> usize {
        self.selection.selected().len()
    }

    pub fn is_disabled(&self, id: NodeId) -> bool {
        self.items.iter().any(|item| item.id == id && item.disabled)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.items.iter().any(|item| item.id == id)
    }

    pub fn focus_stop(&self) -> Option<NodeId> {
        self.focused()
            .or_else(|| self.selected().filter(|id| self.is_enabled(*id)))
            .or_else(|| self.first_enabled())
    }

    pub fn select_all(&mut self) -> Vec<Effect> {
        if self.mode != SelectionMode::Multiple {
            return Vec::new();
        }
        let enabled = self.enabled_ids();
        self.selection.select_all(&enabled)
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    /// Synchronize the option focus with the application's focus order.
    pub fn set_focused(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        let mut effects = self.focus.set_focused(id);
        if !effects.is_empty() {
            self.press.cancel_into(&mut effects);
            self.typeahead.reset_into(&mut effects);
        }
        effects
    }

    /// Select an enabled option explicitly, or clear selection when it is absent.
    pub fn set_selected(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        match id {
            Some(id) if self.is_enabled(id) => self.selection.select(id),
            Some(_) => Vec::new(),
            None => self.selection.clear(),
        }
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

    fn first_enabled(&self) -> Option<NodeId> {
        self.items.iter().find(|i| !i.disabled).map(|i| i.id)
    }

    fn enabled_ids(&self) -> Vec<NodeId> {
        self.items
            .iter()
            .filter(|i| !i.disabled)
            .map(|i| i.id)
            .collect()
    }

    fn is_navigation_key(&self, key: &Key) -> bool {
        matches!(
            (self.orientation, key),
            (Orientation::Vertical, Key::ArrowUp | Key::ArrowDown)
                | (Orientation::Horizontal, Key::ArrowLeft | Key::ArrowRight)
                | (_, Key::Home | Key::End)
        )
    }

    /// Xử lý sự kiện và ghi `Effect` vào buffer `out` tái sử dụng (0 heap alloc trên các phím điều hướng & chuột!).
    pub fn handle_event_into(&mut self, event: &InputEvent, now: Timestamp, out: &mut Vec<Effect>) {
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                if let Some(id) = target
                    && self.is_disabled(*id)
                {
                    return;
                }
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
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if (modifiers.ctrl || modifiers.meta) && !modifiers.alt {
                    if self.mode == SelectionMode::Multiple
                        && !*repeat
                        && matches!(key, Key::Character(text) if text.eq_ignore_ascii_case("a"))
                    {
                        self.typeahead.reset_into(out);
                        self.press.cancel_into(out);
                        out.extend(self.select_all());
                    }
                    return;
                }
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return;
                }

                if self.is_navigation_key(key) {
                    self.typeahead.reset_into(out);
                    self.press.cancel_into(out);
                    self.focus.handle_key_down_into(key, out);
                    if self.mode == SelectionMode::Multiple
                        && modifiers.shift
                        && let Some(next_id) = self.focus.focused()
                    {
                        let enabled = self.enabled_ids();
                        out.extend(self.selection.select_range(&enabled, next_id));
                    }
                    return;
                }

                match key {
                    Key::Tab => {
                        self.typeahead.reset_into(out);
                        if self.focus.focused().is_none() {
                            self.focus.set_focused_into(self.focus_stop(), out);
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
                        let result = self.typeahead.handle_char(
                            text,
                            now,
                            &self.items,
                            self.focus.focused(),
                        );
                        out.extend(result.effects);
                        if let Some(matched) = result.matched {
                            self.focus.set_focused_into(Some(matched), out);
                        }
                    }
                    _ => {}
                }
            }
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
            InputEvent::SemanticAction { target, action } if self.is_enabled(*target) => {
                match action {
                    SemanticAction::Focus => {
                        let before = self.focus.focused();
                        self.focus.set_focused_into(Some(*target), out);
                        if self.focus.focused() != before {
                            self.press.cancel_into(out);
                            self.typeahead.reset_into(out);
                        }
                    }
                    SemanticAction::Click => {
                        let before = self.focus.focused();
                        self.focus.set_focused_into(Some(*target), out);
                        if self.focus.focused() != before {
                            self.press.cancel_into(out);
                        }
                        self.typeahead.reset_into(out);
                        out.push(Effect::Activated(*target));
                        match self.mode {
                            SelectionMode::Single => out.extend(self.selection.select(*target)),
                            SelectionMode::Multiple => out.extend(self.selection.toggle(*target)),
                        }
                    }
                    _ => {}
                }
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
    use uicraft_behaviors::{
        Modifiers, Point, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

    fn key_event(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    fn sample_multi_listbox() -> Listbox {
        Listbox::new(
            [
                ListboxItem {
                    id: NodeId(1),
                    label: "Alpha".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(2),
                    label: "Beta".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(3),
                    label: "Gamma (disabled)".into(),
                    disabled: true,
                },
                ListboxItem {
                    id: NodeId(4),
                    label: "Delta".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(5),
                    label: "Epsilon".into(),
                    disabled: false,
                },
            ],
            SelectionMode::Multiple,
            TimerId(42),
        )
        .with_allow_empty(true)
    }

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
                modifiers: Modifiers::default(),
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
                modifiers: Modifiers::default(),
            },
            Timestamp(220),
        );
        assert_eq!(lb.focused(), Some(NodeId(3)));
        assert_eq!(lb.typeahead_query(), "st");

        lb.handle_event(&InputEvent::TimerFired(TimerId(42)), Timestamp(720));
        assert_eq!(lb.typeahead_query(), "");
    }

    #[test]
    fn shift_range_selection_skips_disabled_items() {
        let mut lb = sample_multi_listbox();
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(lb.selected_ids(), &[NodeId(1)]);
        assert_eq!(lb.focus_stop(), Some(NodeId(1)));
        lb.set_focused(Some(NodeId(1)));

        lb.handle_event(&key_event(Key::ArrowDown, shift), Timestamp(10));
        assert_eq!(lb.focused(), Some(NodeId(2)));
        assert_eq!(lb.selected_ids(), &[NodeId(1), NodeId(2)]);

        // Next ArrowDown skips disabled NodeId(3) and extends selection to NodeId(4).
        lb.handle_event(&key_event(Key::ArrowDown, shift), Timestamp(20));
        assert_eq!(lb.focused(), Some(NodeId(4)));
        assert_eq!(lb.selected_ids(), &[NodeId(1), NodeId(2), NodeId(4)]);

        // Shift+End extends through NodeId(5); Shift+ArrowUp shrinks back to NodeId(4).
        lb.handle_event(&key_event(Key::End, shift), Timestamp(30));
        assert_eq!(lb.focused(), Some(NodeId(5)));
        assert_eq!(
            lb.selected_ids(),
            &[NodeId(1), NodeId(2), NodeId(4), NodeId(5)]
        );

        lb.handle_event(&key_event(Key::ArrowUp, shift), Timestamp(40));
        assert_eq!(lb.focused(), Some(NodeId(4)));
        assert_eq!(lb.selected_ids(), &[NodeId(1), NodeId(2), NodeId(4)]);

        // Shift+Home contracts range back to anchor NodeId(1).
        lb.handle_event(&key_event(Key::Home, shift), Timestamp(50));
        assert_eq!(lb.focused(), Some(NodeId(1)));
        assert_eq!(lb.selected_ids(), &[NodeId(1)]);
    }

    #[test]
    fn ctrl_and_cmd_a_selects_all_enabled_without_typeahead_and_noop_in_single_mode() {
        let mut multi = sample_multi_listbox();
        multi.set_focused(Some(NodeId(1)));
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let meta = Modifiers {
            meta: true,
            ..Default::default()
        };

        let eff = multi.handle_event(&key_event(Key::Character("a".into()), ctrl), Timestamp(10));
        assert_eq!(
            multi.selected_ids(),
            &[NodeId(1), NodeId(2), NodeId(4), NodeId(5)]
        );
        assert_eq!(multi.selected_count(), 4);
        assert!(!multi.is_selected(NodeId(3)));
        assert_eq!(multi.typeahead_query(), "");
        assert!(eff.contains(&Effect::SelectionChanged(vec![
            NodeId(1),
            NodeId(2),
            NodeId(4),
            NodeId(5)
        ])));

        // Calling again when all enabled items are already selected is idempotent.
        assert!(
            multi
                .handle_event(&key_event(Key::Character("A".into()), meta), Timestamp(20))
                .is_empty()
        );
        assert!(multi.select_all().is_empty());

        // Single mode ignores Ctrl+A / Cmd+A and select_all().
        let mut single = Listbox::new(
            [
                ListboxItem {
                    id: NodeId(1),
                    label: "Alpha".into(),
                    disabled: false,
                },
                ListboxItem {
                    id: NodeId(2),
                    label: "Beta".into(),
                    disabled: false,
                },
            ],
            SelectionMode::Single,
            TimerId(99),
        );
        assert_eq!(single.mode(), SelectionMode::Single);
        assert!(!single.is_multiselectable());
        assert!(
            single
                .handle_event(&key_event(Key::Character("a".into()), ctrl), Timestamp(30))
                .is_empty()
        );
        assert!(single.select_all().is_empty());
        assert_eq!(single.selected_ids(), &[NodeId(1)]);
        assert_eq!(single.typeahead_query(), "");
    }

    #[test]
    fn allow_empty_toggles_off_last_selected_and_modifier_chords_are_guarded() {
        let mut lb = sample_multi_listbox();
        lb.set_focused(Some(NodeId(1)));
        assert_eq!(lb.selected_ids(), &[NodeId(1)]);

        // Toggle off last selected item when allow_empty = true.
        lb.handle_event(&key_event(Key::Space, Modifiers::default()), Timestamp(10));
        lb.handle_event(&InputEvent::KeyUp { key: Key::Space }, Timestamp(20));
        assert!(lb.selected_ids().is_empty());
        assert_eq!(lb.selected_count(), 0);
        // focus_stop falls back to focused or first enabled when nothing is selected.
        assert_eq!(lb.focus_stop(), Some(NodeId(1)));
        lb.set_focused(None);
        assert_eq!(lb.focus_stop(), Some(NodeId(1)));

        // Modifier chords on arrows, Space, and typeahead are ignored.
        lb.set_focused(Some(NodeId(2)));
        for mods in [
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
                lb.handle_event(&key_event(Key::ArrowDown, mods), Timestamp(30))
                    .is_empty()
            );
            assert!(
                lb.handle_event(&key_event(Key::Space, mods), Timestamp(40))
                    .is_empty()
            );
            assert!(
                lb.handle_event(&key_event(Key::Character("d".into()), mods), Timestamp(50))
                    .is_empty()
            );
        }
        assert_eq!(lb.focused(), Some(NodeId(2)));
        assert!(lb.selected_ids().is_empty());
        assert_eq!(lb.typeahead_query(), "");
    }

    #[test]
    fn semantic_actions_pointer_disabled_and_horizontal_orientation_work() {
        let mut lb = sample_multi_listbox().with_orientation(Orientation::Horizontal);
        assert_eq!(lb.orientation(), Orientation::Horizontal);
        assert!(lb.contains(NodeId(3)));
        assert!(!lb.contains(NodeId(999)));
        assert!(lb.is_disabled(NodeId(3)));
        assert!(!lb.is_disabled(NodeId(2)));

        // Vertical arrows ignored in Horizontal orientation; ArrowRight moves focus.
        lb.set_focused(Some(NodeId(1)));
        assert!(
            lb.handle_event(
                &key_event(Key::ArrowDown, Modifiers::default()),
                Timestamp(10)
            )
            .is_empty()
        );
        lb.handle_event(
            &key_event(Key::ArrowRight, Modifiers::default()),
            Timestamp(20),
        );
        assert_eq!(lb.focused(), Some(NodeId(2)));

        // Pointer click on disabled option does nothing and preserves existing focus/selection.
        assert!(
            lb.handle_event(
                &InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(NodeId(3)),
                },
                Timestamp(30),
            )
            .is_empty()
        );
        assert!(
            lb.handle_event(
                &InputEvent::PointerUp {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(NodeId(3)),
                },
                Timestamp(40),
            )
            .is_empty()
        );
        assert_eq!(lb.focused(), Some(NodeId(2)));
        assert_eq!(lb.selected_ids(), &[NodeId(1)]);

        // SemanticAction Focus & Click on disabled item ignored; on enabled item focuses & toggles.
        assert!(
            lb.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(3),
                    action: SemanticAction::Focus,
                },
                Timestamp(50),
            )
            .is_empty()
        );
        assert!(
            lb.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(3),
                    action: SemanticAction::Click,
                },
                Timestamp(60),
            )
            .is_empty()
        );

        let focus_eff = lb.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(4),
                action: SemanticAction::Focus,
            },
            Timestamp(70),
        );
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(4))));
        assert_eq!(lb.focused(), Some(NodeId(4)));
        assert_eq!(lb.selected_ids(), &[NodeId(1)]);

        let click_eff = lb.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(5),
                action: SemanticAction::Click,
            },
            Timestamp(80),
        );
        assert!(click_eff.contains(&Effect::SetFocus(NodeId(5))));
        assert!(click_eff.contains(&Effect::Activated(NodeId(5))));
        assert_eq!(lb.focused(), Some(NodeId(5)));
        assert_eq!(lb.selected_ids(), &[NodeId(1), NodeId(5)]);

        // WindowFocused(false) cancels press and resets typeahead.
        lb.handle_event(
            &key_event(Key::Character("a".into()), Modifiers::default()),
            Timestamp(90),
        );
        lb.handle_event(&key_event(Key::Space, Modifiers::default()), Timestamp(95));
        assert_eq!(lb.typeahead_query(), "a");
        assert!(lb.is_pressed(NodeId(1)));
        lb.handle_event(&InputEvent::WindowFocused(false), Timestamp(100));
        assert_eq!(lb.typeahead_query(), "");
        assert!(!lb.is_pressed(NodeId(1)));
    }

    #[test]
    fn container_and_option_semantics_pass_aria_audit() {
        let lb = sample_multi_listbox();
        let listbox_id = NodeId(100);
        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Root").with_children([listbox_id]));
        tree.push(lb.container_semantics(listbox_id, "Options", Rect::default()));
        for i in 0..lb.items().len() {
            tree.push(lb.option_semantics(i, Rect::default()).unwrap());
        }
        tree.focused = lb.focus_stop();
        assert!(audit_semantics_tree(&tree).is_empty());
        let container = tree.find(listbox_id).unwrap();
        assert!(container.multiselectable);
        assert_eq!(container.orientation, Some(Orientation::Vertical));
        assert_eq!(container.set_size, Some(5));
        let disabled_opt = tree.find(NodeId(3)).unwrap();
        assert!(disabled_opt.disabled);
        assert_eq!(disabled_opt.pos_in_set, Some(3));
        assert_eq!(disabled_opt.set_size, Some(5));
    }
}
