# Báo cáo Code Coverage (`llvm-cov 23.1.5`) — Toàn bộ Workspace `ui`

Tài liệu này ghi nhận kết quả đo **Source-Based Code Coverage thực tế** bằng `rustc 1.100.0` (`-C instrument-coverage`) + `llvm-profdata` + `llvm-cov 23.1.5` trên toàn bộ **187 tests** của workspace (gồm unit tests, contract tests, `proptest` fuzzing, WAI-ARIA APG conformance, AccessKit conformance, 100.00% pixel-exact CPU & GPU partial damage tests, AI Agent compliance, và 7-page E2E `showcase`).

---

## 1. Tổng quan theo Crate (`crates/*/src/`)

| Crate | Số file | Lines Covered | **Line Coverage** | Functions Covered | **Function Coverage** | **Region Coverage** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`ui-behaviors`** *(Tầng 2, 0 runtime deps)* | 29 | 4.135 / 4.462 | **92.67%** | 470 / 501 | **93.81%** | **92.78%** |
| **`ui-agent`** *(AI Agent Bridge + Guardrails)* | 1 | 368 / 438 | **84.02%** | 40 / 49 | **81.63%** | **82.45%** |
| **`ui-primitives`** *(Tầng 3, 40 primitives)* | 37 | 5.325 / 6.978 | **76.31%** | 552 / 706 | **78.19%** | **72.75%** |
| **`ui-runtime`** *(Adapter CPU/GPU/A11y/Damage)* | 8 | 2.368 / 3.188 | **74.28%** *(lõi không tính `winit` event loop: **85.73%**)* | 137 / 201 | **68.16%** | **74.49%** |
| **TỔNG WORKSPACE (4 crates lõi)** | **75** | **12.196 / 15.066** | **80.95%** | **1.199 / 1.457** | **82.29%** | **79.67%** |

---

## 2. Chi tiết các Module cốt lõi

### 2.1 `ui-behaviors` — **92.67% Line Coverage** (0 runtime dependencies)
- **Đạt 100.00%:** `checked.rs`, `disclosure.rs`, `dismiss.rs`, `popup.rs`, `lib.rs`.
- **95% – 99%:** `number_spin.rs` (**98.99%**), `roving_focus.rs` (**98.17%**), `press.rs` (**98.00%**), `shortcuts.rs` (**97.52%**), `scroll.rs` (**96.97%**), `text_editing.rs` (**96.97%**), `typeahead.rs` (**96.91%**), `safe_polygon.rs` (**96.64%**), `focus_trap.rs` (**95.92%**), `history.rs` (**95.45%**).
- **90% – 95%:** `resizable.rs` (**94.81%**), `drag.rs` (**94.32%**), `semantics.rs` (**94.02%** — gồm trọn WAI-ARIA 1.2 Linter!), `selection.rs` (**93.97%**), `pagination.rs` (**92.72%**), `hover_intent.rs` (**92.07%**), `color.rs` (**90.48%**).
- **76% – 90%:** `tree.rs` (89.37%), `grid_focus.rs` (88.39%), `reorder.rs` (84.68%), `animation.rs` (84.65%), `focus_visible.rs` (81.44%), `cross_dnd.rs` (80.42%), `form.rs` (76.19%).

### 2.2 `ui-runtime` — **74.28% tổng / 85.73% phần lõi Headless + CPU/GPU**
| File | Lines | **Line %** | **Function %** | Ghi chú |
| :--- | :---: | :---: | :---: | :--- |
| `testing.rs` | 111 / 120 | **92.50%** | 86.96% | Headless `TestHarness<A>` + virtual clock |
| `damage.rs` | 397 / 438 | **90.64%** | 90.00% | Exact Pixel Damage Tracker + bounds + merge |
| `a11y.rs` | 270 / 298 | **90.60%** | 92.86% | AccessKit 0.25 2-way bridge |
| `text.rs` | 302 / 339 | **89.09%** | 88.89% | Lazy `FontSystem` + Bounded LRU `TextEngine` |
| `software.rs` | 405 / 478 | **84.73%** | 82.35% | Sub-tile Partial CPU + Scroll Blit + Gradient/RoundedClip |
| `scene.rs` | 136 / 163 | **83.44%** | 83.33% | Neutral Display List (`Cow<'static, str>`) |
| `gpu.rs` | 686 / 855 | **80.23%** | 48.00% | `wgpu 30` SDF + Atlas + Scissor *(nhánh `GpuWindowRenderer` cần cửa sổ `winit` thật)* |
| `lib.rs` | 61 / 497 | 12.27% | 17.07% | Vòng lặp cửa sổ OS `winit::ApplicationHandler` (cần display server thật) |

### 2.3 `ui-primitives` — **76.31% Line Coverage** (40 primitives + Auto-Semantics 100%)
- **> 90%:** `password_input.rs` (**98.84%**), `resizable.rs` (**95.56%**), `toast.rs` (**93.80%**), `slider.rs` (**93.62%**), `auto_semantics.rs` (**92.38%**), `color_picker.rs` (**92.38%**), `tooltip.rs` (**92.19%**), `checkbox.rs` (**91.89%**), `dialog.rs` (**90.13%**).
- **80% – 90%:** `calendar.rs` (89.42%), `alert_dialog.rs` (88.79%), `otp_input.rs` (88.19%), `dropdown.rs` (87.21%), `accordion.rs` (86.57%), `tabs.rs` (84.00%), `scroll_area.rs` (83.50%), `radio_group.rs` (82.41%), `listbox.rs` (80.72%).
- **Điểm có thể tiếp tục nâng lên >85% ở Wave 7:** các nhánh tương tác chuột phụ trong `select.rs` (50.36%), `menu.rs` (52.85%), `hover_card.rs` (60.00%), `pagination.rs` (62.94%), `date_picker.rs` (63.33%), `range_slider.rs` (63.55%).

---

## 3. Lệnh tái lập báo cáo Coverage

```bash
CARGO_TARGET_DIR=/tmp/ui-cov-target \
RUSTFLAGS="-C instrument-coverage" \
LLVM_PROFILE_FILE="/tmp/ui-cov-prof/ui-%p-%m.profraw" \
cargo test --workspace
llvm-profdata merge -sparse /tmp/ui-cov-prof/*.profraw -o /tmp/ui-cov-prof/merged.profdata
llvm-cov report --instr-profile=/tmp/ui-cov-prof/merged.profdata <test-binaries> -- crates/*/src
```
