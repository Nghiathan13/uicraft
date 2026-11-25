# CLAUDE.md

Read [`AGENTS.md`](AGENTS.md) for full workspace invariants, crate boundaries, and verification commands.
Read [`.agents/skills/uicraft/SKILL.md`](.agents/skills/uicraft/SKILL.md) for the compact (< 1,000 tokens) UICraft coding skill.

## Non-Negotiable Rules
1. `uicraft-behaviors` and `uicraft-cli` MUST keep **0 runtime dependencies**.
2. `uicraft-primitives` MUST depend ONLY on `uicraft-behaviors`.
3. Never hardcode colors/themes in core crates; styled recipes belong exclusively in `registry/`.
4. Never leak `winit` types into the public API of `uicraft-runtime` or `uicraft`.
5. Run `cargo fmt --all -- --check`, `RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` before finishing.
