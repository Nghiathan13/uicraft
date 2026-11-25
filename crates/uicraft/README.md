# `uicraft`

Umbrella facade crate for **UICraft** — an unstyled headless, AI-native, GPU/CPU exact-damage UI framework for native Rust desktop applications.

## Feature Flags

| Feature | Default | Description |
| :--- | :---: | :--- |
| `primitives` | Yes | Re-exports `uicraft-primitives` (52 unstyled headless WAI-ARIA APG primitives + `CodeEditor`) |
| `runtime` | Yes | Re-exports `uicraft-runtime` (dual GPU/CPU renderer, `UnstyledTree`, Rich Text, Hot-Reload, `TestHarness`) |
| `agent` | Yes | Re-exports `uicraft-agent` (`snapshot`, `query`, `act`, Guardrails, MCP stdio, CLI) |
| `gpu` | Yes | Enables `wgpu` 1-draw-call SDF GPU backend on `uicraft-runtime` |
| `software` | Yes | Enables `tiny-skia + softbuffer` CPU fallback backend on `uicraft-runtime` |

`uicraft-behaviors` (0 runtime dependencies, Sans-I/O) is always included.

## Examples

```bash
cargo run -p uicraft --example hello
cargo run -p uicraft --example counter
cargo run -p uicraft --example form
cargo run -p uicraft --example code_editor
```
