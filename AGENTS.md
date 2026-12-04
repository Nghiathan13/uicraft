# AGENTS.md — UICraft Engineering Guide

> Instructions for AI coding agents working inside the **UICraft** workspace.
> For compact usage APIs when *building apps* with UICraft, see [`.agents/skills/uicraft/SKILL.md`](.agents/skills/uicraft/SKILL.md).

## Workspace Architecture & Hard Invariants

| Crate | Layer | Dependencies | Hard Invariants |
| :--- | :--- | :--- | :--- |
| `crates/uicraft` | Umbrella facade | Re-exports below + `prelude` | Single entry point (`use uicraft::prelude::*;`) |
| `crates/uicraft-behaviors` | L2 Behaviors | **0 runtime deps** | Pure Sans-I/O (`InputEvent -> State -> Vec<Effect>`), virtual clock `Timestamp`, never call `Instant::now()` |
| `crates/uicraft-primitives` | L3 Headless | Only `uicraft-behaviors` | 52 unstyled primitives, 29/29 WAI-ARIA APG, **100% Auto-Semantics** (`.semantics_node(...)`) |
| `crates/uicraft-runtime` | L1 + L4 Runtime | `uicraft-behaviors` + OS/GPU/CPU | 0 hardcoded themes; 0% `winit` types in public API; 100.00% Exact Pixel Damage on CPU & GPU |
| `crates/uicraft-agent` | AI Bridge | `uicraft-behaviors`, `serde`, `serde_json` | `snapshot`, `observe` (delta), `query`, `act` + Guardrails (`secret`, `off_limits`, `confirm`) + MCP stdio + CLI |
| `crates/uicraft-components` | L4 Styled components | `uicraft` only | Provides the canonical Geist recipes and themes used by Studio and `uicraft add` |
| `crates/uicraft-cli` | CLI & Registry | **0 runtime deps** | Embeds the recipes and themes from `uicraft-components` via `include_str!`. Requires `--force` to overwrite user files |

## Key Composition & Agent APIs
- **Custom Primitives:** Use `define_primitive!` (`ComposedPrimitive`, `SlotIds`, `SlotFlags`, `SlotSpec::new(...).present(cond)`) and mount via `UnstyledTree::mount_primitive(parent, &prim, PartsConfig::new().with_sheet(&sheet).slot(...))`.
- **OS Bridge:** Use `WindowConfig::new(...)` (supports `with_decorations(false)` + `cx.drag_window()`), `cx.event_proxy()` for background/async thread wakeup (`InputEvent::UserWakeup`), `OsClipboard`, and `InputEvent::FileDropped`.
- **Agent Observation:** Prefer `AgentObserver::observe` (MCP tool `observe`) for incremental `SnapshotDelta` diffs instead of repeated full `snapshot()` calls.

## Required Verification Gate (Run Before Every Commit)
```bash
cargo fmt --all -- --check
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json cargo test --workspace -j 4
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```
- Always assert `audit_semantics_tree(&tree).is_empty()` for any UI tree test.
- Releases use GitHub tags. The crates set `publish = false` to opt out of crates.io publishing.
