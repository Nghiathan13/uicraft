# Roadmap, Tầm nhìn & Quy ước API

Tài liệu này định nghĩa **Tầm nhìn (North Star)**, **bảng chắt lọc từ các UI framework đi trước**, **quy ước kiến trúc**, và tiến độ xây dựng toàn bộ bộ **Native Rust UI** (`ui-behaviors`, `ui-primitives`, `ui-runtime`, `ui-agent`) theo từng Wave.

---

## Tầm nhìn (North Star)

### Mục tiêu ngắn hạn
- **Vượt trội về Tốc độ, Peak RAM, Độ đa dạng & Chuẩn UI nhất** trong hệ sinh thái Native Rust UI.
- **0 runtime dependencies** ở tầng lõi `ui-behaviors` và chỉ phụ thuộc `ui-behaviors` ở `ui-primitives`.
- Chứng minh bằng số liệu tái lập được (Criterion Benchmarks, Peak RSS, Code Coverage %, WAI-ARIA Conformance Matrix, AI Agent Benchmark).

### Mục tiêu dài hạn
1. **Cover 100% Chuẩn UI (WAI-ARIA 1.2 + 29/29 WAI-ARIA APG + WCAG 2.2), 100% Behaviors, 100% Primitives.**
2. **Tốc độ cực hạn — Exact Pixel Damage:** chỉ tính toán và vẽ lại **đúng pixel thay đổi trong 100% trường hợp** (trên cả CPU lẫn GPU, kể cả khi cuộn mượt bằng Scroll Blit).
3. **Peak RAM thấp nhất:** không cấp phát thừa theo frame (`zero per-frame alloc`), cache có trần LRU chặt chẽ, khởi động tức thì.
4. **AI-Native & Human-Native song hành:** một cây `SemanticsTree` duy nhất phục vụ đồng thời Screen Reader OS (`AccessKit`) và AI Agent (`ui-agent` + Guardrails + MCP).

---

## Bảng Chắt Lọc Từ Các Dự Án Đi Trước

Là người đi sau, thư viện chủ động **kế thừa điểm tinh hoa** và **tránh nợ kỹ thuật** của từng hệ sinh thái lớn:

| Dự án đi trước | Tinh hoa CẦN cover (và làm tốt hơn) | Điểm yếu CẦN TRÁNH |
| :--- | :--- | :--- |
| **Vercel Labs (`@ui-sdk/core`)** | Tách rời **Behaviors ↔ Primitives**; **AI Agent Bridge** (`snapshot`/`query`/`act`) + **Guardrails** (`secret`, `off_limits`, `confirm`) + `SKILL.md` | Chỉ chạy trên Web/DOM |
| **W3C APG / Reka UI / Radix / React Aria / Zag** | Phủ **29/29 WAI-ARIA APG patterns**, **Unstyled Composable Parts + `data-*` (`PartState`)** để user tự sáng tạo 100% giao diện, **WAI-ARIA 1.2 Linter**, `FocusVisible`, `SafePolygon`, `SkipDelayGroup` | Phụ thuộc JS runtime / DOM |
| **Pi Agent (`pi-coding-agent`)** | **Triết lý Minimalism tối đa** cho AI Agent (ít tool cốt lõi, schema siêu gọn, `SKILL.md` < 1K tokens, tận dụng prompt cache tối đa) | Chỉ phục vụ CLI coding, không có UI semantics bridge |
| **GPUI (Zed)** | **GPU Instanced SDF Quads + Glyph Atlas** 120 FPS cỡ IDE, **Headless deterministic testing**, Keymap/Action chuẩn Desktop | Quá nặng phụ thuộc (~299 crates), không có CPU fallback (crash máy không GPU), A11y chưa hoàn chỉnh |
| **Iced** | **Song song GPU (`wgpu`) + CPU (`tiny-skia`)** qua Cargo features, kiến trúc thuần **Message/Effect** dễ test | Thiếu AI Agent native & WAI-ARIA Linter |
| **egui** | **Peak RAM cực thấp** (~12 MB), **AccessKit tích hợp sẵn**, DX viết UI gọn gàng | Immediate-mode phải tính lại toàn bộ UI mỗi frame (khó đạt Exact Pixel Damage) |
| **Makepad** | **GPU Shader-first & Animation 120 FPS**, **Live Design / Hot-Reload** (sửa style/layout thấy ngay không chờ compile), khởi động nhanh | DSL riêng khó tiếp cận, chưa chú trọng Accessibility chuẩn WAI-ARIA |

---

## Quy ước API thống nhất

Để mọi Behaviors và Primitives có chung một khuôn mẫu dễ đoán (cho cả con người lẫn AI Coding Agent):

1. **Ký hiệu định danh:** Luôn dùng `NodeId` và `TimerId` (không giữ tham chiếu/con trỏ tới widget).
2. **Chữ ký xử lý sự kiện chuẩn:**
   * Behavior thuần không cần thời gian: `fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect>` (hoặc hàm chuyên biệt như `handle_key_down`, `pointer_down/up`).
   * Primitive có dùng Timer/Clock: `fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect>`.
   * Primitive cần kích thước hình học từ Layout (`Slider`, `Dropdown`, `Resizable`): nhận `Rect` / `Size` trực tiếp làm tham số (không tự query DOM/layout).
3. **Không `Instant::now()`, không I/O, không callback closure** trong `ui-behaviors` và `ui-primitives`.
4. **Cổng chất lượng bắt buộc cho mọi tính năng mới:**
   * Unit test + Contract/APG test phủ happy-path & edge cases (disabled, rỗng, window blur, keyboard + pointer, timeout).
   * Cây `SemanticsTree` pass 100% `audit_semantics_tree()` (WAI-ARIA 1.2 + ACT Rules) với **0 vi phạm**.
   * Pass sạch `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

---

## Tiến độ Lộ trình

### Wave 1 — Xương sống & Kiến trúc lõi *(Hoàn thành ✅)*

**Adapter (`ui-runtime`) & Agent (`ui-agent`):**
- [x] `winit 0.30` (`ApplicationHandler`, `ControlFlow::Wait` / `WaitUntil`, HiDPI `scale_factor`, `Modifiers`)
- [x] `taffy` (Flexbox / Grid layout) + `tiny-skia` + `softbuffer` + `cosmic-text` (Unicode / tiếng Việt)
- [x] Hit-testing theo Z-Order Overlay + Pointer Capture (`CapturePointer` / `ReleasePointer`)
- [x] `accesskit` + `accesskit_winit` (2 chiều: `SemanticsTree` → OS & `ActionRequest` → `SemanticAction`)
- [x] `TestHarness<A: App>` headless (virtual clock + `advance_time`)
- [x] `ui-agent`: `snapshot`, `query`, `act` + Guardrails (`secret`, `off_limits`, `confirm`)

**Behaviors (`ui-behaviors` — 9):**
- [x] `PressBehavior`, `RovingFocus`, `SelectionModel`, `Typeahead`, `Disclosure`, `Dismiss` (`LayerStack` + `FocusRecovery`), `PopupPlacement`, `FocusTrap`, `DragBehavior`

**Primitives (`ui-primitives` — 6):**
- [x] `Toolbar`, `Tabs` (`Manual` & `Automatic`), `Listbox`, `Dropdown`, `Slider`, `Dialog`

---

### Wave 2 — Bộ Control & Overlay thiết yếu *(Hoàn thành ✅)*

**Behaviors (`ui-behaviors` — +4):**
- [x] `CheckedState` (`Unchecked`/`Checked`/`Indeterminate`), `HoverIntent` + `SkipDelayGroup`, `ShortcutRegistry` (`PlatformProfile` macOS/Win/Linux + multi-chord), `History` (Undo/Redo + coalesce)

**Primitives (`ui-primitives` — +8):**
- [x] `Checkbox`, `Switch`, `RadioGroup`, `Collapsible` & `Accordion`, `Tooltip`, `Popover`, `AlertDialog`, `ToastQueue`

---

### Wave 3 — Dữ liệu cấu trúc & Điều hướng 2D *(Hoàn thành ✅)*

**Behaviors (`ui-behaviors` — +5):**
- [x] `GridFocus`, `TreeCollection` + `TreeChecked`, `ReorderBehavior`, `ResizableBehavior`, `NumberSpin`

**Primitives (`ui-primitives` — +6):**
- [x] `Tree`, `Calendar`, `NumberInput`, `Resizable`, `Combobox`, `CommandPalette`

---

### Wave 4 — Chuyên sâu, Chuẩn WAI-ARIA 1.2 & Song song GPU/CPU *(Hoàn thành ✅)*

**Behaviors (`ui-behaviors` — +4, tổng 22 modules, 0 runtime deps):**
- [x] `TextBuffer` (UTF-8 / combining marks tiếng Việt, IME preedit/commit, Copy/Cut/Paste, Undo/Redo)
- [x] `ScrollModel` + `virtual_visible_range` (ảo hóa $O(1)$ 100.000+ mục)
- [x] `FormField` (`dirty`, `touched`, `submitted`, validation thông minh)
- [x] `Color2D` + `HsvColor` (HSV ↔ RGB/HEX + kéo 2D + phím mũi tên)

**Primitives (`ui-primitives` — +6, tổng 26 primitives):**
- [x] `TextInput` & `TextArea`, `PasswordInput` (tích hợp `.with_secret()`), `OtpInput`, `DatePicker`, `ColorPicker`, `ScrollArea`

**Chuẩn WAI-ARIA 1.2, Testing & Dual GPU/CPU Runtime:**
- [x] Nâng cấp `SemanticsNode` lên **44 `Role`** + đủ 3 nhóm thuộc tính WAI-ARIA 1.2 (Widget, Live Region, Relationships) + bộ Linter tự động `audit_semantics_tree()`
- [x] Bộ kiểm định toàn diện (**148 tests**): Contract tests + `proptest` fuzzing (`ui-behaviors`), APG Conformance Matrix cho 26 primitives (`ui-primitives`), AccessKit conformance (`ui-runtime`), Agent compliance (`ui-agent`), 7-page `showcase` E2E audit
- [x] Nâng cấp `ui-runtime` sang **Display List (`Scene`)** + **Shaped Text Cache (`TextEngine`)** + **GPU `wgpu 30` Instanced SDF Quads & `R8Unorm` Glyph Atlas** chạy song song với **CPU `tiny-skia + softbuffer` auto-fallback** (`default = ["software", "gpu"]`)
- [x] Bộ benchmark so sánh thực tế `ui-lab` (CPU & GPU) vs `egui 0.37` vs `gpui-ce 0.3.0` (kèm Peak RAM RSS) tại [docs/benchmarks-frameworks.md](docs/benchmarks-frameworks.md)

---

### Wave 5 — Hiệu năng Cực Hạn & Peak RAM Thấp Nhất *(Hoàn thành ✅ — Pha 5.1, 5.2 & 5.3)*

- [x] **Exact Pixel Damage / Dirty-Rect Engine** *(chỉ thay đổi đúng pixel thay đổi trong 100% trường hợp — đã kiểm chứng khớp 100.00% bit-for-bit trên cả CPU lẫn GPU thật)*:
  - [x] Retained Scene Command Diffing (`DamageTracker` với FNV-1a 64-bit hash + `cmd_visual_bounds` đầy đủ AA/stroke/shadow/gradient/rounded-clip + `old_bounds ∪ new_bounds` + `merge_damage_rects`)
  - [x] CPU `SoftwareRenderer`: vẽ trực tiếp vào sub-tile tái sử dụng `scratch_tile` đúng kích thước `DamageRect` (vừa L1 cache, 0 cấp phát full-screen Mask) + `softbuffer::Buffer::present_with_damage`
  - [x] GPU `wgpu`: **Persistent Backing Texture** + `LoadOp::Load` + `set_scissor_rect(damage)` chỉ vẽ đúng quad giao với `DamageRect` (tránh hoàn toàn lỗi double/triple buffering của swapchain)
  - [x] **Scroll Blit Optimization**: `SoftwareRenderer::scroll_blit_vertical` dịch trực tiếp khối pixel cũ khi cuộn và trả về chính xác dải mép mới lộ ra
  - [x] Bài benchmark **Single-Widget Partial Dirty Update** (Dashboard 500 widget tiếng Việt `1280×720`): **CPU `80.3 µs` (`101.6×` nhanh hơn Full CPU, `11.5×` nhanh hơn `egui`), GPU `166.9 µs` (`5.6×` nhanh hơn Full GPU)**
- [x] **Tối ưu Peak RAM & Zero Per-Frame Allocation** *(Pha 5.3)*:
  - [x] Đổi `DrawCmd::DrawText` & `SemanticsNode::label` sang `Cow<'static, str>` (nhãn tĩnh **0 heap alloc**)
  - [x] Tái sử dụng `TaffyTree` (`clear()`), `Scene`, `SemanticsTree` (`with_capacity`/`reset`), `scratch_glyphs` giữa các frame -> **giảm `-84%` thời gian CPU Virtual Table 100k×8 (`3.62 ms` → `0.57 ms`) và `-44%` CPU Dashboard 500 (`8.16 ms` → `4.56 ms`)**
  - [x] **Lazy `FontSystem`** + **Zero-Alloc Bounded LRU Eviction** cho `TextEngine` (tự evict 25% mục lạnh khi đầy trần) & LRU tracking cho `GlyphAtlas`
- [x] **Đồ họa GPU/CPU nâng cao & Hoạt ảnh 120 FPS** *(Pha 5.3)*:
  - [x] **Linear Gradient**, **Radial Gradient** & **Anti-aliased Rounded Clip Mask** (`PushRoundedClip`) chạy 1 draw call trong WGSL SDF shader + đồng bộ 100% trên CPU `SoftwareRenderer` (đã test khớp 100.00% pixel-exact với Partial Damage!)
  - [x] **Animation Engine thuần Sans-I/O** (`ui-behaviors::animation`: `Easing`/`CubicBezier`, `Tween`, vật lý lò xo `Spring`/`SpringConfig` dùng `Timestamp` xác định, 0 deps)
  - [ ] *Mở rộng tương lai:* Image / SVG Texture Atlas (đưa sang Wave 7 cùng Styled UI Kit)

---

### Wave 6 — 100% Chuẩn UI, Behaviors, Primitives & Kiểm Chứng Định Lượng *(Hoàn thành ✅ — Pha 6.1, 6.2, 6.3 & 6.4)*

- [x] **Hoàn thiện 100% Behaviors (`ui-behaviors` — tổng 27 modules, 0 runtime deps)**:
  - [x] `FocusVisible` (phân biệt Keyboard vs Pointer modality cho focus ring chuẩn React Aria/Radix)
  - [x] `SafePolygon` (Hover Triangle giữ Submenu / HoverCard không đóng khi lia chuột chéo)
  - [x] `PaginationModel` (tính dải trang có rút gọn `...` thuần toán học + `proptest` fuzzing)
  - [x] `CrossContainerDnd` (kéo thả đa vùng chứa kiểu Kanban / kéo thả vào thư mục, hỗ trợ cả chuột & bàn phím)
- [x] **Hoàn thiện 29/29 WAI-ARIA APG Patterns & Extended Primitives (`ui-primitives` — tổng 51 primitives, chỉ phụ thuộc `ui-behaviors`)**:
  - [x] `Button` / `ToggleButton` / `ToggleGroup` (`aria-pressed`)
  - [x] `Select` (Select-Only Combobox giữ state + typeahead cả khi đóng)
  - [x] `MenuBar` & `ContextMenu` + **Submenu đa cấp**, `CheckboxMenuItem`, `RadioMenuItem`, tích hợp `SafePolygon`
  - [x] `HoverCard` (tích hợp `SafePolygon`), `Progress`, `Meter`, `Breadcrumb`, `Pagination`, `Sheet` / `Drawer` (kèm `Spring`)
  - [x] `RangeSlider` (2 thumbs + Vertical + `min_gap`) & `Combobox` Multi-select (Tags/Chips + Backspace xóa chip cuối)
  - [x] `DataGrid` / `DataTable` (ảo hóa $O(1)$ 100.000+ dòng × nhiều cột, sort xoay vòng, kéo resize cột, chọn dòng Shift-range, phím 2D tự cuộn)
  - [x] **Extended Reka / Ark / React Aria Primitives (11 primitives bổ sung)**: `Editable`, `TagsInput`, `TimeField` (H12/H24 segmented), `DateRangePicker` (hover preview), `Stepper`, `NavigationMenu` (`SafePolygon`), `Carousel` (autoplay pause on hover/focus), `SortableList`, `KanbanBoard` (`CrossContainerDnd`), `RatingGroup` (half-star), `FileDropZone`
  - [x] **Auto-Semantics 100%**: toàn bộ **51/51 primitives** đều có API tự xuất `SemanticsNode` vượt qua `audit_semantics_tree()` với **0 vi phạm WAI-ARIA 1.2**!
- [x] **Kiểm chứng định lượng & Tài liệu chuẩn** *(Pha 6.4)*:
  - [x] Đo **Code Coverage % (`llvm-cov 23.1.5`)** toàn workspace (**80.95% tổng / `ui-behaviors` 92.67% / `ui-agent` 84.02%**) tại [docs/coverage-report.md](docs/coverage-report.md)
  - [x] **AI Agent Benchmark + Live E2E Test với Pi Agent 1.6.0** (tiết kiệm **66.4–66.9%** tokens so với Raw Tree, độ trễ **8.1–341.5 µs**, **100% Task Success & Guardrails** trên LLM thật) tại [docs/benchmarks-agent.md](docs/benchmarks-agent.md)
  - [x] **Standards Conformance Matrix** đối chiếu 1-1 **29/29 WAI-ARIA APG + WAI-ARIA 1.2 + WCAG 2.2** tại [docs/conformance-matrix.md](docs/conformance-matrix.md)

---

### Wave 7 — Unstyled Composable Layer (chuẩn Reka UI), Hạ Tầng Sáng Tạo & DX *(Hoàn thành ✅ — Pha 7.1, 7.2 & 7.3)*

> **Nguyên tắc thiết kế (chuẩn Reka UI):** Thư viện **KHÔNG áp đặt giao diện/theme cứng** (không tạo UI Kit đóng khuôn). Thư viện gánh trọn **100% phần chìm** (State Machine, WAI-ARIA, Layout, Hit-Test, Auto-Semantics, Exact Pixel Damage, GPU/CPU, Animation), còn **100% giao diện và thẩm mỹ để user toàn quyền tự sáng tạo**.

- [x] **Pha 7.1 — Unstyled Composable Parts, `PartState` & State-Driven Styling (không theme cứng)** *(Hoàn thành ✅)*:
  - [x] **`PartState` / `PartStateFlags` (tương đương `data-state`, `data-hover`, `data-focus-visible`, `data-disabled`, `data-checked`, `data-side`, `data-orientation` của Reka UI)** truyền trực tiếp vào lớp vẽ của user (`crates/ui-runtime/src/style.rs`)
  - [x] **`BoxStyle` & State Variants (`Style::new().base(...).when(PartStateFlags::..., ...)`)** opt-in giúp user tự viết style siêu gọn như Tailwind/CSS và biên dịch thẳng xuống `PaintCx` (GPU SDF + CPU + Exact Pixel Damage 100.00%)
  - [x] **Render Slot Escape Hatch (`PartSpec::render_slot`)** cho phép user toàn quyền tự vẽ bằng `PaintCx` với đầy đủ `Rect` & `PartState`
  - [x] **Unstyled Wiring Layer (`UnstyledTree`)** trong `ui-runtime/src/unstyled.rs`: tự động nối `taffy` Layout + Z-order Overlay Hit-Test + `FocusVisible` + Auto-Semantics (`AccessKit` + `ui-agent`) không cần boilerplate thủ công
  - [x] **Tiện ích Design System opt-in**: hàm kiểm tra độ tương phản **WCAG 2.2 (`relative_luminance`, `contrast_ratio`, `WcagLevel`, `meets_wcag`)** hỗ trợ tự trộn alpha cho màu user tự chọn
- [x] **Pha 7.2 — Hạ tầng Đồ họa Sáng tạo & Live Style Hot-Reload** *(Hoàn thành ✅)*:
  - [x] **Image / RGBA / Icon Texture Atlas** (`ImageData`, `ImageId`, `PaintCx::draw_image/draw_icon`, GPU `2048×2048 Rgba8Unorm` `ImageAtlas` + WGSL Mode 6.0 SDF rounded mask & tint + CPU `tiny-skia` fallback, khớp **100.00% bit-for-bit** với Partial Damage trên cả GPU & CPU!)
  - [x] **Live Token / Style Hot-Reload** (`StyleSheet::from_json` / `from_toml` / `from_file`, `$token` resolution, WCAG 2.2 `audit_contrast`, và `StyleHotReloader` nạp nóng từ đĩa tự giữ bản hợp lệ cũ khi lỗi cú pháp)
  - [x] **Unified Behavior-First Studio (`examples/studio`)** *(tách khỏi crate lõi, gộp gọn toàn bộ examples)*: 1 ứng dụng duy nhất duyệt đủ **27 Behaviors → 51 Primitives**, Live Inspector (FocusVisible / ARIA Audit / Effect Stream / Agent JSON) và đổi nóng **Minimal Dark (JSON)**, **Light Editorial (TOML)**, **High-Contrast AAA (JSON)**
- [x] **Pha 7.3 — Hệ Sinh Thái AI-Native & Tài Liệu Chuẩn** *(Hoàn thành ✅)*:
  - [x] **`README.md` riêng cho từng crate lõi** (`ui-behaviors`, `ui-primitives`, `ui-runtime`, `ui-agent`) kèm metadata `Cargo.toml` chuẩn `crates.io`/`docs.rs` (Single Source of Truth, không trùng lặp tài liệu)
  - [x] **`docs/SKILL.md` siêu gọn (< 1.000 tokens, chuẩn Pi Agent / Vercel Labs)** giúp AI Coding Agent lắp Parts + tự sáng tạo UI đúng chuẩn ngay lần đầu
  - [x] **MCP Bridge (`ui_agent::mcp` JSON-RPC 2.0 `stdio`) & CLI Dispatcher (`ui_agent::cli`)** 0 dependency mới bọc quanh `ui-agent` (`snapshot` / `query` / `act` + Guardrails) cho cả Pi Agent (`bash`) lẫn các MCP Client (Claude/Cursor/Antigravity)

---

### Wave 8 — Text Engine, Rich Text & Editing Ngang/Hơn GPUI *(Hoàn thành ✅ — Pha 8.1, 8.2, 8.3 & 8.4)*

> **Mục tiêu:** Đưa hệ thống Typography, Shaping/Rendering và Text Editing đạt chuẩn **ngang hoặc vượt GPUI (Zed)**, đồng thời giữ trọn lợi thế riêng của thư viện: **0 runtime deps** ở `ui-behaviors`, chạy song song **GPU + CPU** với **Exact Pixel Damage 100.00% bit-for-bit**, và **WAI-ARIA 1.2 + AccessKit + AI Agent Guardrails** đầy đủ.

- [x] **Pha 8.1 — Rich Typography, Color Emoji & Subpixel AA (`ui-runtime`)** *(Hoàn thành ✅)*:
  - [x] Mở rộng `TextStyle`: `font_family` (`SansSerif` / `Serif` / `Monospace` / `Named`), `weight` (`100..=900`), `italic`, `underline`, `strikethrough`, `letter_spacing`, `line_height`, `TextAlign::Left | Center | Right | Justify`, và `TextOverflow::Clip | Ellipsis` (`…`) — tích hợp cả `BoxStyle` & `StyleSheet` JSON/TOML
  - [x] **Rich Text (`TextRun` + `PaintCx::draw_rich_text`)**: hỗ trợ trộn nhiều màu, font, đậm/nghiêng, gạch chân, gạch ngang và nền highlight span trên cùng một đoạn văn
  - [x] **Color Emoji RGBA thật**: route `SwashContent::Color` thẳng qua `ImageAtlas` (`Rgba8Unorm`, Mode 6.0) trên GPU và RGBA alpha-blend trên CPU, kiểm chứng khớp **100.00% bit-for-bit** với Partial Damage
  - [x] **Subpixel LCD Anti-Aliasing (`SubpixelMode::Rgb | Bgr`)** (opt-in cho màn hình 1x DPI, 0 deps mới): bộ lọc chống viền màu FreeType 5-tap `[1,4,6,4,1]/16` + gamma-aware curve + 2-pass multiplicative/additive WGSL pipeline (`fs_subpixel_mul`/`fs_subpixel_add`) tương thích 100% mọi GPU không cần `DUAL_SOURCE_BLENDING` và đồng bộ CPU `SoftwareRenderer`
- [x] **Pha 8.2 — Shaping Metrics, Hit-Testing & Per-Line Cache (`ui-runtime`)** *(Hoàn thành ✅)*:
  - [x] Mở API hình học văn bản trên `TextEngine` & `ShapedLayout` ([text_metrics.rs](crates/ui-runtime/src/text_metrics.rs)): `measure_text` / `measure_rich_text` (`TextMetrics` logical px cho `taffy`), `index_for_point` / `index_for_rich_point` (chính xác từng cụm glyph & BiDi LTR/RTL), `caret_rect_for_index`, `selection_rects` (đa dòng, dòng trống, soft-wrap, BiDi), và `line_metrics` / `rich_line_metrics`
  - [x] **Per-Line Shaped Layout Cache (`LineLayoutCache`)** tương đương `LineLayoutCache` của GPUI (Bounded LRU theo dòng logic, độc lập trục `y` & `max_h`): sửa 1 dòng trong tài liệu 100 dòng hit **99/100 dòng** (chỉ gọi HarfBuzz đúng 1 dòng), đồng thời chia sẻ cache 100% giữa bước đo layout (`measure_text`) và bước vẽ (`layout_single` / `layout_rich`)
- [x] **Pha 8.3 — Desktop-Grade Editing, Pointer Selection & Native IME (`ui-behaviors` + `ui-primitives` + `ui-runtime`)** *(Hoàn thành ✅)*:
  - [x] Bổ sung `TapGesture` ([tap_gesture.rs](crates/ui-behaviors/src/tap_gesture.rs)) — Click / Double-Click chọn từ / Triple-Click chọn dòng / Long-Press thuần Sans-I/O (0 deps) trong `ui-behaviors` (tổng **29 modules, 0 runtime deps**)
  - [x] Nâng cấp `TextBuffer` ([text_editing.rs](crates/ui-behaviors/src/text_editing.rs), 0 deps): click & kéo chuột đặt con trỏ / bôi đen (`set_cursor_at`, `extend_selection_to`, `select_word_at`, `select_line_at`), **`ArrowUp` / `ArrowDown` giữ `preferred_column`**, `PageUp` / `PageDown`, `Ctrl+Home`/`End`, xóa tới đầu/cuối dòng (`delete_to_line_start`/`end`), và **UAX #29 Grapheme Cluster** đầy đủ (emoji ZWJ `👨‍👩‍👧‍👦`, cờ quốc gia `🇻🇳`, dấu tiếng Việt NFD/NFC, `CRLF`)
  - [x] **Auto-Scroll Caret (`ensure_caret_visible` & `TextInput::ensure_caret_visible_in`)**: tự dịch scroll ngang (single-line) và dọc (multi-line) giữ con trỏ luôn trong vùng nhìn thấy
  - [x] **Native IME Candidate Area**: thêm `Effect::SetImeCursorArea(Rect)` nối vào `RuntimeCx` + `winit::Window::set_ime_cursor_area` (kèm helper `TestHarness::send_ime_preedit`/`send_ime_commit`/`paste`/`cx`)
  - [x] Nâng cấp `TextInput`/`TextArea`/`Editable` (double/triple-click, drag-select theo ký tự/từ/dòng, Caret Blink xác định theo `TimerId`) & hàm `paint_text_editor` ([text_metrics.rs](crates/ui-runtime/src/text_metrics.rs)) vẽ **Selection Highlight**, **IME Preedit Underline**, và **Caret nhấp nháy chỉ damage đúng dải ~2px (`<= 320 px²`) khớp 100.00% bit-for-bit trên cả CPU & GPU**
- [x] **Pha 8.4 — Large-Document Rope Engine & Benchmark Đối Đầu GPUI** *(Hoàn thành ✅)*:
  - [x] **B-Tree `Rope` Buffer** ([rope.rs](crates/ui-behaviors/src/rope.rs), thuần Rust **0 deps** — tổng **30 modules** `ui-behaviors`): chỉnh sửa $O(\log N)$ (`~930 ns`) mượt trên tài liệu **100.000+ dòng / 5–10+ MB**
  - [x] **`CodeEditor` Primitive #52** ([code_editor.rs](crates/ui-primitives/src/code_editor.rs)): **Multi-Cursor** đồng thời (tự gộp con trỏ chồng lấn), **Undo/Redo $O(\log N)$** dạng bản vá gọn, **Soft Wrap**, **Line Numbers**, **Virtual Viewport $O(1)$**, Auto-Semantics WAI-ARIA 1.2 (0 vi phạm), và hàm vẽ `paint_virtual_code_lines` trong `ui-runtime`
  - [x] **Syntax Highlighting Hook tách rời parser** (`SyntaxHighlighter` trait + `RustSyntaxHighlighter` 0 deps tích hợp sẵn; sẵn sàng cắm `tree-sitter` hoặc lexer bất kỳ → phát `&[TextRun]` vào `TextEngine`)
  - [x] **Benchmark đối đầu trực diện `gpui-ce 0.3.0`** (100.000 dòng Rust `1280×720`): **Typing nhanh hơn `6.3×` (CPU `226.9 µs`) / `4.0×` (GPU `355.6 µs`), Caret Blink nhanh hơn `14.4×` (CPU `103.3 µs`, chỉ damage `100 px²`) / `4.7×` (GPU `319.0 µs`), Scroll GPU nhanh hơn `1.6×` (`859.0 µs`)** tại [docs/benchmarks-text-vs-gpui.md](docs/benchmarks-text-vs-gpui.md) + bổ sung tab **RichText & Editor (100k)** (tổng **48 tab** phủ **52 primitives**) trong [examples/studio](examples/studio)

---

### Wave 9 — Desktop Engine Tầng 1 Toàn Diện & MCP Multimodal/HTTP *(Hoàn thành ✅ — Pha 9.1 → 9.6)*

> **Kiến trúc phẳng thân thiện AI:** Mọi module mới của `uicraft-runtime` đều giữ phẳng trực tiếp trong `crates/uicraft-runtime/src/` (`layout.rs`, `gpu_blur.rs`, `blur.wgsl`, `path.rs`, `gpu_path.rs`, `svg.rs`, `gpu_shader.rs`, `window.rs`, `dialog.rs`, `tray.rs`, `png.rs`), giữ nguyên **4 crate lõi độc lập** và toàn bộ ngân sách dependency (`0/0`, `1/1`, `3/3`).

- [x] **Pha 9.1 — `BackdropBlur` (Glassmorphism GPU + CPU) & CSS Grid Ergonomics (`layout.rs`, `gpu_blur.rs`, `blur.wgsl`):**
  - [x] `DrawCmd::BackdropBlur` + `PaintCx::backdrop_blur` + `BoxStyle::backdrop_blur` + JSON/TOML `backdrop_blur`/`backdrop_tint` — dual-pass separable Gaussian trên GPU (`wgpu` lazy 0 VRAM khi chưa dùng) & 3-pass box blur trên CPU, khớp **100.00% bit-for-bit** với Partial Damage (tự nới rộng halo damage)
  - [x] Bộ helper CSS Grid 0 dep bọc `taffy 0.15` (`GridTrack`, `grid_layout`, `grid_columns`, `grid_item`, `grid_place`, `flex_row`, `flex_col`, `flex_center`)
- [x] **Pha 9.2 — 2D Vector `Path`, 0-dep `SvgIcon` & Opt-in `svg-full` (`usvg 0.49` + `resvg 0.49`):**
  - [x] `VectorPath` / `VectorPathBuilder` + full W3C SVG `d="..."` parser (gồm cả Arc `A/a`, `NonZero`/`EvenOdd`, nét đứt Bézier, caps/joins) + bounded LRU `GpuVectorCache` upload vào `ImageAtlas` (`DrawCmd::FillPath`, `DrawCmd::StrokePath`, `DrawCmd::DrawSvg`), kiểm chứng 100.00% pixel-exact partial damage cả CPU & GPU
  - [x] 0-dep `SvgIcon::parse` (Lucide/Geist/Heroicons) mặc định + opt-in feature `svg-full` cung cấp `SvgDocument` đầy đủ gradient/`clipPath`/filter qua `usvg 0.49` + `resvg 0.49`
- [x] **Pha 9.3 — Custom WGSL GPU Shaders Escape Hatch (`gpu_shader.rs`):**
  - [x] `DrawCmd::CustomShader` + `PaintCx::draw_custom_shader` với pipeline cache theo `shader_id`, WGSL prelude chuẩn (`CustomIn` + `sys.user_data[0..16]`), tự áp SDF rounded mask + clip + scissor partial damage trên GPU và `fallback_color` trên CPU
- [x] **Pha 9.4 — Multi-Window Desktop Engine (`window.rs`) & Multi-Window `TestHarness`:**
  - [x] `WindowId`, `WindowInfo`, `WindowManager`, `RuntimeCx::open_window`/`close_window`/`focus_window`, hook `App::*_window` (0 breaking change), chia sẻ `TextEngine` & `OsClipboard` xuyên suốt mọi cửa sổ, và kiểm thử đa cửa sổ headless đầy đủ trên `TestHarness`
- [x] **Pha 9.5 — Opt-in Native Dialogs (`dialog.rs`) & System Tray / Menubar (`tray.rs`):**
  - [x] Kiểu độc lập OS + `MockDialogProvider` & `TrayController` (tích hợp `EventProxy::wake`) luôn dùng được ở headless/CI + feature opt-in `native-dialogs` (`rfd 0.17` thuần Rust `xdg-portal`) và `tray` (`tray-icon 0.25` thuần Rust `ksni` D-Bus — 0 GTK/libxdo)
- [x] **Pha 9.6 — 0-Dep PNG Screenshot (`png.rs`), MCP `take_screenshot` + MCP Streamable HTTP (`mcp_http.rs`) & Studio Wave 9 Lab:**
  - [x] Bộ mã hóa PNG thuần Rust 0 dep (`encode_png_rgba`, `SoftwareRenderer::encode_png`, `GpuOffscreenRenderer::encode_png`)
  - [x] Mở rộng `uicraft-agent` (giữ nguyên **3/3 runtime deps**): `AgentTarget::capture_screenshot_png`, MCP tool #5 `take_screenshot`, và `McpHttpServer` (`POST /mcp` + `GET /health` + Bearer Auth thuần `std::net::TcpListener`) + tab **Wave 9 Engine Lab** trong [examples/studio](examples/studio)

---

### Wave 10 — Tầng 4 Component Registry Chuẩn Hóa (`65` Components, Neutral Desktop Standard) *(Hoàn thành ✅ — Pha 10.1 → 10.4)*

> **Chuẩn mặc định trung tính (0 enum variant ép buộc, 0 màu RGB chết trong code component):**
> - **Kích thước & lưới 4px (`border-box`):** `height = 32px` · `font_size = 12px` · `line_height = 16px` · `padding = 8×12px` · `radius = 8px` · `icon = 16px` · `gap = 8px` · `border = 1px` · `focus_ring = 2px/offset 2px`.
> - **Bậc tương tác nhất quán:** `Default` (`surface_elevated`) → `Hover` (`surface_hover`) → `Pressed` (`surface_active`, sáng nhẹ hơn Hover trên Dark Mode / tối nhẹ hơn trên Light Mode) → `FocusVisible` → `Disabled`.

- [x] **Pha 10.1:** Chuẩn hóa [tokens.rs](crates/uicraft-components/src/tokens.rs), 3 preset TOML (`geist-dark`, `geist-light`, `high-contrast`), và 10 component gốc (`button`, `input`, `switch`, `badge`, `card`, `dialog`, `tabs`, `select`, `command`, `code-editor`)
- [x] **Pha 10.2 (+16 → 26 components):** `checkbox`, `radio-group`, `toggle`, `toggle-group`, `slider`, `range-slider`, `textarea`, `password-input`, `number-input`, `otp-input`, `tags-input`, `field`, `editable`, `segmented-control`, `rating`, `time-field`
- [x] **Pha 10.3 (+16 → 42 components):** `alert-dialog`, `sheet`, `popover`, `tooltip`, `hover-card`, `dropdown`, `context-menu`, `menubar`, `navigation-menu`, `accordion`, `collapsible`, `toolbar`, `breadcrumb`, `pagination`, `stepper`, `toast`
- [x] **Pha 10.4 (+23 → 65 components — phủ 100% 58/58 primitives + desktop visuals):** `listbox`, `combobox`, `calendar`, `date-picker`, `date-range-picker`, `color-picker`, `data-grid`, `virtual-list`, `tree`, `scroll-area`, `resizable`, `carousel`, `sortable-list`, `kanban`, `file-drop-zone`, `progress`, `meter`, `avatar`, `separator`, `timeline`, `alert`, `kbd`, `titlebar` (hỗ trợ frameless + Wave 9 `BackdropBlur`) — toàn bộ 65/65 component được biên dịch & kiểm thử E2E trong `uicraft-cli` (`uicraft add --all`)!
