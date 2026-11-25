## Summary
<!-- Briefly describe what this PR changes and why. -->

## Related Issues
<!-- e.g. Closes #123 -->

## Checklist
- [ ] Code follows architectural boundaries (`uicraft-behaviors` & `uicraft-cli` keep **0 runtime deps**; `uicraft-primitives` depends only on `uicraft-behaviors`; 0 hardcoded themes in core crates; 0 `winit` types leaked in public API).
- [ ] Added or updated tests (and asserted `audit_semantics_tree(&tree).is_empty()` for UI/primitive changes).
- [ ] Ran `cargo fmt --all -- --check`.
- [ ] Ran `RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] Ran `cargo test --workspace` (or relevant headless suites) and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
- [ ] Ran `python3 scripts/check_budget.py --check-cli-binary`.
- [ ] Updated `CHANGELOG.md` (and kept `docs/SKILL.md` & `.agents/skills/uicraft/SKILL.md` in sync if public APIs changed).

## Notes / Screenshots (if applicable)
<!-- Add before/after screenshots, benchmark deltas, or migration notes. -->
