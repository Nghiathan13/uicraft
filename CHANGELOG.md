# Changelog

All notable changes to **UICraft** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **`maxlength` / `minlength` for `TextInput` & `TextArea`** per WHATWG HTML §4.10.19.3: new
  `LengthUnit` (`Graphemes` default, `CodePoints`, `CodeUnits` = UTF-16 for web parity),
  `TextBuffer::length_in`/`is_too_long`/`is_too_short`, `TextInput::with_max_length`/
  `with_min_length`/`with_length_unit` and `validation_state()` (`Valid`/`TooLong`/`TooShort`).
  User edits are clamped at **grapheme boundaries** (never split NFD/ZWJ/surrogate pairs), IME preedit is
  excluded, and `dirty value flag` semantics keep programmatic `set_text` free of `tooLong`/`tooShort`.
  Reference: [`docs/specs-textarea.md`](docs/specs-textarea.md).
- **`Editable::with_max_length` now shares that path** instead of its own `clip_line`: the old code
  measured and sliced by code point, so `max = 1` cut `"ệ"` NFD down to `"e"` and left a partial ZWJ
  emoji. It also removes four duplicated event rewrites (key, space, paste, IME).
- **`required` / `ValueMissing` + `aria-required`** for `TextInput` & `TextArea`: `with_required`,
  `ValidationState::ValueMissing` (skipped when `disabled`/`readonly`, per HTML constraint validation),
  and `validate()` / `visible_validation()` so `aria-invalid` only appears after a validation attempt
  (WCAG 3.3.1) instead of red-flagging pristine empty fields. Precedence: `ValueMissing` > `TooLong` >
  `TooShort`; `semantics_node` now emits `aria-required` (AccessKit `required` state).
- **Textarea scrolling + scrollbar**: `TextPartEditor::scroll_offset` lets the app set the scroll
  position (wheel/scrollbar) and `UnstyledTree::text_scroll_offset(id)` reports the effective
  offset; the runtime only re-scrolls the caret when it **moves**, so manual scrolling is no longer
  snapped back. Studio's textarea demo drives the offset with the mouse wheel and draws a themed
  thumb whenever the content exceeds the visible height.
  New tree helpers for app/test wiring: `window_rect_of(id)` (window-space rect) and
  `part_state(id)` (HOVER/PRESSED/FOCUSED flags).
- **Textarea resize grip (WCAG 2.5.7 / 2.5.8)**: `textarea::resize_grip_part` takes
  `ResizeHandles { height, width: Option }` — one part, one Tab stop, 1 or 2 `Resizable`s
  (`height_only` / `both`), cursor `ns-resize` / `nwse-resize` (the browser textarea gripper
  cursor, not an OS-window edge cursor), 24px target shared with `RESIZABLE_OVERLAY_HIT_SIZE`,
  keyboard arrows / `Home` / `End`, and `aria-valuetext="W × H px"` for the 2-axis case.
  Studio anchors the demo at a fixed top-left (a centered block absorbed half of the drag delta),
  resize wins over `field-sizing: content`, and `Escape` resets both axes. `ResizableBehavior` drag
  is verified 1:1 with sub-pixel moves, clamping and reversal.
- **`autocomplete` / `AutofillPurpose` (WCAG 1.3.5)**: all 54 HTML autofill-field tokens as a
  zero-dependency enum in `uicraft-behaviors`, exposed via `TextInput::with_autocomplete` →
  `SemanticsNode.autofill` (no AccessKit mapping: AccessKit's `autocomplete` is ARIA's suggestion
  property) and surfaced in `uicraft-agent` snapshots as `"autofill": "email"`. Note: HTML has **no**
  `comment` token — metadata only, UICraft never autofills by itself.
- **Character counter + `aria-errormessage`** (`uicraft_components::validation`): `counter_text` / `counter_part`
  (`12/80`, paint-only so screen readers do not announce every keystroke) and `status_part`
  (`Role::Status` + `aria-live=polite` + atomic) that only mounts when the field is invalid or
  within 10 characters of `maxlength` (WCAG 4.1.3). Messages come from `ValidationMessages`
  (English default, overridable for localisation). `TextInput::with_error_message(id)` publishes
  `aria-errormessage` only while visibly invalid, so `ErrorMessageWithoutInvalid` and
  `DanglingRelation` stay clean.
- **`field-sizing: content` (autosize)**: `AutoSize { min_lines, max_lines }` on `TextInput`/`TextArea`,
  `TextPart::visual_line_count` / `preferred_height` in the runtime (shares the paint per-line cache),
  and recipe-level `min_height`/`max_height` clamping. Studio's textarea demo now grows 2 → 10 lines
  and scrolls beyond 10.
- **Length validation reaches the UI**: `input_part` / `textarea_part` derive `InvalidState` (and the
  `INVALID` style state) from `validation_state()`, so `TooLong` / `TooShort` no longer needs a manual
  `invalid` argument. Studio's textarea demo now caps at 80 graphemes (`with_max_length(80)`).
- The `uicraft-components` workspace crate provides 75 styled recipes as Rust modules, such as
  `uicraft_components::button::button_part`. Studio renders these recipes directly, and `uicraft add`
  copies the same files to `src/ui/`.
- **Studio → Registry Gallery (75 screens, behavior demos removed):** `examples/studio` is now a
  component browser: sidebar 75 recipe + fuzzy search (`/`), a themed preview canvas, 6 theme-state
  chips, and a **Recipe | Usage | Theme** code panel fed by `uicraft_components::source()` (byte-exact
  files `uicraft add` copies). Every screen must paint and pass `audit_semantics_tree()`, and a
  geometry test keeps controls at `[tokens].ctrl_height`.
- Studio chrome now uses registry defaults only: `sidebar_*`, `button`, `input`, `tabs`,
  `segmented_control` recipes + `[tokens]` (no more hand-rolled `chip_style`/`ThemePalette`).
- **Syntax-highlighted code panel**: `PaintCx::append_scene` (new public API) lets `App` build a
  `Scene` inside `layout_window_with_text` (where the `TextEngine` lives) and replay it in `paint`,
  so the Studio shows the recipe with the real `paint_geist_code_editor` highlighter.
- **Resizable preview/code split** via the registry `resizable_split_handle_part` recipe
  (`Resizable::primary_size()` drives the panel height, drag-tested headlessly).
- `*_panel_style()` accessors for the overlay recipes (`alert_dialog`, `sheet`, `hover_card`, `toast`)
  so each overlay is independently themeable via `[parts.<component>]`.

### Fixed
- Registry gallery renders each recipe at the *Locked Control Spec* (`h=32` từ `[tokens].ctrl_height`)
  instead of stretching parts to the demo cell, which previously made `Button` ~90px tall.
- `NumberInput` recipe now emits `aria-valuenow` / `aria-valuemin` / `aria-valuemax` / `aria-valuestep`
  (`with_numeric`) instead of only a text value — previously the recipe produced a `SpinButton`
  that failed `audit_semantics_tree()` (caught by the new studio gallery).

### Changed
- **Registry themes are now live for 100% of the 75 components** (previously the `[parts.*]`
  sections were unused by the recipes):
  - shared controls resolve `[parts.<component>]` → `[parts.<role>]` (`button` / `input` /
    `switch` / `card` / `dialog`) → neutral fallback;
  - bespoke recipes (`Badge`, `DataGrid`, `Calendar`, `Tabs`, `Tree`, `CodeEditor`, …) resolve
    `[parts.<component>]` → their own token-driven style, so a per-component theme override
    never flattens their visual identity.
- **Theme presets reduced to 2** — `geist-dark` + `geist-light` (`high-contrast` removed);
  both themes keep an identical key set and are covered by the WCAG contrast test.
- `examples/studio` imports tokens from `uicraft_components::tokens` and hot-reloads the TOML files
  in `crates/uicraft-components/themes/`.

### Added
- **`ThemeMode` (`System` default / `Light` / `Dark`)** + Lucide `monitor` / `sun` / `moon`
  icons in `crates/uicraft-components/src/tokens.rs`, a single theme-toggle button in the Studio
  header and the `uicraft new` starter app, and `InputEvent::PreferencesChanged` handling so
  `System` follows the OS color scheme.
- `StyleHotReloader::switch_sheet(sheet)` for embedded/in-memory theme presets (0 I/O).
- `uicraft new` now writes both `styles/geist_dark.toml` + `styles/geist_light.toml` and a
  zero-I/O `src/ui/themes.rs` bridge; `uicraft add` back-fills them on existing projects.

## [0.1.0] - 2026-11-29

### Fixed
- Stabilized table text and wrapping during native window resize.
- Improved CPU and GPU damage tracking for resized clip regions, opaque layers, and subpixel text.
- Added sortable table headers, clearer drag and focus states, and keyboard traversal fixes for tabs and sidebars.

### Added
- **Wave 10 — Standardized Layer 4 Component Registry (75 Components, Phases 10.1–10.4 + Daily-Driver Expansion):**
  - Standardized `registry/tokens.rs` and all 3 TOML themes (`geist-dark`, `geist-light`, `high-contrast`) to the unified neutral desktop control standard (`h=32`, `font=12`, `lh=16`, `pad=8x12`, `r=8`, `icon=16`, `gap=8`, `border-box`) with progressive `Default -> Hover -> Pressed (surface_active) -> FocusVisible -> Disabled` states and zero forced variant enums or hardcoded RGB colors.
  - Expanded `registry/components/` & `uicraft-cli` offline registry from 10 to **75 components** covering 100% of all 58 headless primitives plus desktop essentials (`badge`, `card`, `alert`, `kbd`, `titlebar` with optional `BackdropBlur`, `spinner`, `skeleton`, `sidebar`, `status-bar`, `empty-state`, `button-group`, `input-group`, `avatar-group`, `copy-button`, `description-list`), all compiled & verified end-to-end via `uicraft-cli` (`uicraft add --all`).
- **Desktop Polish — Zero-Flash OS-Themed Startup, Fast Bundled Fonts & Smooth Soft-Wrap Resize:**
  - Added OS-theme-aware default canvas background (`default_canvas_color`: `#09090b` Dark / `#ffffff` Light) and zero-flash first-frame startup (`render` before `set_visible(true)`, plus Windows `with_no_redirection_bitmap(true)` on GPU).
  - Added `WindowConfig::bundled_fonts` / `.with_bundled_font(bytes)` bypassing OS font scanning for instant dense-text window startup.
  - Added `paint_virtual_code_lines_wrapped`, `measure_wrapped_code_line_height`, and `WrappedCodeLineMetrics` for smooth zero-overlap `CodeEditor` soft-wrap reflow on window resize (and 100% `LineLayoutCache` hit when `soft_wrap = false`).
  - Upgraded `FastGlyphTable` to support inline multi-glyph decomposed Latin/Vietnamese diacritics (e.g. macOS Menlo `'ế'`/`'ệ'`).
  - Added standard Rust workspace configuration files (`rustfmt.toml`, `clippy.toml`, `deny.toml`, `.cargo/config.toml`) and centralized `[workspace.lints]`.
- **Wave 9 — Layer 1 Desktop Engine & Multimodal/HTTP MCP (Phases 9.1–9.6):**
  - **Phase 9.1 (`uicraft-runtime::layout`, `gpu_blur.rs`, `blur.wgsl`):** Added `DrawCmd::BackdropBlur` / `PaintCx::backdrop_blur` / `BoxStyle::backdrop_blur` + JSON/TOML `backdrop_blur` & `backdrop_tint` with lazy dual-pass separable Gaussian blur on GPU (`wgpu`, 0 VRAM when unused), 3-pass box blur on CPU, and halo-expanded 100.00% bit-for-bit partial damage parity. Added zero-dep CSS Grid layout helpers (`GridTrack`, `grid_layout`, `grid_columns`, `grid_item`, `grid_place`, `flex_row`, `flex_col`, `flex_center`).
  - **Phase 9.2 (`uicraft-runtime::path`, `gpu_path.rs`, `svg.rs`):** Added 2D `VectorPath` / `VectorPathBuilder` with full W3C SVG `d="..."` parser (including elliptical arcs `A/a`, `NonZero`/`EvenOdd`, dashed Bézier strokes), bounded LRU `GpuVectorCache` uploaded into `ImageAtlas`, zero-dep `SvgIcon::parse` (Lucide/Geist/Heroicons), and opt-in `svg-full` feature (`SvgDocument` backed by `usvg 0.49` + `resvg 0.49`) — all verified 100.00% bit-for-bit with partial damage on CPU & GPU.
  - **Phase 9.3 (`uicraft-runtime::gpu_shader`):** Added `DrawCmd::CustomShader` / `PaintCx::draw_custom_shader` escape hatch with lazy per-`shader_id` WGSL pipeline cache, built-in SDF rounded mask + clip + scissor partial damage on GPU, and clean `fallback_color` on CPU.
  - **Phase 9.4 (`uicraft-runtime::window`, `testing.rs`):** Upgraded runtime to full Multi-Window Desktop Engine (`WindowId`, `WindowInfo`, `WindowManager`, `RuntimeCx::open_window`/`close_window`/`focus_window`, zero-breaking `App::*_window` hooks, shared `TextEngine` & `OsClipboard` across windows) and multi-window headless `TestHarness`.
  - **Phase 9.5 (`uicraft-runtime::dialog`, `tray.rs`):** Added OS-agnostic Native File/Message Dialogs (`FileDialogRequest`, `MessageDialogRequest`, `DialogProvider`, `MockDialogProvider`, opt-in `native-dialogs` feature via pure-Rust `rfd 0.17` `xdg-portal`) and System Tray / Native Menubar (`NativeMenuBar`, `TraySpec`, `TrayController` + `EventProxy` wakeup, opt-in `tray` feature via pure-Rust `tray-icon 0.25` `ksni`).
  - **Phase 9.6 (`uicraft-runtime::png`, `uicraft-agent::mcp_http`, `examples/studio`):** Added 0-dep pure-Rust PNG encoder (`encode_png_rgba`, `SoftwareRenderer::encode_png`, `GpuOffscreenRenderer::encode_png`), MCP tool #5 `take_screenshot` (`AgentTarget::capture_screenshot_png`), and 0-dep `McpHttpServer` Streamable HTTP transport (`POST /mcp`, `GET /health`, optional Bearer auth — keeping `uicraft-agent` at `3/3` runtime deps), plus the **Wave 9 Engine Lab** tab in `examples/studio`.
- **Performance & Architecture Gap-Fix Sprint (Phases G1–G5 — `docs/benchmarks-part1-after-fix.md`):**
  - **Phase G1 (`uicraft-runtime::gpu`):** Enabled viewport/clip culling on full-frame GPU renders (`b3_full_2000`: **`6,776 → 1,294 µs` / `5.24×` faster**, allocs `-10.7×`), switched to `wgpu::Backends::PRIMARY` + `MemoryHints::MemoryUsage`, made `ImageAtlas` lazy (`64×64` → `2048×2048` on first image/emoji upload) and subpixel LCD pipelines lazy, and reused `clip_stack` across frames — slashing GPU Peak RSS by **`-58 to -74 MB`** (`49.5–85.7 MB`, #1 lowest GPU RSS) and GPU cold start by **`1.95×`** (`252.8 → 129.9 ms`).
  - **Phase G2 (`uicraft-runtime::text`):** Added O(1) `FastGlyphTable` (ASCII + precomposed Latin/Vietnamese, including multi-run syntax-highlighted code) and reusable `scratch_buffer` (eliminating per-line `Buffer::new`), speeding up cold 100k-line editor scroll **`4.85×`** GPU (`2,429 → 501 µs`, #1 real-pixel) / **`3.75×`** CPU (`2,467 → 657 µs`, beating Qt 6 Widgets) and 100k×8 virtual table **`2.26×`** GPU (`794 µs`, #1 overall). Added fast-startup font DB APIs: `TextEngine::with_empty_font_db()`, `TextEngine::with_font_bytes(&[&[u8]])`, and `load_font_data(Vec<u8>)`.
  - **Phase G3 (`uicraft-runtime::unstyled`):** Added Retained In-Place Mutation APIs (`update_part_style`, `update_part_text`, `update_part_state`, `update_part_layout`, `update_part_semantics`, `set_focused`), Automatic Layout Cache across `begin_frame()`, and reusable scratch collections — accelerating 500–5,000 widget partial updates **`2.35×–4.05×`** (`113–660 µs` CPU, `180–768 µs` GPU, retaking #1 GPU & #1 Rust CPU).
  - **Phase G4 (`uicraft-behaviors`, `uicraft-primitives`, `uicraft-runtime`):** Added 0-dep Fenwick Tree `VariableHeightVirtualizer` ($O(\log N)$) + headless `VirtualList` primitive with $O(\text{visible})$ WAI-ARIA 1.2 Auto-Semantics (`35` behaviors / `58` primitives, 88/88 `//! Spec:` verified), `UnstyledTree::add_canvas()` (`CanvasSlot`), zero-alloc `handle_event_into(&event, &mut effects)` (`b2_input_100_into`: **`5.4 µs`**, ~0 heap allocs/event), and reusable `clip_stack` in `SoftwareRenderer`.
  - **Phase G5:** Published `docs/benchmarks-part1-after-fix.md` + `benchmarks/compare-frameworks/results/phase1_after_fix.json` + `run_phase1_after_fix.py`.
- **Part 1 Capstone Benchmark Summary (`docs/benchmarks-part1-summary.md`):**
  - Synthesized all 157 isolated benchmark records across Phases 1.1–1.5 into a unified 6-way performance leaderboard (`UICraft 0.1.0` vs `gpui-ce 0.3.0`, `egui 0.37.0`, `iced 0.14.0`, `Slint 1.19.1`, `Qt 6.12.1 Widgets + Quick`).
  - Added a 25-criteria capability, ecosystem, and diversity matrix incorporating `Tauri 2 / Electron (Web + Radix/Reka/shadcn)` alongside the consolidated P0/P1/P2 Gap Ledger for the upcoming optimization sprint.
- **Phase 1.5 Deep Head-to-Head Benchmark (`UICraft` Rust vs `Qt 6.12.1` C++20):**
  - Added C++20 `-O3` benchmark suite in `benchmarks/compare-frameworks/bench-qt6/` (`common.hpp` with global `operator new` counter + `VmHWM`, `bench_qt6_widgets.cpp` exercising `QRasterPaintEngine` partial dirty-rect, `QTableView` 100k, `QListView` 10k, built-in `QPlainTextEdit` 100k, and `QAccessible`; `bench_qt6_quick.cpp` exercising `QQuickRenderControl` + `QRhi` offscreen GPU Scene Graph + `rhi->finish()`) and orchestrator `run_phase1_5_qt6.py`.
  - Published `docs/benchmarks-vs-qt6.md` + raw `benchmarks/compare-frameworks/results/phase1_5_qt6.json` with transparent executable + `.so` runtime footprint, 20-criteria matrix, and prioritized Gap Ledger.
- **Phase 1.4 Deep Head-to-Head Benchmark (`UICraft` vs `Slint 1.19.1`):**
  - Added symmetric Phase 1.4 crate `benchmarks/compare-frameworks/bench-slint` (AOT `.slint` components in `ui/{bench,a11y}.slint`, `SoftwareRenderer` `ReusedBuffer` `[FULL-CPU-PIXEL]`, `FemtoVGWGPURenderer` on `wgpu 30` `[FULL-GPU-SYNC]`, zero-copy `Model`+`ListView`, `TextEdit` 1k-line probe, `i-slint-backend-testing` `ElementQuery` A11Y) and orchestrator `run_phase1_4_slint.py`.
  - Published `docs/benchmarks-vs-slint.md` + raw `benchmarks/compare-frameworks/results/phase1_4_slint.json` with a 20-criteria matrix, head-to-head MCP server comparison, and prioritized Gap Ledger.
- **Phase 1.3 Deep Head-to-Head Benchmark (`UICraft` vs `iced 0.14.0`):**
  - Added symmetric Phase 1.3 crate `benchmarks/compare-frameworks/bench-iced` and orchestrator `run_phase1_3_iced.py` exercising both `iced_tiny_skia 0.14.1` (`[FULL-CPU-PIXEL]` with `damage::diff` + `damage::group`) and `iced_wgpu 0.14.0` (`[FULL-GPU-SYNC]` offscreen Vulkan texture + `device.poll(Wait)` without CPU readback), including `iced-naive` vs `iced-lazy`, `text_editor` 1k-line probe, and `Canvas` 100 springs with `CountingAllocator` + `VmHWM`.
  - Published `docs/benchmarks-vs-iced.md` + raw `benchmarks/compare-frameworks/results/phase1_3_iced.json` with a 20-criteria capability matrix and prioritized Gap Ledger.
- **Phase 1.2 Deep Head-to-Head Benchmark (`UICraft` vs `egui 0.37.0`):**
  - Added symmetric Phase 1.2 suite (`bench-egui::phase1_2`, isolated `bench_vs_egui` with `CountingAllocator`, and `run_phase1_2_egui.py`) covering B1–B9 including `epaint 0.37` (`harfrust`+`skrifa`+`GalleyCache`), `ScrollArea::show_rows`/`show_viewport`, `Painter::galley` 100k editor, `TextEdit::multiline` 1k-line probe, and real `AccessKit`.
  - Published `docs/benchmarks-vs-egui.md` + raw `benchmarks/compare-frameworks/results/phase1_2_egui.json` with a 20-criteria matrix and confirmed P0/P1 Gap Ledger.
- **Phase 1.1 Deep Head-to-Head Benchmark (`UICraft` vs `gpui-ce 0.3.0`):**
  - Added symmetric Phase 1.1 suites in `benchmarks/compare-frameworks/` (`bench-gpui::phase1_1`, `bench-ui-lab::phase1_1`, isolated runner `bench_vs_gpui` with `CountingAllocator` + `median`/`p95`/`p99`/`VmHWM`, and orchestrator `run_phase1_1_gpui.py`).
  - Benchmarked GPUI at its true idiomatic best (`Entity::cached` Retained View Replay on 500/2,000/5,000 widgets, `SharedString`, Zed-idiomatic `canvas() + shape_line()` 100k editor, `list()` 10k variable-height, and real `AccessKit` via `set_a11y_forced(true)`).
  - Published `docs/benchmarks-vs-gpui.md` + raw `benchmarks/compare-frameworks/results/phase1_1_gpui.json` including a 20-criteria capability matrix and prioritized P0/P1/P2 UICraft Gap Ledger.
- **Cross-Layer Non-ARIA Spec Conformance Suite & Skill Sync (Phase 5):**
  - Added `crates/uicraft-primitives/tests/non_aria_spec_conformance.rs` verifying all Phases 2–4 specs end-to-end alongside strict `audit_semantics_tree()` (0 violations) and `uicraft-agent` masked PIN redaction.
  - Synchronized coding-agent skill references (`.agents/skills/uicraft/references/build-interface.md` and `create-component.md`) with all new Phase 2–4 APIs and the 34-behavior catalog.
- **Overlays & Productivity Primitive Conformance Upgrades (Phase 4 — Open UI · Sonner · Vaul · VS Code/Linear `cmdk`):**
  - `ToastQueue`: added `.with_pause_on_hover(bool)`, `is_hovered()`, and `handle_event_at(event, now)` automatically pausing countdown timers on pointer hover and resuming remaining time on leave (WCAG 2.2 SC 2.2.1).
  - `Sheet`: added `.with_backdrop(NodeId)` click-outside dismissal and 4-edge swipe-to-dismiss (`.with_swipe_to_dismiss`, `.with_swipe_threshold`, `swipe_offset()`, `is_swiping()`, backed by `DragBehavior` hysteresis).
  - `CommandPalette`: added zero-dep DP `fuzzy_score` (prefix/word-boundary/camelCase/contiguous bonuses), `CommandItem::group` + fluent builders (`CommandItem::new`), `grouped_commands()`, and MRU `record_recent(id)` ranking boost.
- **Form & Input Primitive Conformance Upgrades (Phase 3 — Zag.js · React Aria · CSS Color 4):**
  - `OtpInput`: added `.with_mask(bool)`, `set_masked`, `is_masked`, `display_slot` (`'•'`), and automatic `Role::PasswordInput` + `.with_secret()` guardrail in `semantics_nodes()`.
  - `TagsInput`: added `.with_delimiters(...)` and `InputEvent::ClipboardPaste` multi-tag splitting respecting `delimiters`/newlines, `allow_duplicates`, and `max_tags`.
  - `HsvColor` & `ColorPicker`: added CSS Color 4 `to_hsl`/`from_hsl`, `from_rgb8`, `from_hex` (`#RGB`/`#RGBA`/`#RRGGBB`/`#RRGGBBAA`), `ColorPicker::hsl()`, `set_color()`, `set_from_hex()`, and `ClipboardPaste` `#hex` parsing.
  - `DateRangePicker`: added `.with_min_date`/`.with_max_date`, `is_date_allowed`, out-of-bounds click/hover/keyboard guards, and clamped `apply_preset(start, end)`.
- **Core Behavior Conformance Upgrades (Phase 2 — W3C Pointer Events L3 · Floating UI · CSS MQ L5):**
  - `DragBehavior`: added `.with_threshold(px)` (hysteresis drag threshold with `is_pending()`), `handle_key_down(&Key::Escape)` cancellation, and `is_cancelled()` (0 breaking changes; default threshold `0.0`).
  - `PopupOptions` / `PopupPosition`: added `arrow_padding` (with fluent builders) and clamped `arrow_offset: Option<f64>` tracking the anchor center across `flip` and `shift`.
  - `Tween` & `Spring`: integrated `UserPreferences` (`prefers-reduced-motion`) via `Tween::new_with_prefs`, `Tween::retarget_with_prefs`, `Spring::with_reduced_motion`, `Spring::set_reduced_motion`, `Spring::apply_preferences`, and `Spring::set_target_with_prefs`.
  - Added unit, contract, and `proptest` coverage for all new invariants.
- **100% Spec Registry & Source Traceability (Phase 1):**
  - Added `docs/specs-and-references.md` mapping all 34 behaviors (`uicraft-behaviors`), all 28 extended non-ARIA primitives (`uicraft-primitives`), and Runtime/Agent layers 1-to-1 to authoritative industry specifications (WAI-ARIA 1.2/APG, WCAG 2.2, W3C Pointer Events L3, CSS Selectors L4, CSS Media Queries L5, CSS Color 4, Unicode UAX #9/#14/#29, Floating UI, Open UI, React Aria, Zag.js, Radix/Reka, Apple HIG, VS Code/Zed/Figma/Vaul/Sonner/dnd-kit, MCP).
  - Updated `docs/conformance-matrix.md` to match `uicraft-*` crate names and current counts (34 behaviors · 57 primitives · 29/29 WAI-ARIA APG).
  - Annotated all 86 behavior & primitive module files with standardized `//! Spec: <Primary Spec>` headers and enforced 100% coverage in CI via `size-budget.json` + `scripts/check_budget.py`.
- **Progressive-Disclosure Coding-Agent Skill Pack (`.agents/skills/uicraft/references/`):**
  - Refactored `SKILL.md` into a concise decision-tree router (`< 400 words`) with anti-hallucination API rules.
  - Added 4 verified reference guides: `build-interface.md` (machine-verified signature table for all 57 primitives), `create-component.md` (`define_primitive!` + 33 behaviors), `agent-ready.md` (`observe` + Guardrails + MCP/CLI), and `testing.md` (`TestHarness` + WAI-ARIA audit).
- **Engineering Budgets, Community Governance & GitHub Issue/PR Forms (Mục D):**
  - Added `size-budget.json` and `scripts/check_budget.py` (enforced in CI) guarding crate runtime dependency counts, `SKILL.md` word/byte/mirror parity, 0% `winit` public API leakage, and `uicraft` release binary size.
  - Dual-licensed workspace under `MIT OR Apache-2.0` (`LICENSE-MIT` + `LICENSE-APACHE`).
  - Added `CONTRIBUTING.md`, `SECURITY.md` (covering AI Agent Guardrail bypasses), and `CODE_OF_CONDUCT.md` (Contributor Covenant v2.1).
  - Added GitHub YAML Issue Forms (`.github/ISSUE_TEMPLATE/{config,bug_report,feature_request,accessibility_bug,performance_regression}.yml`) and `.github/PULL_REQUEST_TEMPLATE.md`.
- **Foundation Behaviors & Everyday Primitives (Mục C — 33 Behaviors · 57 Primitives):**
  - Added 3 zero-dependency foundation behaviors in `uicraft-behaviors`: `preferences` (`UserPreferences`, `ColorScheme`, `ContrastPreference`, `MotionPreference`, `effective_duration_ms`), `storage` (`UiStorage`, `StorageValue`, `MemoryStorage`), and `canvas` (`CanvasViewport` 2D pan/zoom-around-cursor/fit-bounds).
  - Added 5 unstyled headless primitives with 100% Auto-Semantics in `uicraft-primitives`: `Field`, `SegmentedControl`, `Avatar`, `Separator`, and `Timeline`.
  - Wired `winit::WindowEvent::ThemeChanged` → `InputEvent::PreferencesChanged` + `RuntimeCx::preferences()` + `TestHarness::set_preferences`, and added atomic `FileStorage` in `uicraft-runtime`.
- **Agent Observation (`uicraft-agent::observe`) & Root Coding-Agent Infrastructure:**
  - Added `AgentObserver`, `SnapshotDelta`, `ComponentDelta`, and `diff_snapshots` (0 new deps) for incremental UI change tracking (>80% smaller payloads on single-field edits, `unchanged: true` idle frames, ARIA `live_announcements`, full guardrail preservation).
  - Exposed stateful `observe` tool in `uicraft-agent::mcp` (`McpSession` + 4 MCP tools: `snapshot`, `observe`, `query`, `act`) and `observe [--reset] [--pretty]` in `uicraft-agent::cli` (`dispatch_cli_args_with_observer`).
  - Added root `AGENTS.md`, `CLAUDE.md`, `.agents/skills/uicraft/SKILL.md`, and `skills.sh.json` aligned with `vercel-labs/ui` coding-agent discovery conventions.
- **Declarative Composable Primitives (`define_primitive!` + `PartsConfig` + `UnstyledTree::mount_primitive`):**
  - Added `uicraft_behaviors::compose` (`ComposedPrimitive`, `SlotIds`, `SlotFlags`, `SlotSpec`, `define_primitive!`) — 0 runtime deps, deterministic slot IDs, conditional `.present(bool)` slots, and auto-semantics.
  - Added `PartsConfig` / `SlotBinding` and `UnstyledTree::mount_primitive(...)` (`createParts` equivalent) supporting inline `Style`, `StyleSheet` auto-binding (`<primitive>.<slot>` / `<slot>`), and `slot_render` escape hatch.
  - Added `crates/uicraft/examples/search_field.rs` and E2E test (`composable_primitives.rs`) including `FocusRecovery`, WAI-ARIA 1.2 audit, and `uicraft-agent` interop.
- **Vercel / `shadcn`-style CLI & Geist Component Registry (`uicraft-cli` + `registry/` Pha C):**
  - Added zero-dependency `uicraft-cli` (`uicraft new`, `uicraft add`, `uicraft list`, `uicraft theme`, `uicraft doctor`) embedding the offline registry via `include_str!`.
  - Added `registry/tokens.rs`, 3 WCAG AAA Geist TOML themes (`geist-dark`, `geist-light`, `high-contrast`), and 10 editable styled recipes (`button`, `input`, `switch`, `badge`, `card`, `dialog`, `tabs`, `select`, `command`, `code-editor`) — keeping all core crates 100% unstyled headless.
  - Added E2E test verifying theme WCAG AAA compliance, overwrite protection, and live `cargo test` compilation of a scaffolded app with all 10 recipes installed.
- **OS Bridge & Clean Window Abstraction (`uicraft-runtime` Pha B):**
  - Replaced leaked `winit::window::CursorIcon` with backend-agnostic `uicraft_behaviors::CursorIcon` (0% `winit` types in public API).
  - Expanded `WindowConfig` with `min_size`, `max_size`, `resizable`, `decorations` (custom titlebars), `transparent`, `maximized`, `always_on_top` and fluent builders.
  - Added `RuntimeCx` window controls (`set_title`, `drag_window`, `set_minimized`, `set_maximized`, `request_close`, `WindowCommand`).
  - Wired OS Clipboard bridge (`OsClipboard` via optional `clipboard`/`arboard` feature with headless in-memory fallback) for `Effect::CopyToClipboard` and automatic `Ctrl+V`/`Cmd+V` → `InputEvent::ClipboardPaste`.
  - Added `EventProxy` (`Clone + Send + Sync`) + `App::on_init` + `InputEvent::UserWakeup(u64)` for background thread / async task wakeup.
  - Wired OS file drag & drop (`InputEvent::FileHovered`, `FileHoverCancelled`, `FileDropped`) and corresponding `TestHarness` helpers.
- **Packaging & Rebrand (`UICraft`):**
  - Rebranded core crates to `uicraft-behaviors`, `uicraft-primitives`, `uicraft-runtime`, and `uicraft-agent`.
  - Added umbrella facade crate `uicraft` with feature flags (`primitives`, `runtime`, `agent`, `gpu`, `software`) and `uicraft::prelude::*`.
  - Added Apache-2.0 `LICENSE`, `rust-toolchain.toml`, `.github/workflows/ci.yml`, `docs/llms.txt`, and 4 minimal examples (`hello`, `counter`, `form`, `code_editor`).
  - Marked crates `publish = false` while finalizing the private base before public open-source release.

### Previous Milestones (Waves 1–8)
- **Wave 8 — Rich Text, Subpixel LCD AA, Desktop Editing & Rope CodeEditor:**
  - Rich text (`TextRun`), `FontFamily`, `TextOverflow::Ellipsis`, 5-tap Subpixel LCD AA (`SubpixelMode::Rgb|Bgr`), Color Emoji RGBA8 via `ImageAtlas`.
  - Per-line `LineLayoutCache`, `measure_text`, `line_metrics`, `index_for_point`, `caret_rect_for_index`, `selection_rects`.
  - `TapGesture` (single/double/triple-click + long-press), UAX #29 grapheme boundaries, `Effect::SetImeCursorArea` wired to `winit::Window::set_ime_cursor_area`, `paint_text_editor`.
  - B-Tree `Rope` ($O(\log N)$ for 100k+ lines), `CodeEditor` (#52) with multi-cursor, undo/redo, virtual viewport, and `RustSyntaxHighlighter`.
- **Wave 7 — Unstyled Layer, Media Atlas, Live Hot-Reload & Flagship Studio:**
  - `UnstyledTree`, `PartState`, `Style::when`, `render_slot`, `ImageAtlas`, `StyleHotReloader` (JSON/TOML), WCAG 2.2 contrast audit, unified `examples/studio` (48 interactive tabs).
- **Waves 1–6 — Core Architecture:**
  - 30 Sans-I/O behaviors (0 runtime deps), 52 unstyled headless primitives (29/29 WAI-ARIA APG, 100% auto-semantics), dual GPU `wgpu` + CPU `tiny-skia` 100.00% exact pixel damage, `AccessKit`, and `uicraft-agent` (`snapshot`/`query`/`act` + Guardrails + MCP stdio + CLI).
