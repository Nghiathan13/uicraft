---
name: uicraft
description: Build native Rust desktop UIs with UICraft (uicraft umbrella crate + uicraft-behaviors, uicraft-primitives, uicraft-runtime, uicraft-agent): unstyled headless primitives, exact pixel damage, Rich Text/Rope, WAI-ARIA 1.2 auto-semantics, and AI agent interop.
---

# UICraft Skill

## Crates & Invariants
- `uicraft` (umbrella facade): `use uicraft::prelude::*;` (features: `primitives`, `runtime`, `agent`, `gpu`, `software`).
- `uicraft-behaviors` (L2, **0 runtime deps**, Sans-I/O): 30 behaviors, B-Tree `Rope`, UAX #29 graphemes, `TapGesture`, `Tween`/`Spring`, `SemanticsTree`, `audit_semantics_tree()`.
- `uicraft-primitives` (L3, only `uicraft-behaviors`): 52 headless primitives (29/29 WAI-ARIA APG + Reka/Ark/React Aria + `CodeEditor`), **100% Auto-Semantics** (`.semantics_node(...)`).
- `uicraft-runtime` (L1+L4, `gpu`/`software`): `wgpu 30` + `tiny-skia` Exact Pixel Damage, Rich Text + Subpixel LCD AA + Color Emoji, `LineLayoutCache`, `ImageAtlas`, `UnstyledTree`, `PartState`, `Style::when`, `render_slot`, `StyleHotReloader` (JSON/TOML), WCAG 2.2 contrast, `TestHarness`.
- `uicraft-agent`: `snapshot`, `query`, `act` + Guardrails (`secret`, `off_limits`, `confirm`), MCP stdio, CLI.
- **Hard rules:** 0 hardcoded themes in core crates; never call `Instant::now()` in L2/L3 (pass `cx.now()`); always assert `audit_semantics_tree(&tree).is_empty()`.

## Zero-Boilerplate Wiring (`UnstyledTree`)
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
// Text inputs MUST set .text_input(true) for W3C :focus-visible
// Overlays (z_index >= 10) MUST mount every FocusTrap child (Cancel + Confirm):
if self.dlg.is_open() {
    self.tree.add_overlay(PartSpec::new(ID_DLG).z_index(20).interactive(true)
        .semantics(self.dlg.semantics_node("Confirm", r, [ID_CANCEL, ID_OK]).unwrap())
        .style(dlg_style), r);
    self.tree.add_overlay_child(ID_DLG, cancel_spec, cancel_r);
    self.tree.add_overlay_child(ID_DLG, ok_spec, ok_r);
}
self.tree.compute_layout(viewport);
// App::{hit_test, paint, semantics} delegate to self.tree.{hit_test, paint, semantics_tree}
```

## Key APIs
- **Primitives:** `Button::new(id)`, `Switch::new(id, on)`, `TextInput::single_line(id, s, PlatformProfile::WindowsLinux)`, `CodeEditor::new(id, src, PlatformProfile::WindowsLinux)`, `Dialog::new(dlg, backdrop, cancel, ok)`, `Combobox::new_multi`, `DataGrid`.
- **Custom Composable Primitives:** Use `define_primitive!` (`ComposedPrimitive`, `SlotIds`, `SlotSpec::new(...).present(cond)`) and mount with `tree.mount_primitive(parent, &prim, PartsConfig::new().with_sheet(&sheet).slot(...))`.
- **Flags (`PartStateFlags`):** `HOVER`, `PRESSED`, `FOCUSED`, `FOCUS_VISIBLE`, `OPEN`, `CHECKED`, `INDETERMINATE`, `SELECTED`, `HIGHLIGHTED`, `DISABLED`, `INVALID`, `READ_ONLY` (`|` combines).
- **Rich Text / Media / Themes:** `TextRun`, `FontFamily`, `SubpixelMode`, `paint_text_editor`, `paint_virtual_code_lines`; `ImageData::from_rgba8`/`from_alpha_mask`; `StyleHotReloader::new("a.toml"|"a.json")`; `meets_wcag`.
- **Agent / MCP / CLI:** Wrap `TestHarness` in a local newtype impl `AgentTarget`; use `snapshot`/`query`/`act`, `uicraft::agent::mcp::serve_stdio`, or `uicraft::agent::cli::dispatch_cli_args`.

## Verify
```bash
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace # hybrid AMD+NVIDIA Linux: VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json
cargo check -p uicraft-runtime --no-default-features --features software && cargo check -p uicraft-runtime --no-default-features --features gpu
```
Examples: `cargo run -p uicraft --example {hello,counter,form,code_editor}` and `cargo run -p studio`.
