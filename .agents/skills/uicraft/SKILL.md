---
name: uicraft
description: Build native Rust desktop UIs with UICraft (uicraft umbrella crate + 33 behaviors, 57 headless primitives, define_primitive!, exact pixel damage GPU/CPU, Rich Text/Rope, WAI-ARIA 1.2 auto-semantics, and AI agent observe/MCP interop).
---

# UICraft Skill

## Pick Your Path
1. **Build an interface from UICraft's 57 shipped primitives or Geist recipes:** read [references/build-interface.md](references/build-interface.md).
2. **Compose a custom primitive from the 33 zero-dep behaviors (`define_primitive!`):** read [references/create-component.md](references/create-component.md).
3. **Always finish every UI task with:**
   - [references/agent-ready.md](references/agent-ready.md) (`AgentTarget`, `observe` deltas, Guardrails, MCP/CLI)
   - [references/testing.md](references/testing.md) (`TestHarness`, `audit_semantics_tree`, quality gate)

## Crates & Hard Invariants
- `uicraft`: umbrella entry (`use uicraft::prelude::*;`, features: `primitives`, `runtime`, `agent`, `gpu`, `software`, `clipboard`).
- `uicraft-behaviors` (L2, **0 runtime deps**, Sans-I/O): 33 behaviors, `define_primitive!`, B-Tree `Rope`, `CanvasViewport`, `UserPreferences`, `UiStorage`, `Tween`/`Spring`, `SemanticsTree`, `audit_semantics_tree()`.
- `uicraft-primitives` (L3, only `uicraft-behaviors`): 57 headless primitives (29/29 WAI-ARIA APG + `CodeEditor` + `Field`/`SegmentedControl`/`Avatar`/`Separator`/`Timeline`), **100% Auto-Semantics**.
- `uicraft-runtime` (L1+L4, 0% `winit` leak): `wgpu 30` + `tiny-skia` Exact Pixel Damage, Rich Text + Subpixel LCD AA, `UnstyledTree` (`mount_primitive` + `PartsConfig`), `StyleHotReloader`, `OsClipboard`, `EventProxy`, `FileStorage`, `TestHarness`.
- `uicraft-agent`: `snapshot`, `observe` (`AgentObserver`/`SnapshotDelta`), `query`, `act`, 4 Guardrails, MCP stdio, CLI.
- `uicraft-cli` (**0 runtime deps**): `uicraft new`, `uicraft add`, `uicraft theme`, `uicraft list`, `uicraft doctor`. The CLI embeds recipes and themes from `uicraft-components`.

## Rules for Every Path
- **Don't hand-roll what UICraft ships:** Check `references/build-interface.md` before writing custom focus/ARIA.
- **Zero hardcoded themes in core crates:** Style via `Style::new().base(...)` + `.when(PartStateFlags::*, ...)`, `StyleHotReloader`, or `uicraft add` recipes in `src/ui/`.
- **Exact names (zero compile guesses):** `Color::from_rgb8`/`from_rgba8`/`TRANSPARENT`; `BoxStyle::new().bg(...).border(w, c).radius(r).text(sz, bold, rgb)`; `UnstyledTree::new(id, label)`; `tree.paint(cx, hovered)`; `tree.semantics_tree()`; `WindowConfig::new(t, w, h)`.
- **Virtual clock only:** Never call `Instant::now()` in L2/L3; always pass `cx.now()`.
- **Text inputs:** Always set `.text_input(true)` on `PartSpec` for W3C `:focus-visible`.
- **A11y & Agent gate:** Always assert `audit_semantics_tree(&tree).is_empty()` and add at least one `TestHarness` test.

## Verify
```bash
cargo fmt --all -- --check && RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
python3 scripts/check_budget.py --check-cli-binary
```
