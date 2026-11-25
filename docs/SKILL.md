---
name: uicraft
description: Build native Rust desktop UIs with UICraft (uicraft umbrella crate + uicraft-behaviors, uicraft-primitives, uicraft-runtime, uicraft-agent, uicraft-cli): unstyled headless primitives, define_primitive!, exact pixel damage, Rich Text/Rope, WAI-ARIA 1.2 auto-semantics, and AI agent observe/MCP interop.
---

# UICraft Skill

## Crates & Invariants
- `uicraft` (umbrella facade): `use uicraft::prelude::*;` (features: `primitives`, `runtime`, `agent`, `gpu`, `software`, `clipboard`).
- `uicraft-behaviors` (L2, **0 runtime deps**, Sans-I/O): 30 behaviors, `define_primitive!` (`ComposedPrimitive`, `SlotIds`, `SlotSpec`), B-Tree `Rope`, UAX #29 graphemes, `TapGesture`, `Tween`/`Spring`, `SemanticsTree`, `audit_semantics_tree()`.
- `uicraft-primitives` (L3, only `uicraft-behaviors`): 52 headless primitives (29/29 WAI-ARIA APG + Reka/Ark/React Aria + `CodeEditor`), **100% Auto-Semantics** (`.semantics_node(...)`).
- `uicraft-runtime` (L1+L4, 0% `winit` leak): `wgpu 30` + `tiny-skia` Exact Pixel Damage, Rich Text + Subpixel LCD AA + Color Emoji, `LineLayoutCache`, `ImageAtlas`, `UnstyledTree` (`mount_primitive` + `PartsConfig`), `Style::when`, `StyleHotReloader` (JSON/TOML), `OsClipboard`, `EventProxy`, `TestHarness`.
- `uicraft-agent`: `snapshot`, `observe` (`AgentObserver` / `SnapshotDelta`), `query`, `act` + Guardrails (`secret`, `off_limits`, `confirm`), MCP stdio (`McpSession`), CLI.
- `uicraft-cli` (**0 runtime deps**): `uicraft new`, `uicraft add`, `uicraft theme`, `uicraft list`, `uicraft doctor` (copies Geist recipes from `registry/`).
- **Hard rules:** 0 hardcoded themes in core crates; never call `Instant::now()` in L2/L3 (pass `cx.now()`); always assert `audit_semantics_tree(&tree).is_empty()`.

## Zero-Boilerplate Wiring (`UnstyledTree` & `define_primitive!`)
```rust
use uicraft::prelude::*;
// on_event(event, cx)
cx.apply_effects(&self.tree.on_input_event(&event)); // FocusVisible
let eff = if self.dlg.is_open() {
    self.dlg.handle_event(&event) // Cancel/Confirm + SemanticAction
} else {
    [self.btn.handle_event(&event), self.input.handle_event(&event, cx.now())].concat()
};
// Handle SetFocus/ClearFocus/Activated, then cx.apply_effects(&eff);

// layout(viewport)
self.tree.begin_frame(root_style, self.focused);
self.tree.add_part(None, PartSpec::new(ID_BTN).layout(s).interactive(true)
    .state(PartState::new().with_flag(PartStateFlags::PRESSED, self.btn.is_pressed()))
    .text("Save").semantics(self.btn.semantics_node("Save", Rect::default()))
    .style(style)); // or .render_slot(|cx, rect, state| ...)
// Mount custom `define_primitive!` components in 1 call:
self.tree.mount_primitive(None, &self.search, PartsConfig::new().with_sheet(&sheet).slot_layout("root", row));
// Text inputs MUST set .text_input(true) for W3C :focus-visible
self.tree.compute_layout(viewport);
// App::{hit_test, paint, semantics} delegate to self.tree.{hit_test, paint, semantics_tree}
```

## Key APIs
- **Primitives:** `Button::new(id)`, `Switch::new(id, on)`, `TextInput::single_line(id, s, PlatformProfile::WindowsLinux)`, `CodeEditor::new(id, src, PlatformProfile::WindowsLinux, vp, lh)`, `Dialog::new(dlg, backdrop, cancel, ok)`, `Combobox::new_multi`, `DataGrid`.
- **Flags (`PartStateFlags` / `SlotFlags`):** `HOVER`, `PRESSED`, `FOCUSED`, `FOCUS_VISIBLE`, `OPEN`, `CHECKED`, `INDETERMINATE`, `SELECTED`, `HIGHLIGHTED`, `DISABLED`, `INVALID`, `READ_ONLY`.
- **OS & Themes:** `WindowConfig::new(t, w, h).with_decorations(false)`; `cx.drag_window()`, `cx.event_proxy()` (`InputEvent::UserWakeup`); `StyleHotReloader::new("styles/theme.toml")`; `meets_wcag`.
- **Agent / MCP / CLI:** Impl `AgentTarget`; use `snapshot`, `AgentObserver::observe` (delta), `query`, `act`, `uicraft::agent::mcp::serve_stdio`, or `dispatch_cli_args_with_observer`.

## Verify
```bash
cargo fmt --all -- --check && RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace # hybrid AMD+NVIDIA Linux: VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```
Examples: `cargo run -p uicraft --example {hello,counter,form,code_editor,search_field}` and `cargo run -p studio`.
