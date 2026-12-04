//! Shared text-control wiring for applications built with `UnstyledTree`.

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PlatformProfile, PointerButton, SemanticAction, Timestamp,
    text_selection::TextSelection,
};
use uicraft_primitives::TextInput;
use uicraft_runtime::{TextEditPaintStyle, TextPart, TextPartEditor, TextStyle, UnstyledTree};

/// Build text visuals from the primitive's current editing state.
pub fn editor_text_part(
    input: &TextInput,
    placeholder: &str,
    placeholder_style: TextStyle,
    style: TextEditPaintStyle,
) -> TextPart {
    TextPart::editor(
        input.text().to_owned(),
        style,
        input.selection_range(),
        TextPartEditor {
            cursor: input.cursor(),
            preedit: input.preedit().map(str::to_owned),
            focused: input.is_focused(),
            caret_visible: input.is_caret_visible(),
            multiline: input.is_multiline(),
            placeholder: placeholder.to_owned(),
            placeholder_style,
            scroll_offset: input.scroll_offset(),
        },
    )
}

/// Route pointer events through the same text geometry used to paint the control.
pub fn handle_text_input(
    input: &mut TextInput,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    match event {
        InputEvent::PointerDown {
            position,
            target: Some(id),
            button: PointerButton::Primary,
        } if *id == input.id() => {
            if let Some(index) = tree.text_index_at(*id, *position) {
                return input.pointer_down_at_index(index, *position, false, now);
            }
        }
        InputEvent::PointerMoved { position, .. } if input.is_dragging() => {
            if let Some(index) = tree.text_index_at(input.id(), *position) {
                return input.pointer_move_to_index(index);
            }
        }
        InputEvent::SemanticAction {
            target,
            action: SemanticAction::Focus,
        } if *target == input.id() => return input.set_focused(true),
        _ => {}
    }
    input.handle_event(event, now)
}

struct ActiveText {
    input: TextInput,
    scope: NodeId,
    drag_anchor: (usize, usize),
    across_parts: Option<TextSelection>,
}

impl ActiveText {
    fn matches(&self, tree: &UnstyledTree) -> bool {
        tree.text_selection_scope_of(self.input.id()) == Some(self.scope)
            && tree.selectable_text(self.input.id()) == Some(self.input.text())
    }
}

/// Manages read-only text selection, including drags across parts in the same scope.
pub struct SelectableText {
    active: Option<ActiveText>,
    platform: PlatformProfile,
    painted: Vec<(NodeId, (usize, usize))>,
}

impl SelectableText {
    pub fn new(platform: PlatformProfile) -> Self {
        Self {
            active: None,
            platform,
            painted: Vec::new(),
        }
    }

    /// Clear the previous selection when another control gets focus.
    pub fn sync_focus(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if self
            .active
            .as_ref()
            .is_some_and(|active| Some(active.input.id()) != target)
            && let Some(mut active) = self.active.take()
        {
            let mut effects = active.input.pointer_up();
            effects.push(Effect::RequestRedraw);
            return effects;
        }
        Vec::new()
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        tree: &UnstyledTree,
        now: Timestamp,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self
            .active
            .as_ref()
            .is_some_and(|active| !active.matches(tree))
        {
            effects.extend(self.sync_focus(None));
            effects.push(Effect::ClearFocus);
        }

        if let InputEvent::PointerDown {
            position,
            target,
            button: PointerButton::Primary,
        } = event
        {
            let lost_focus = self.sync_focus(*target);
            if !lost_focus.is_empty() {
                effects.push(Effect::ClearFocus);
                effects.extend(lost_focus);
            }
            if self.active.is_none()
                && let Some(id) = target
                && let Some(scope) = tree.text_selection_scope_of(*id)
                && let Some(text) = tree.selectable_text(*id)
            {
                self.active = Some(ActiveText {
                    input: TextInput::multiline(*id, text, self.platform).with_readonly(true),
                    scope,
                    drag_anchor: (0, 0),
                    across_parts: None,
                });
            }
            if let Some(active) = self.active.as_mut()
                && let Some(index) = tree.text_index_at(active.input.id(), *position)
            {
                if active.across_parts.take().is_some() {
                    effects.push(Effect::RequestRedraw);
                }
                effects.extend(
                    active
                        .input
                        .pointer_down_at_index(index, *position, false, now),
                );
                let cursor = active.input.cursor();
                active.drag_anchor = active.input.selection_range().unwrap_or((cursor, cursor));
            }
            return effects;
        }

        if matches!(event, InputEvent::WindowFocused(false)) {
            effects.extend(self.sync_focus(None));
            return effects;
        }
        let Some(active) = self.active.as_mut() else {
            return effects;
        };
        if let InputEvent::PointerMoved { position, .. }
        | InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
            ..
        } = event
            && active.input.is_dragging()
        {
            if let Some((id, index)) = tree.text_selection_hit(active.scope, *position) {
                if id == active.input.id() {
                    if active.across_parts.take().is_some() {
                        effects.push(Effect::RequestRedraw);
                    }
                    effects.extend(active.input.pointer_move_to_index(index));
                } else {
                    let next = TextSelection::new(active.input.id(), active.drag_anchor, id, index);
                    if active.across_parts != Some(next) {
                        active.across_parts = Some(next);
                        effects.push(Effect::RequestRedraw);
                    }
                }
            }
            if matches!(event, InputEvent::PointerMoved { .. }) {
                return effects;
            }
        }
        if let InputEvent::KeyDown { key, modifiers, .. } = event {
            let primary = match self.platform {
                PlatformProfile::MacOs => modifiers.meta,
                PlatformProfile::WindowsLinux => modifiers.ctrl,
            };
            if primary && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("a")) {
                let mut parts = tree.selectable_text_parts(active.scope);
                if let Some((first, text, _)) = parts.next() {
                    let (last, end) = parts
                        .last()
                        .map_or((first, text.len()), |(id, text, _)| (id, text.len()));
                    active.across_parts = Some(TextSelection::new(first, (0, 0), last, end));
                    effects.push(Effect::RequestRedraw);
                    return effects;
                }
            }
            if let Some(selection) = active.across_parts
                && primary
                && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("c"))
            {
                effects.extend(selection.copy(tree.selectable_text_parts(active.scope)));
                return effects;
            }
            // Keep the existing per-part keyboard selection shortcuts.
            if active.across_parts.is_some()
                && matches!(
                    key,
                    Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::Home
                        | Key::End
                        | Key::PageUp
                        | Key::PageDown
                )
            {
                active.across_parts = None;
                effects.push(Effect::RequestRedraw);
            }
        }
        effects.extend(active.input.handle_event(event, now));
        effects
    }

    /// Route selection for a document without taking keyboard focus from its controls.
    /// The boolean indicates that the selection owns this event.
    pub fn handle_static_event(
        &mut self,
        event: &InputEvent,
        tree: &UnstyledTree,
        now: Timestamp,
    ) -> (bool, Vec<Effect>) {
        let clear = matches!(
            event,
            InputEvent::KeyDown {
                key: Key::Tab | Key::Escape,
                ..
            } | InputEvent::WindowFocused(false)
                | InputEvent::SemanticAction {
                    action: SemanticAction::Focus,
                    ..
                }
        );
        let was_dragging = self
            .active
            .as_ref()
            .is_some_and(|active| active.input.is_dragging());
        let mut effects = if clear {
            self.sync_focus(None)
        } else {
            self.handle_event(event, tree, now)
        };
        effects.retain(|effect| !matches!(effect, Effect::SetFocus(_) | Effect::ClearFocus));
        let owned = effects
            .iter()
            .any(|effect| matches!(effect, Effect::CapturePointer(_)))
            || was_dragging
                && matches!(
                    event,
                    InputEvent::PointerMoved { .. }
                        | InputEvent::PointerUp {
                            button: PointerButton::Primary,
                            ..
                        }
                )
            || !clear
                && !effects.is_empty()
                && matches!(event, InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. });
        (owned, effects)
    }

    /// Project the selection into the current parts before preparing text layout.
    pub fn update_parts(&mut self, tree: &mut UnstyledTree) {
        for (id, _) in self.painted.drain(..) {
            tree.set_text_selection(id, None);
        }
        let Some(active) = self.active.as_ref().filter(|active| active.matches(tree)) else {
            return;
        };
        if let Some(selection) = active.across_parts {
            self.painted.extend(
                selection
                    .parts(tree.selectable_text_parts(active.scope))
                    .filter(|part| !part.range.is_empty())
                    .map(|part| (part.id, (part.range.start, part.range.end))),
            );
        } else if let Some(range) = active.input.selection_range() {
            self.painted.push((active.input.id(), range));
        }
        for &(id, range) in &self.painted {
            tree.set_text_selection(id, Some(range));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;

    #[test]
    fn captured_drag_uses_the_hit_part_and_respects_nested_selection_scopes() {
        let viewport = Size {
            width: 200.0,
            height: 120.0,
        };
        let mut tree = UnstyledTree::default();
        let scope = NodeId(1);
        let separate = NodeId(2);
        let first = NodeId(3);
        let second = NodeId(4);
        let other = NodeId(5);
        tree.begin_frame(Default::default(), None);
        tree.with_text_selection_scope(scope, |tree| {
            let size = Rect {
                width: 100.0,
                height: 24.0,
                ..Rect::default()
            };
            let label = |id, text| {
                PartSpec::new(id).text_part(TextPart::selectable(
                    text,
                    TextStyle::default(),
                    TextAlign::Left,
                    Color::from_rgb8(170, 190, 255),
                ))
            };
            tree.add_overlay(label(first, "First"), size);
            tree.add_overlay(label(second, "Second"), Rect { y: 32.0, ..size });
            tree.add_overlay(
                PartSpec::new(separate).text_selection_scope(),
                Rect { y: 64.0, ..size },
            );
            tree.add_overlay_child(separate, label(other, "Outside"), Rect { y: 64.0, ..size });
        });
        tree.compute_layout(viewport);
        tree.prepare_text_parts(&mut TextEngine::new(), 1.0);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
        assert_eq!(tree.text_selection_scope_of(other), Some(separate));
        let mut text = SelectableText::new(PlatformProfile::WindowsLinux);
        let event = |position| InputEvent::PointerMoved {
            position,
            target: Some(first),
        };
        let now = Timestamp(0);
        let effects = text.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 0.0, y: 8.0 },
                button: PointerButton::Primary,
                target: Some(first),
            },
            &tree,
            now,
        );
        assert!(effects.contains(&Effect::CapturePointer(first)));
        let end = Point { x: 90.0, y: 40.0 };
        let outside = Point { x: 90.0, y: 72.0 };
        text.handle_event(&event(end), &tree, now);
        text.handle_event(&event(outside), &tree, now);
        let effects = text.handle_event(
            &InputEvent::PointerUp {
                position: outside,
                button: PointerButton::Primary,
                target: Some(first),
            },
            &tree,
            now,
        );
        assert!(effects.contains(&Effect::ReleasePointer(first)));
        let effects = text.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("c".into()),
                modifiers: Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
                repeat: false,
            },
            &tree,
            now,
        );
        assert!(effects.contains(&Effect::CopyToClipboard("First\nSecond".into())));
        text.update_parts(&mut tree);
        assert_eq!(text.painted, [(first, (0, 5)), (second, (0, 6))]);
    }

    #[test]
    fn editor_parts_paint_and_copy_pointer_selection() {
        let id = NodeId(1);
        let viewport = Size {
            width: 220.0,
            height: 70.0,
        };
        let selection_color = Color::from_rgba8(15, 40, 85, 120);
        let caret_color = Color::from_rgb8(230, 230, 235);
        let style = TextStyle::new(14.0, (230, 230, 235)).line_height(1.4);
        let mut engine = TextEngine::new();
        for multiline in [false, true] {
            let text = if multiline {
                "Xin chào\nViệt Nam"
            } else {
                "Xin chào Việt Nam"
            };
            let mut input = if multiline {
                TextInput::multiline(id, text, PlatformProfile::WindowsLinux)
            } else {
                TextInput::single_line(id, text, PlatformProfile::WindowsLinux)
            };
            let mut tree = UnstyledTree::default();
            let prepare = |tree: &mut UnstyledTree, input: &TextInput, engine: &mut TextEngine| {
                tree.begin_frame(taffy::Style::default(), Some(id));
                tree.add_part(
                    None,
                    PartSpec::new(id)
                        .layout(taffy::Style {
                            size: taffy::Size {
                                width: taffy::Dimension::length(viewport.width as f32),
                                height: taffy::Dimension::length(viewport.height as f32),
                            },
                            ..Default::default()
                        })
                        .interactive(true)
                        .text_input(true)
                        .semantics(input.semantics_node("Sample input", Rect::default()))
                        .text_part(editor_text_part(
                            input,
                            "",
                            style,
                            TextEditPaintStyle::new(style, selection_color, caret_color),
                        )),
                );
                tree.compute_layout(viewport);
                tree.prepare_text_parts(engine, 1.25);
            };
            prepare(&mut tree, &input, &mut engine);
            let row_y = if multiline { 5.0 } else { 35.0 };
            let effects = handle_text_input(
                &mut input,
                &tree,
                &InputEvent::PointerDown {
                    position: Point { x: 0.0, y: row_y },
                    target: Some(id),
                    button: PointerButton::Primary,
                },
                Timestamp(10),
            );
            assert!(effects.contains(&Effect::CapturePointer(id)));
            handle_text_input(
                &mut input,
                &tree,
                &InputEvent::PointerMoved {
                    position: Point {
                        x: 240.0,
                        y: if multiline { 60.0 } else { row_y },
                    },
                    target: Some(id),
                },
                Timestamp(11),
            );
            assert_eq!(input.selected_text(), text);
            let copy = handle_text_input(
                &mut input,
                &tree,
                &InputEvent::KeyDown {
                    key: Key::Character("c".into()),
                    modifiers: Modifiers {
                        ctrl: true,
                        ..Modifiers::default()
                    },
                    repeat: false,
                },
                Timestamp(12),
            );
            assert!(copy.contains(&Effect::CopyToClipboard(text.to_owned())));

            prepare(&mut tree, &input, &mut engine);
            let mut scene = Scene::default();
            tree.paint(&mut PaintCx::new(viewport, &mut scene), Some(id));
            for expected in [selection_color, caret_color] {
                assert!(scene.commands().iter().any(|command| {
                    matches!(command, DrawCmd::FillRoundedRect { color, .. } if *color == expected)
                }));
            }
            assert!(tree.text_ime_rect(id).is_some());
            let semantics = tree.semantics_tree();
            assert!(
                audit_semantics_tree(&semantics).is_empty(),
                "{:?}",
                semantics.audit()
            );
        }
    }
}
