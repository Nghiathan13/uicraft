//! Kiểm thử E2E lớp ghép Primitive khai báo (`define_primitive!` + `PartsConfig` + `UnstyledTree::mount_primitive`):
//! 1. Conditional slot (`clear` ẩn khi rỗng, tự xuất hiện khi gõ chữ, biến mất sau khi bấm).
//! 2. `FocusRecovery` tự động trả focus về `input` sau khi xóa.
//! 3. `PartsConfig::with_sheet(&sheet)` tự kéo style từ TOML `StyleSheet` + `slot_render` escape hatch.
//! 4. 0 vi phạm WAI-ARIA 1.2 (`audit_semantics_tree`) ở mọi trạng thái.
//! 5. AI Agent (`uicraft-agent` `snapshot` + `act`) điều khiển trực tiếp custom primitive!

use std::cell::Cell;
use std::rc::Rc;

use taffy::prelude::{
    Dimension, FlexDirection, LengthPercentage, Size as TaffySize, Style as TaffyStyle,
};
use uicraft_agent::{ActOutcome, ActStep, AgentAction, AgentTarget, act, snapshot};
use uicraft_behaviors::{
    ComposedPrimitive, Effect, FocusRecovery, InputEvent, NodeId, PlatformProfile, Point, Rect,
    Role, SemanticAction, SemanticsTree, Size, SlotFlags, SlotIds, SlotSpec, audit_semantics_tree,
    define_primitive,
};
use uicraft_primitives::{Button, TextInput};
use uicraft_runtime::{
    App, PaintCx, PartsConfig, RuntimeCx, Scene, StyleSheet, TestHarness, UnstyledTree,
};

define_primitive! {
    struct SearchField {
        name: "search-field",
        slots: [root_id, input_id, clear_id],
        fields: {
            input: TextInput,
            clear_btn: Button,
            recovery: FocusRecovery,
        },
        new(base_id: NodeId) {
            let ids = SlotIds::new(base_id);
            let input_id = ids.slot(1);
            let clear_id = ids.slot(2);
            let mut input = TextInput::single_line(input_id, "", PlatformProfile::WindowsLinux);
            let _ = input.set_focused(true);
            Self {
                ids,
                input,
                clear_btn: Button::new(clear_id),
                recovery: FocusRecovery::new(),
            }
        },
        on_event(self, event, now) {
            let mut eff = self.input.handle_event(event, now);
            let has_text = !self.input.text().is_empty();
            if has_text {
                eff.extend(self.clear_btn.handle_event(event));
            }
            let clear_id = self.clear_id();
            if eff.iter().any(|e| matches!(e, Effect::Activated(id) if *id == clear_id)) {
                self.recovery.capture(Some(self.input_id()));
                let clear_ev = InputEvent::SemanticAction {
                    target: self.input_id(),
                    action: SemanticAction::SetText(String::new()),
                };
                eff.extend(self.input.handle_event(&clear_ev, now));
                eff.extend(self.recovery.restore());
                let _ = self.input.set_focused(true);
            }
            eff
        },
        slots_spec(self) {
            let has_text = !self.input.text().is_empty();
            vec![
                SlotSpec::container("root", self.root_id(), Role::Group, "Search field"),
                SlotSpec::new("input", self.input_id(), Role::SearchBox, "Search query")
                    .parent("root")
                    .interactive(true)
                    .text_input(true)
                    .text(self.input.text().to_string())
                    .semantics(self.input.semantics_node("Search query", Rect::default())),
                SlotSpec::new("clear", self.clear_id(), Role::Button, "Clear search")
                    .parent("root")
                    .present(has_text)
                    .interactive(true)
                    .state_flag(SlotFlags::PRESSED, self.clear_btn.is_pressed())
                    .text("Clear")
                    .semantics(self.clear_btn.semantics_node("Clear search", Rect::default())),
            ]
        }
    }
}

struct ComposedTestApp {
    tree: UnstyledTree,
    search: SearchField,
    sheet: StyleSheet,
    focused: Option<NodeId>,
    custom_clear_paints: Rc<Cell<usize>>,
}

impl ComposedTestApp {
    fn new() -> Self {
        let toml = r##"
name = "Composable Test Sheet"

[tokens]
surface = "#111114"
border = "#27272a"
fg = "#fafafa"

[parts."search-field.root".base]
bg = "$surface"
border_width = 1
border_color = "$border"
radius = 8

[parts.input.base]
bg = "#18181b"
border_width = 1
border_color = "$border"
radius = 6
text_color = "$fg"
font_size = 14
"##;
        let sheet = StyleSheet::from_toml(toml).expect("valid toml sheet");
        let search = SearchField::new(NodeId(500));
        let focused = Some(search.input_id());
        Self {
            tree: UnstyledTree::new(NodeId(0), "Composable Window"),
            search,
            sheet,
            focused,
            custom_clear_paints: Rc::new(Cell::new(0)),
        }
    }
}

impl App for ComposedTestApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        let vis = self.tree.on_input_event(&event);
        let eff = self.search.handle_event(&event, cx.now());
        for e in &eff {
            match *e {
                Effect::SetFocus(id) => {
                    self.focused = Some(id);
                    let _ = self.search.input.set_focused(id == self.search.input_id());
                }
                Effect::ClearFocus => {
                    self.focused = None;
                    let _ = self.search.input.set_focused(false);
                }
                _ => {}
            }
        }
        cx.apply_effects(&vis);
        cx.apply_effects(&eff);
    }

    fn layout(&mut self, viewport: Size) {
        let root_layout = TaffyStyle {
            flex_direction: FlexDirection::Column,
            padding: taffy::Rect::length(16.0),
            size: TaffySize {
                width: Dimension::length(viewport.width as f32),
                height: Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root_layout, self.focused);

        let paints = self.custom_clear_paints.clone();
        let parts = PartsConfig::new()
            .with_sheet(&self.sheet)
            .slot_layout(
                "root",
                TaffyStyle {
                    flex_direction: FlexDirection::Row,
                    gap: TaffySize {
                        width: LengthPercentage::length(8.0),
                        height: LengthPercentage::length(8.0),
                    },
                    padding: taffy::Rect::length(8.0),
                    size: TaffySize {
                        width: Dimension::length(400.0),
                        height: Dimension::length(52.0),
                    },
                    ..Default::default()
                },
            )
            .slot_layout(
                "input",
                TaffyStyle {
                    size: TaffySize {
                        width: Dimension::length(280.0),
                        height: Dimension::length(36.0),
                    },
                    ..Default::default()
                },
            )
            .slot_render(
                "clear",
                TaffyStyle {
                    size: TaffySize {
                        width: Dimension::length(64.0),
                        height: Dimension::length(36.0),
                    },
                    ..Default::default()
                },
                move |_cx, _rect, _state| {
                    paints.set(paints.get() + 1);
                },
            );

        self.tree.mount_primitive(None, &self.search, parts);
        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        self.tree.paint(cx, None);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

struct AgentWrapper(TestHarness<ComposedTestApp>);

impl AgentTarget for AgentWrapper {
    fn semantics(&self) -> Option<SemanticsTree> {
        self.0.semantics()
    }

    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        self.0.semantic_action(target, action);
    }
}

#[test]
fn composed_search_field_conditional_slot_focus_recovery_stylesheet_and_agent_e2e() {
    let viewport = Size {
        width: 520.0,
        height: 160.0,
    };
    let mut harness = TestHarness::new(ComposedTestApp::new(), viewport);

    let input_id = harness.app().search.input_id();
    let clear_id = harness.app().search.clear_id();

    // 1. Initially empty -> `clear` slot is NOT mounted (`present == false`), 0 ARIA violations.
    let sem_empty = harness.semantics().expect("semantics");
    assert!(audit_semantics_tree(&sem_empty).is_empty());
    assert!(sem_empty.find(input_id).is_some());
    assert!(sem_empty.find(clear_id).is_none());

    // 2. Type text -> `clear` slot mounts automatically and paints via `slot_render` escape hatch.
    harness.type_text("uicraft");
    assert_eq!(harness.app().search.input.text(), "uicraft");
    let sem_filled = harness.semantics().expect("semantics");
    assert!(audit_semantics_tree(&sem_filled).is_empty());
    assert!(sem_filled.find(clear_id).is_some());

    let mut scene = Scene::new();
    {
        let mut paint_cx = PaintCx::new(viewport, &mut scene);
        harness.app_mut().paint(&mut paint_cx);
    }
    assert_eq!(harness.app().custom_clear_paints.get(), 1);
    // Scoped `search-field.root` and fallback `input` styles from TOML emitted draw commands.
    assert!(scene.commands().len() >= 2);

    // 3. Click `clear` -> text clears, `clear` slot unmounts, FocusRecovery restores focus to `input`!
    harness.click_node(clear_id);
    assert_eq!(harness.app().search.input.text(), "");
    assert_eq!(harness.app().focused, Some(input_id));
    let sem_cleared = harness.semantics().expect("semantics");
    assert!(audit_semantics_tree(&sem_cleared).is_empty());
    assert!(sem_cleared.find(clear_id).is_none());

    // 4. AI Agent drives the exact same custom composed primitive via `snapshot` + `act`.
    let mut agent_app = AgentWrapper(harness);
    let snap1 = snapshot(&agent_app).expect("snap1");
    let input_ref = snap1
        .components
        .iter()
        .find(|c| c.label == "Search query")
        .expect("input component")
        .ref_id
        .clone();
    assert!(!snap1.components.iter().any(|c| c.label == "Clear search"));

    let outcome = act(
        &mut agent_app,
        ActStep {
            ref_id: input_ref,
            action: AgentAction::SetText {
                text: "agent query".into(),
            },
            confirmed: false,
        },
    );
    let snap2 = match outcome {
        Ok(ActOutcome::Applied { snapshot, .. }) => snapshot,
        other => panic!("expected Applied, got {other:?}"),
    };
    let clear_ref = snap2
        .components
        .iter()
        .find(|c| c.label == "Clear search")
        .expect("clear button mounted after agent typed")
        .ref_id
        .clone();

    let outcome2 = act(
        &mut agent_app,
        ActStep {
            ref_id: clear_ref,
            action: AgentAction::Click,
            confirmed: false,
        },
    );
    let snap3 = match outcome2 {
        Ok(ActOutcome::Applied { snapshot, .. }) => snapshot,
        other => panic!("expected Applied, got {other:?}"),
    };
    assert!(!snap3.components.iter().any(|c| c.label == "Clear search"));
    assert_eq!(agent_app.0.app().focused, Some(input_id));
}
