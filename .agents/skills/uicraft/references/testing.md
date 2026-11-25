# Testing UICraft Apps (`TestHarness`, WAI-ARIA Audit & Pixel Damage)

Every UI feature or custom primitive MUST include a deterministic headless test (0 OS windows required, runs in milliseconds).

## 1. Standard Headless E2E Test Template
```rust
use uicraft::prelude::*;

#[test]
fn my_view_interaction_and_a11y_contract() {
    let viewport = Size { width: 800.0, height: 500.0 };
    let mut harness = TestHarness::new(MyApp::new(), viewport);

    // 1. Assert 0 WAI-ARIA 1.2 violations on initial tree
    let tree = harness.semantics().expect("App must export SemanticsTree");
    assert!(audit_semantics_tree(&tree).is_empty());

    // 2. Drive pointer, keyboard, IME, clipboard, timers, files, and OS preferences
    harness.click_node(ID_INPUT);
    harness.type_text("UICraft");
    harness.send_ime_preedit("vie");
    harness.send_ime_commit("Việt");
    harness.advance_time(550); // Deterministic virtual clock (0.00s real time!)
    harness.set_clipboard("pasted");
    harness.trigger_paste();
    harness.drop_file("/tmp/notes.md");
    harness.set_preferences(UserPreferences::new(
        ColorScheme::Dark,
        ContrastPreference::More,
        MotionPreference::Reduce,
    ));

    // 3. Background thread wakeups via `EventProxy`
    let proxy = harness.event_proxy();
    proxy.wake(42);
    assert_eq!(harness.drain_wakeups(), 1);

    // 4. Re-verify WAI-ARIA after state mutations
    let after = harness.semantics().expect("semantics");
    assert!(audit_semantics_tree(&after).is_empty());
}
```

## 2. Verification Gate Commands
```bash
cargo fmt --all -- --check
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace   # hybrid AMD+NVIDIA Linux: VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
python3 scripts/check_budget.py --check-cli-binary
```

## 3. Reporting Checklist (When Finishing a Task)
1. Always report exact commands run and pass/fail status.
2. Never skip `audit_semantics_tree(&tree).is_empty()` when adding or modifying interactive UI.
3. If editing `SKILL.md`, keep `docs/SKILL.md` and `.agents/skills/uicraft/SKILL.md` byte-for-byte identical.
