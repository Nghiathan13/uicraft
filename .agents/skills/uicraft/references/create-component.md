# Creating Custom Primitives (`define_primitive!` + `mount_primitive`)

Use this guide ONLY when UICraft's 58 built-in primitives do not cover a custom interaction (e.g. a search field with conditional clear + focus recovery, a node-canvas inspector, or a custom media scrubber).

## 1. Define a Headless Composable Primitive (0 Renderer Deps)

```rust
use uicraft::prelude::*;

define_primitive! {
    pub struct SearchField {
        name: "search-field",
        slots: [root_id, input_id, clear_id],
        fields: {
            input: TextInput,
            clear_btn: Button,
            recovery: FocusRecovery,
        },
        new(base_id: NodeId, platform: PlatformProfile) {
            let ids = SlotIds::new(base_id);
            Self {
                ids,
                input: TextInput::single_line(ids.slot(1), "", platform),
                clear_btn: Button::new(ids.slot(2)),
                recovery: FocusRecovery::new(),
            }
        },
        on_event(self, event, now) {
            let mut eff = self.input.handle_event(event, now);
            if !self.input.text().is_empty() {
                eff.extend(self.clear_btn.handle_event(event));
            }
            if eff.iter().any(|e| matches!(e, Effect::Activated(id) if *id == self.clear_id())) {
                self.recovery.capture(Some(self.input_id()));
                let clear = InputEvent::SemanticAction {
                    target: self.input_id(),
                    action: SemanticAction::SetText(String::new()),
                };
                eff.extend(self.input.handle_event(&clear, now));
                eff.extend(self.recovery.restore());
            }
            eff
        },
        slots_spec(self) {
            let has_text = !self.input.text().is_empty();
            vec![
                SlotSpec::container("root", self.root_id(), Role::Group, "Search field"),
                SlotSpec::new("input", self.input_id(), Role::SearchBox, "Search")
                    .parent("root")
                    .interactive(true)
                    .text_input(true)
                    .text(self.input.text().to_string())
                    .semantics(self.input.semantics_node("Search", Rect::default())),
                SlotSpec::new("clear", self.clear_id(), Role::Button, "Clear")
                    .parent("root")
                    .present(has_text) // Automatically unmounted when false!
                    .interactive(true)
                    .state_flag(SlotFlags::PRESSED, self.clear_btn.is_pressed())
                    .text("×")
                    .semantics(self.clear_btn.semantics_node("Clear", Rect::default())),
            ]
        }
    }
}
```

## 2. Mount in 1 Call (`UnstyledTree::mount_primitive`)

```rust
let parts = PartsConfig::new()
    .with_sheet(&sheet)                      // Auto-binds `[parts."search-field.<slot>"]` or `[parts.<slot>]`
    .slot_layout("root", row_taffy_style)    // Layout-only (style comes from `sheet`)
    .slot("input", input_layout, input_style)// Explicit layout + `Style`
    .slot_render("clear", btn_layout, |cx, rect, state| {
        // Optional full Escape Hatch custom painter
    });

self.tree.mount_primitive(None, &self.search, parts);
```

## 3. Available 35 Zero-Dependency Behaviors (`uicraft::behaviors::*`)
Compose from these instead of writing interaction logic from scratch (see `docs/specs-and-references.md` for every module's authoritative spec):
- **Composition:** `define_primitive!`, `ComposedPrimitive`, `SlotIds`, `SlotFlags`, `SlotSpec`
- **Focus & Modality:** `RovingFocus`, `FocusTrap`, `FocusVisible`, `FocusRecovery`, `GridFocus`
- **Pointer & Direct Manipulation:** `PressBehavior`, `TapGesture`, `DragBehavior` (`.with_threshold(px)` + `Escape` cancel), `ReorderBehavior`, `CrossContainerDnd`, `ResizableBehavior`, `CanvasViewport` (2D pan/zoom), `SafePolygon`, `HoverIntent` / `SkipDelayGroup`
- **State & Collections:** `ToggleBehavior` / `CheckedState`, `Disclosure`, `SelectionModel`, `LayerStack`, `PaginationModel`, `TreeCollection`, `ScrollModel` + `virtual_visible_range`, `VariableHeightVirtualizer` (Fenwick $O(\log N)$), `Typeahead`, `FormField`, `NumberSpin`, `Color2D` / `HsvColor` (HSV/RGB/HEX/HSL), `History`
- **Text & Large Documents:** `TextBuffer` (UAX #29 graphemes), `Rope` (B-Tree $O(\log N)$ for 100k+ lines), `ShortcutRegistry`
- **Motion, Geometry & Persistence:** `Tween` (`new_with_prefs`/`retarget_with_prefs`), `Spring` (`set_reduced_motion`/`apply_preferences`), `compute_popup_position` (`PopupOptions::arrow_padding` + `PopupPosition::arrow_offset`), `UserPreferences` (`effective_duration_ms`), `UiStorage` / `MemoryStorage` (+ `FileStorage` in `uicraft-runtime`)
- **Semantics:** `SemanticsTree`, `SemanticsNode`, `audit_semantics_tree`
