# UICraft

**UICraft** is an **unstyled headless, AI-native, GPU/CPU exact-damage** UI framework written in pure **Native Rust**, inspired by **Reka UI / Radix / React Aria** and **Vercel's AI-first DX**:

> UICraft handles **100% of the hard invisible foundations** — 36 Sans-I/O Behaviors (including Fenwick `VariableHeightVirtualizer`), 58 Headless Primitives (29/29 WAI-ARIA APG + Reka/Ark/React Aria + `CodeEditor` + `VirtualList` + `Field`/`SegmentedControl`/`Avatar`/`Separator`/`Timeline`), declarative `define_primitive!` + `mount_primitive`, B-Tree `Rope` (100k+ lines), Taffy Layout + Retained `UnstyledTree` (`update_part_*` + `add_canvas`), Z-order Hit-Testing, `FocusVisible`, 100% Auto-Semantics, Dual GPU (`wgpu 30`, viewport-culled, lazy atlases) + CPU (`tiny-skia`) with **100.00% Exact Pixel Damage**, Cached OpenType shaping + Subpixel LCD AA Rich Text + Color Emoji, `ImageAtlas`, Live JSON/TOML Style Hot-Reload, OS Bridge (`OsClipboard`, `EventProxy`, `ThemeChanged`, `FileStorage`, `FileDrop`), `uicraft-cli` + `uicraft-components`, and an AI Agent Bridge (`snapshot`/`observe`/`query`/`act` + MCP/CLI) — while leaving **100% of visual styling and design freedom to you** (zero hardcoded themes in core crates).

---

## Architecture

```text
           examples/studio  ──▶  uicraft-components  (75 Styled Recipes · 2 Themes)
           examples/*       (Minimal Examples: hello, counter, form, code_editor, search_field)
                                         │
                                         ▼
                                   crates/uicraft
                        (Umbrella Facade · uicraft::prelude::*)
                    ┌────────────────────┼────────────────────┐
                    ▼                    ▼                    ▼
           uicraft-primitives     uicraft-runtime       uicraft-agent
          (58 Headless Parts)  (GPU+CPU & UnstyledTree) (MCP/HTTP/CLI/Guardrails)
                    │                    │                    │
                    └────────────────────┼────────────────────┘
                                         ▼
                                 uicraft-behaviors
                   (36 Modules · Rope · 0 runtime deps · Sans-I/O)
```

| Crate | Docs | Role | Core Dependencies |
| :--- | :--- | :--- | :--- |
| **`crates/uicraft`** | [README](crates/uicraft/README.md) | **Umbrella Facade:** Single entry point (`uicraft::prelude::*`) with feature flags (`primitives`, `runtime`, `agent`, `gpu`, `software`, `svg-full`, `native-dialogs`, `tray`). | Re-exports below |
| **`crates/uicraft-behaviors`** | [README](crates/uicraft-behaviors/README.md) | **Layer 2:** 36 atomic interaction behaviors, B-Tree `Rope`, Fenwick `VariableHeightVirtualizer`, UAX #29 graphemes, `TapGesture`, `Tween`/`Spring`, `SemanticsTree` & WAI-ARIA 1.2 Linter (`audit_semantics_tree`). | **0 runtime deps** |
| **`crates/uicraft-primitives`** | [README](crates/uicraft-primitives/README.md) | **Layer 3 (Headless):** 58 unstyled primitives achieving **29/29 WAI-ARIA APG** + **100% Auto-Semantics** (including `DataGrid` 100k+ rows, `VirtualList`, `Combobox`, `DateRangePicker`, `KanbanBoard`, and `CodeEditor` with multi-cursor, soft-wrap & syntax highlighting). | Only `uicraft-behaviors` |
| **`crates/uicraft-runtime`** | [README](crates/uicraft-runtime/README.md) | **Layer 1 + Layer 4:** Dual **GPU (`wgpu 30`) + CPU (`tiny-skia` + `softbuffer`)** 100.00% Exact Pixel Damage, `BackdropBlur`, `VectorPath` + `SvgIcon`, Custom WGSL Shaders, Multi-Window, Native Dialogs/Tray, zero-flash startup, Rich Text + Subpixel LCD AA, `UnstyledTree`, `StyleHotReloader` (JSON/TOML), WCAG 2.2 & `TestHarness`. | `uicraft-behaviors`, `winit`, `taffy`, `cosmic-text`, `accesskit`, `wgpu`*, `tiny-skia`* |
| **`crates/uicraft-agent`** | [README](crates/uicraft-agent/README.md) | **AI Agent Bridge:** `snapshot`, `observe`, `query`, `act`, `take_screenshot` + Guardrails (`secret`, `off_limits`, `confirm`) + MCP stdio & HTTP server + CLI dispatcher (**66.4–66.9%** fewer tokens vs raw tree). | `uicraft-behaviors`, `serde`, `serde_json` |
| **`crates/uicraft-components`** | [`src/lib.rs`](crates/uicraft-components/src/lib.rs) | **Styled components** with 75 Geist recipes, shared tokens, and two TOML themes. Studio uses modules such as `uicraft_components::button`. | `uicraft` only |
| **`crates/uicraft-cli`** | [README](crates/uicraft-cli/README.md) | **CLI & component registry** with `uicraft new`, `uicraft add`, `uicraft theme`, `uicraft list`, and `uicraft doctor`. `uicraft add` copies editable recipes from [`uicraft-components`](crates/uicraft-components/) into your app's `src/ui/`. | **0 runtime deps** |

*\*`gpu` and `software` are independent Cargo feature flags on `uicraft` / `uicraft-runtime`.*

---

## Core Design Principles

1. **Zero-Dependency Behavior Core (`uicraft-behaviors`):** Completely independent of OS, `winit`, `accesskit`, and renderers; instant deterministic unit tests & `proptest` fuzzing.
2. **Pure Sans-I/O (`InputEvent → State → Vec<Effect>`):** No nested callback spaghetti; all side effects (`SetFocus`, `CapturePointer`, `ScheduleTimer`, `SetImeCursorArea`, `RequestRedraw`...) are returned as data.
3. **Virtual Clock (`Timestamp`):** Zero `Instant::now()` calls in Layer 2/3 — every timeout, caret blink, `Tween`, and `Spring` is deterministically testable in `0.00s`.
4. **One `SemanticsTree`, Two Consumers:** Feeds OS Screen Readers via **`AccessKit`** and AI Agents via **`uicraft-agent`** simultaneously.
5. **Unstyled Headless (Reka UI / shadcn ethos):** Zero hardcoded colors or themes in core crates; style freely with `Style::when`, live hot-reloadable JSON/TOML stylesheets, or `render_slot`.

---

## Quick Start

Add **UICraft `v0.1.0`** to your `Cargo.toml`:

```toml
[dependencies]
uicraft = { git = "https://github.com/Nghiathan13/uicraft", tag = "v0.1.0" }
```

Or scaffold a new app with the zero-dependency CLI (`75` neutral components + `2` WCAG AA/AAA themes, `System` / `Light` / `Dark` toggle):

```bash
cargo install --git https://github.com/Nghiathan13/uicraft --tag v0.1.0 uicraft-cli
uicraft new my-app && cd my-app
uicraft add input sidebar code-editor
cargo run
```

```rust
use uicraft::prelude::*;

struct HelloApp {
    tree: UnstyledTree,
    hovered: Option<NodeId>,
}

impl App for HelloApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PointerMoved { target, .. } = event {
            self.hovered = target;
        }
        cx.apply_effects(&self.tree.on_input_event(&event));
    }
    fn layout(&mut self, viewport: Size) {
        let root = taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            padding: taffy::Rect::length(32.0),
            size: taffy::Size {
                width: taffy::Dimension::length(viewport.width as f32),
                height: taffy::Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root, None);
        self.tree.add_part(
            None,
            PartSpec::new(NodeId(1))
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(220.0),
                        height: taffy::Dimension::length(48.0),
                    },
                    ..Default::default()
                })
                .text("Hello, UICraft!")
                .style(Style::new().base(
                    BoxStyle::new()
                        .bg(Color::from_rgb8(24, 24, 27))
                        .border(1.0, Color::from_rgb8(63, 63, 70))
                        .radius(10.0)
                        .text(18.0, true, (250, 250, 250)),
                )),
        );
        self.tree.compute_layout(viewport);
    }
    fn hit_test(&self, point: Point) -> Option<NodeId> { self.tree.hit_test(point) }
    fn paint(&mut self, cx: &mut PaintCx<'_>) { self.tree.paint(cx, self.hovered); }
}

fn main() {
    uicraft::run(
        WindowConfig::default(),
        HelloApp { tree: UnstyledTree::new(NodeId(0), "Hello UICraft"), hovered: None },
    );
}
```

---

## Documentation & Governance

- [AGENTS.md](AGENTS.md) & [CLAUDE.md](CLAUDE.md) — Engineering guide and invariants for AI Coding Agents
- [.agents/skills/uicraft/SKILL.md](.agents/skills/uicraft/SKILL.md) ([docs/SKILL.md](docs/SKILL.md)) — **Compact Agent Skill (< 1,000 tokens)** + [skills.sh.json](skills.sh.json)
- [docs/llms.txt](docs/llms.txt) — Concise LLM index of crates, APIs, and docs
- [ROADMAP.md](ROADMAP.md) — Complete engineering roadmap (Waves 1–8)
- [CHANGELOG.md](CHANGELOG.md) — Release & milestone history
- [size-budget.json](size-budget.json) — Automated dependency, `SKILL.md`, API boundary, and CLI binary size budgets
- [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- [docs/benchmarks-part1-after-fix.md](docs/benchmarks-part1-after-fix.md) — **🚀 Post-Optimization Benchmark Verification (Phases G1–G4)** (Before-vs-After: `4.85×` cold code scroll, `5.24×` 2k GPU full redraw, `-58 to -74 MB` GPU Peak RSS, `2.35×–4.05×` retained partial update & updated 6-way leaderboard)
- [docs/benchmarks-part1-summary.md](docs/benchmarks-part1-summary.md) — **🏆 Part 1 Master Benchmark Summary** (6-way cross-framework leaderboard: `UICraft` vs `GPUI` · `egui` · `iced` · `Slint` · `Qt 6 Widgets/Quick`, 25-criteria ecosystem & diversity matrix including `Tauri 2 / Electron`, and consolidated P0/P1/P2 Gap Ledger)
- [docs/benchmarks-vs-gpui.md](docs/benchmarks-vs-gpui.md) — **Phase 1.1 Deep Head-to-Head vs `gpui-ce 0.3.0`** (10 scenarios: Retained `Entity::cached`, Zed `canvas()`, real `AccessKit`, `CountingAllocator`, 20-criteria matrix & honest Gap Ledger)
- [docs/benchmarks-vs-egui.md](docs/benchmarks-vs-egui.md) — **Phase 1.2 Deep Head-to-Head vs `egui 0.37.0`** (10 scenarios: `epaint`/`harfrust`, `GalleyCache`, `show_rows`/`show_viewport`, `TextEdit` probe, real `AccessKit`, 20-criteria matrix & Gap Ledger)
- [docs/benchmarks-vs-iced.md](docs/benchmarks-vs-iced.md) — **Phase 1.3 Deep Head-to-Head vs `iced 0.14.0`** (1-to-1 `FULL-CPU-PIXEL` `tiny-skia` + `damage::diff` & `FULL-GPU-SYNC` `wgpu`, `widget::lazy`, `text_editor` 1k probe, `Canvas`, 20-criteria matrix & Gap Ledger)
- [docs/benchmarks-vs-slint.md](docs/benchmarks-vs-slint.md) — **Phase 1.4 Deep Head-to-Head vs `Slint 1.19.1`** (1-to-1 `FULL-CPU-PIXEL` `SoftwareRenderer` `ReusedBuffer` & `FULL-GPU-SYNC` `FemtoVG wgpu 30`, zero-copy `ListView`/`Model`, `TextEdit` 1k probe, `ElementQuery` A11Y + MCP comparison, 20-criteria matrix & Gap Ledger)
- [docs/benchmarks-vs-qt6.md](docs/benchmarks-vs-qt6.md) — **Phase 1.5 Deep Head-to-Head vs `Qt 6.12.1` (C++20)** (`Qt 6 Widgets` SIMD CPU + `QTableView`/`QPlainTextEdit` 100k/`QAccessible` & `Qt 6 Quick` `QRhi` GPU Scene Graph, global `operator new` counter, `.so` runtime footprint, 20-criteria matrix & Gap Ledger)
- [docs/benchmarks-text-vs-gpui.md](docs/benchmarks-text-vs-gpui.md) — 100k-line Rich Text / Rope Editor benchmark vs GPUI (`4.0×–14.4×` faster typing & caret blink)
- [docs/benchmarks-frameworks.md](docs/benchmarks-frameworks.md) — Framework comparison (`UICraft` vs `egui` vs `gpui`)
- [docs/benchmarks-agent.md](docs/benchmarks-agent.md) — AI Agent token efficiency & Live E2E test report
- [docs/conformance-matrix.md](docs/conformance-matrix.md) — 1-to-1 **29/29 WAI-ARIA APG + WAI-ARIA 1.2 + WCAG 2.2** conformance matrix
- [docs/specs-and-references.md](docs/specs-and-references.md) — **100% Spec Traceability Ledger** for all 36 Behaviors & 58 Primitives (enforced in CI via `//! Spec:`)
- [docs/coverage-report.md](docs/coverage-report.md) — LLVM Code Coverage report

---

## Running & Testing

```bash
# Minimal examples via the umbrella crate
cargo run -p uicraft --example hello
cargo run -p uicraft --example counter
cargo run -p uicraft --example form
cargo run -p uicraft --example code_editor

# Registry Gallery Studio (75 component screens + fuzzy search + code panel + System/Light/Dark theme)
cargo run -p studio

# Quality Gate
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p uicraft-runtime --no-default-features --features software
cargo check -p uicraft-runtime --no-default-features --features gpu
```

## License

Dual-licensed under either of:

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

at your option.
