# Contributing to UICraft

Thank you for your interest in contributing to **UICraft**! Every contribution—bug reports, accessibility fixes, new behaviors/primitives, performance benchmarks, and documentation improvements—helps make native Rust desktop UI stronger.

## Architecture & Non-Negotiable Invariants

Before opening a PR, please keep these architectural boundaries intact (enforced automatically in CI via [`size-budget.json`](size-budget.json)):

1. **`crates/uicraft-behaviors` (Layer 2):** MUST keep **0 runtime dependencies**, pure Sans-I/O (`InputEvent → State → Vec<Effect>`), and virtual clock (`Timestamp`) with zero `Instant::now()` calls.
2. **`crates/uicraft-primitives` (Layer 3):** MUST depend **only** on `uicraft-behaviors`. Every primitive must emit WAI-ARIA 1.2 Auto-Semantics that pass `audit_semantics_tree(&tree).is_empty()`.
3. **`crates/uicraft-runtime` (Layer 1 + 4):** Zero hardcoded colors or themes in core crates; **0% `winit` types** in the public API; preserve 100.00% Exact Pixel Damage on both GPU (`wgpu`) and CPU (`tiny-skia`).
4. **`crates/uicraft-agent`:** Keep `snapshot`, `observe`, `query`, `act`, and all 4 Guardrails (`secret`, `off_limits`, `disabled`/`read_only`, `confirm`) tested and token-efficient.
5. `crates/uicraft-cli` has **0 runtime dependencies**. The styled Geist recipes in `crates/uicraft-components` must compile cleanly under `RUSTFLAGS="-D warnings"`.

## Local Development Setup

- **Rust toolchain:** Stable Rust (`>= 1.88`, Edition 2024) with `rustfmt` and `clippy` (see [`rust-toolchain.toml`](rust-toolchain.toml)).
- **Linux system packages:** `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libfontconfig1-dev`, `pkg-config`.

## Running the Quality Gate

Run all checks locally before pushing:

```bash
# Format & Clippy (strict)
cargo fmt --all -- --check
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings

# Tests (add VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json on hybrid AMD+NVIDIA Linux)
cargo test --workspace

# Feature matrix
cargo check -p uicraft --no-default-features
cargo check -p uicraft-runtime --no-default-features --features software
cargo check -p uicraft-runtime --no-default-features --features gpu

# Docs & Architectural Budgets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
python3 scripts/check_budget.py --check-cli-binary
```

## Adding a New Behavior, Primitive, or Registry Recipe

- **New Behavior:** Add to `crates/uicraft-behaviors/src/`, export from `lib.rs` and `crates/uicraft/src/lib.rs` (`prelude`), and include deterministic unit tests (plus `proptest` where applicable).
- **New Primitive:** Add to `crates/uicraft-primitives/src/`, wire Auto-Semantics, add an integration test asserting `audit_semantics_tree(&tree).is_empty()`.
- Add new Geist recipes to `crates/uicraft-components/src/` and update the module exports and source catalog in `lib.rs`. Register each recipe in `crates/uicraft-cli/src/registry.rs`, then run `cargo test -p uicraft-components -p uicraft-cli` to check that the embedded recipe compiles in a scaffolded app.
- **Updating `SKILL.md`:** Keep `docs/SKILL.md` and `.agents/skills/uicraft/SKILL.md` identical and under the word/byte limit in `size-budget.json`.

## Pull Request Process

1. Keep PRs focused and well-scoped; use conventional commit prefixes (`feat:`, `fix:`, `perf:`, `docs:`, `refactor:`, `test:`, `chore:`).
2. Fill out the PR template checklist completely.
3. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual-licensed under [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), without any additional terms or conditions.
