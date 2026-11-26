# Phase 1.1 — Benchmark Đối Đầu Toàn Diện: `UICraft 0.1.0` vs `gpui-ce 0.3.0`

Báo cáo này thuộc **Phần 1 — Phase 1.1** của chiến dịch đánh giá đa framework công bằng, so sánh trực diện **`UICraft` (CPU `tiny-skia` & GPU Vulkan `wgpu`)** với **`gpui-ce 0.3.0`** (nhánh cộng đồng của Zed GPUI) khi cho **cả hai framework chạy ở đúng phong độ tối ưu nhất** — bao gồm cả các cơ chế sở trường của GPUI như **Retained View Subtree Caching (`Entity::cached`)**, **`SharedString`**, **Zed-idiomatic `canvas() + shape_line()`**, **Variable-Height `list()`**, và **`AccessKit` thật (`set_a11y_forced(true)`)**.

> [!IMPORTANT]
> **Cam kết minh bạch (Anti-Bias Protocol):**
> - Mọi kịch bản chạy trên **tiến trình OS độc lập** (`--release`, `1280×720`) qua [bench_vs_gpui.rs](../benchmarks/compare-frameworks/bench-suite/src/bin/bench_vs_gpui.rs) tích hợp `CountingAllocator` (`allocs/iter`, `bytes/iter`) và đo `VmHWM` thật từ `/proc/self/status`.
> - Dữ liệu thô tái lập 100% lưu tại [phase1_1_gpui.json](../benchmarks/compare-frameworks/results/phase1_1_gpui.json).
> - Mọi hàng đều gắn rõ **`ScopeTag`**:
>   - `FULL-CPU-PIXEL`: Layout + HarfBuzz/FreeType shaping thật + rasterize RGBA8 trên CPU.
>   - `FULL-GPU-SYNC`: Layout + shaping thật + upload atlas + submit GPU Vulkan + đồng bộ chờ vẽ xong pixel thật.
>   - `LAYOUT+SCENE-ONLY`: `gpui-ce` `TestApp` chạy đủ `render()` + `Taffy` + `Scene::finish()` (chưa gồm driver Vulkan / raster GPU và dùng mock text metrics nhẹ).
>   - `LOGIC-ONLY` / `LOGIC+TEST-FLUSH` / `A11Y+AUDIT+ACCESSKIT`: đo logic/event/a11y thuần.

**Lệnh tái lập toàn bộ Phase 1.1:**
```bash
cd benchmarks/compare-frameworks
python3 run_phase1_1_gpui.py
```

**Môi trường đo:** `AMD Ryzen 7 5800H` · `AMD Radeon Graphics (RADV Vulkan)` & `RTX 3050` · `Linux 7.3.6-1-cachyos x86_64` · `rustc 1.100.0` · Viewport `1280×720`.

---

## 1. B1 — Footprint: Dependencies, Binary Size, Rebuild & Cold Start

| Cấu hình | Unique Crates | Binary (raw / stripped) | Incremental Rebuild | Cold Start (median) | Peak RSS (`VmHWM`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`uicraft-core`** (`behaviors` + `primitives`) | **3** *(0 deps ngoài)* | **0.52 MB / 0.39 MB** | **323.5 ms** | **0.88 ms** | **6.0 MB** *(steady)* |
| **`uicraft-cpu`** (`runtime` Software-only) | **185** *(tắt `gpu`)* | **1.71 MB / 1.23 MB** | 374.0 ms | 57.7 ms *(nạp FontSystem)* | **14.9–23.4 MB** *(500–5k widgets)* |
| **`uicraft-gpu-radv`** (`wgpu` + AMD RADV) | 218 | 12.11 MB / 9.33 MB | 797.4 ms | 252.8 ms *(khởi tạo Vulkan)* | 113.9–136.9 MB *(gồm Mesa RADV)* |
| **`uicraft-gpu-rtx`** (`wgpu` + NVIDIA RTX 3050) | 218 | 12.11 MB / 9.33 MB | 797.4 ms | 367.1 ms *(khởi tạo Nvidia)* | 165.8 MB *(gồm Nvidia ICD)* |
| **`gpui-ce 0.3.0`** (`TestApp`, chưa nạp Vulkan) | 299 | 11.22 MB / 8.39 MB | 427.2 ms | **30.6 ms** *(headless)* | 19.5–107.9 MB *(500–5k widgets)* |

---

## 2. B2 — Input & Hierarchical Shortcut/Action Dispatch (100 events)

| Kịch bản (100 lần) | `uicraft-core` (`LOGIC-ONLY`) | `gpui-ce` (`LOGIC+TEST-FLUSH`) | Tỉ lệ tốc độ | Heap Allocs / iter |
| :--- | :---: | :---: | :---: | :---: |
| **100 × `ArrowDown` trên List 100 mục** | **8.5 µs** *(p95: 8.6 µs)* | 2,053.5 µs *(p95: 2,558.7 µs)* | **UICraft nhanh hơn `241.7×`** | `201` vs `9,118` (**-97.8%**) |
| **100 × Chord `g → d` (`ShortcutRegistry` vs `KeyBinding`)** | **6.1 µs** *(p95: 6.2 µs)* | 2,333.6 µs *(p95: 2,842.8 µs)* | **UICraft nhanh hơn `383.8×`** | `400` vs `11,519` (**-96.5%**) |

---

## 3. B3 — Dashboard Full Redraw (100% Dynamic Mutation: 500 & 2,000 Widgets)

Kịch bản "khắc tinh của Partial Damage": **100% nhãn & màu của toàn bộ widget đều đổi ở mỗi frame** (cả hai bên đều dùng nhãn pre-allocated `SharedString` / `&str`).

| Quy mô | Target (`ScopeTag`) | Median | p95 | p99 | Allocs / frame | Peak RSS | So sánh |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **500 widgets** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **906.0 µs** | 1,099.6 µs | 7,726.4 µs | **2,643** | 115.9 MB | **Nhanh hơn GPUI `5.0×`** *(và vẽ pixel GPU thật!)* |
| **500 widgets** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **4,521.1 µs** | 5,089.7 µs | 9,482.9 µs | 5,089 | **15.3 MB** | Ngang/nhỉnh hơn GPUI (`4,562.5 µs`) chỉ bằng CPU! |
| **500 widgets** | `gpui` (`LAYOUT+SCENE-ONLY`) | 4,562.5 µs | 5,307.2 µs | 6,030.3 µs | 34,058 | 19.5 MB | Tốn **12.9×** allocs hơn `uicraft-gpu` |
| **2,000 widgets** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **5,215.7 µs** | 6,065.3 µs | 8,594.9 µs | **7,437** | **18.4 MB** | **Nhanh hơn GPUI `6.5×`**, ít RAM hơn `2.7×`! |
| **2,000 widgets** | `uicraft-gpu-radv` (`FULL-GPU-SYNC`) | 6,776.3 µs | 8,477.0 µs | 22,260.1 µs | 40,137 | 127.9 MB | **Nhanh hơn GPUI `5.0×`** *(lộ Gap P0: GPU chưa clip-cull 1,600 widget ngoài màn hình!)* |
| **2,000 widgets** | `gpui` (`LAYOUT+SCENE-ONLY`) | 33,995.0 µs | 37,215.3 µs | 39,995.4 µs | 138,132 | 49.1 MB | Rớt dưới 30 FPS (`34 ms`) dù chưa raster GPU |

---

## 4. B4 — Đấu trường Then Chốt: Partial Single-Widget Update (`500` · `2,000` · `5,000` Widgets)

Đối đầu trực diện giữa **UICraft Exact Pixel Damage (`4,320 px²` = `0.47%` màn hình)** và **GPUI Retained View Subtree Caching (`Entity::cached` + `cx.notify()` đúng 1 entity)**!

| Số Widgets | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | So với `gpui-retained` |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **500** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **278.6 µs** | **290.8 µs** | **1,132** | **15.0 MB** | **Nhanh hơn `4.3×`** |
| **500** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **422.2 µs** | 1,206.3 µs | 1,545 | 114.0 MB | **Nhanh hơn `2.8×`** |
| **500** | `gpui-retained` (`Entity::cached`) | 1,186.7 µs | 1,515.4 µs | 2,076 | 19.8 MB | *Nhanh hơn `gpui-naive` `2.9×`* |
| **500** | `gpui-naive` *(uncached)* | 3,452.4 µs | 5,728.5 µs | 18,238 | 19.9 MB | Baseline chưa tối ưu |
| **2,000** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **929.7 µs** | **992.0 µs** | **3,007** | **17.5 MB** | **Nhanh hơn `7.4×`, RAM ít hơn `2.7×`** |
| **2,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,101.8 µs** | 1,366.5 µs | 5,409 | 122.2 MB | **Nhanh hơn `6.2×`** |
| **2,000** | `gpui-retained` (`Entity::cached`) | 6,879.4 µs | 7,832.6 µs | 9,097 | 47.5 MB | *Nhanh hơn `gpui-naive` `3.3×`* |
| **2,000** | `gpui-naive` *(uncached)* | 22,469.0 µs | 24,276.6 µs | 76,216 | 48.9 MB | Baseline chưa tối ưu |
| **5,000** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **2,397.8 µs** | **3,308.0 µs** | **6,530** | **23.4 MB** | **Nhanh hơn `9.0×`, RAM ít hơn `4.4×`** |
| **5,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **3,111.2 µs** | 4,956.7 µs | 14,523 | 136.9 MB | **Nhanh hơn `6.9×`** |
| **5,000** | `gpui-retained` (`Entity::cached`) | 21,599.7 µs | 23,914.3 µs | 25,141 | 103.0 MB | *Mất `21.6 ms` chỉ để replay 4,999 cached views!* |
| **5,000** | `gpui-naive` *(uncached)* | 59,962.0 µs | 61,030.1 µs | 207,409 | 107.9 MB | Baseline chưa tối ưu |

> **Phát hiện quan trọng:** Ngay cả khi GPUI dùng đúng cơ chế **Retained Subtree Replay (`Entity::cached`)**, chi phí kiểm tra dependency + copy `ReplaySummary` vào `Scene` mới trên 5,000 view vẫn lên tới **`21.6 ms`** (`103 MB` RSS). Trong khi đó `uicraft-cpu` hoàn thành **tính layout + diff Exact Damage + vẽ pixel thật** chỉ trong **`2.40 ms`** (`23.4 MB` RSS — **nhanh hơn `9.0×`**)! Tuy nhiên, `2.40 ms` ở 5,000 widget của UICraft chủ yếu nằm ở bước rebuild `TaffyTree` `O(N)` — nếu UICraft bổ sung **Retained Layout Subtree Cache**, con số này hoàn toàn có thể rơi xuống dưới **`< 150 µs`**!

---

## 5. B5 & B6 — Virtualized Table (`100k × 8`) & Variable-Height List (`10k`, Sân nhà GPUI)

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **B5: Table `100k × 8` active scroll** | **`gpui`** (`uniform_list`, `LAYOUT+SCENE-ONLY`) | **1,724.1 µs** | 1,973.4 µs | 13,432 | 13.1 MB | Nhanh hơn `uicraft-gpu` ~4% nhưng **chưa raster pixel** |
| **B5: Table `100k × 8` active scroll** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,794.7 µs** | 3,277.1 µs | **10,123** | 119.4 MB | **Gần như hòa GPUI dù đã raster GPU thật + ít alloc hơn `25%`!** |
| **B5: Table `100k × 8` active scroll** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 1,985.8 µs | 2,556.2 µs | **10,078** | 22.0 MB | Thuần CPU ~500 FPS, chỉ chậm hơn GPUI scene-only 15% |
| **B6: Variable-Height List `10k`** *(Sân nhà GPUI!)* | **`gpui`** (`list()` + `ListState`, `LAYOUT+SCENE-ONLY`) | **302.9 µs** | **399.3 µs** | 1,816 | 11.4 MB | **🏆 GPUI thắng `2.4×`!** Có sẵn `ListState` SumTree chiều cao động |
| **B6: Variable-Height List `10k`** | `uicraft-gpu-radv` (`FULL-GPU-SYNC`) | 738.1 µs | 977.4 µs | 1,906 | 118.3 MB | Gồm raster GPU thật + HarfBuzz shaping dòng mới |
| **B6: Variable-Height List `10k`** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 857.3 µs | 1,010.2 µs | **1,763** | 20.8 MB | Gồm raster CPU thật (~1,160 FPS) |

---

## 6. B7 — 100,000-Line Code Editor (~5.2 MB Rust UTF-8 — Sân nhà Zed / GPUI!)

Lần đầu tiên đo GPUI ở **cả 2 đường chạy**: `gpui-div` (cây `div()` thông thường) và **`gpui-canvas` (đường chạy kiểu Zed: `canvas()` + `window.text_system().shape_line()`)**, đối đầu với `UICraft` (chạy **Rust Syntax Highlighting thật** + `Rope` + `LineLayoutCache` + Exact Damage)!

| Thao tác (100,000 dòng) | `uicraft-cpu` (`FULL-CPU-PIXEL` + Syntax HL) | `uicraft-gpu-radv` (`FULL-GPU-SYNC` + Syntax HL) | `gpui-div` (`LAYOUT+SCENE-ONLY`, plain) | **`gpui-canvas` (Zed-idiomatic, plain)** | Kết luận công bằng |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **Typing 1 ký tự + render** | **190.8 µs** *(p95: 217 µs)* | 213.5 µs *(p95: 404 µs)* | 534.3 µs | 193.3 µs *(p95: 223 µs)* | **UICraft CPU hòa/nhỉnh hơn `gpui-canvas`** dù chạy Syntax HL + vẽ pixel thật! |
| **Caret Blink (`100 px²`)** | **101.4 µs** *(p95: 105 µs)* | 192.4 µs *(p95: 215 µs)* | 743.5 µs | 190.1 µs *(p95: 206 µs)* | **🏆 UICraft CPU nhanh gấp `1.88×` `gpui-canvas`** nhờ Exact Pixel Damage `100 px²`! |
| **Scroll 100k dòng (cold lines)** | 2,467.0 µs *(p95: 2,694 µs)* | 2,429.0 µs *(p95: 2,750 µs)* | 830.8 µs | **195.2 µs** *(p95: 201 µs)* | **⚠️ GPUI thắng lớn trên cold-scroll!** *(một phần do `TestApp` mock metrics, phần còn lại lộ Gap tốc độ shaping cold-line ~67 µs/dòng của UICraft!)* |

---

## 7. B8 — Real `AccessKit` (`100` & `500` Controls) & AI-Agent Pipeline

Sửa hoàn toàn thiếu sót của báo cáo cũ: lần này **`gpui-ce 0.3.0` chạy `window.set_a11y_forced(true)` xuất đủ `102` và `502` AccessKit nodes thật**!

| Quy mô | Pipeline | Median | p95 | Allocs / iter | Output Size / Nodes | So sánh |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **100 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **23.0 µs** | **29.8 µs** | **356** | `101` AccessKit nodes | **Nhanh hơn GPUI `11.7×`!** *(kèm linter 0 lỗi)* |
| **100 controls** | `gpui-a11y` *(`window.draw()` + `a11y_tree()`)* | 268.4 µs | 323.0 µs | 1,554 | `102` AccessKit nodes | Không có WAI-ARIA linter |
| **100 controls** | **`uicraft-agent` `snapshot` / `observe` delta** | **39.4 µs / 45.5 µs** | 42.9 / 49.4 µs | — | **`11,581 B` → `48 B` (`-99.6%`)** | Độc quyền UICraft (GPUI: *không có*) |
| **500 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **106.0 µs** | **202.3 µs** | **1,704** | `501` AccessKit nodes | **Nhanh hơn GPUI `12.3×`!** |
| **500 controls** | `gpui-a11y` *(`window.draw()` + `a11y_tree()`)* | 1,302.0 µs | 1,933.9 µs | 7,491 | `502` AccessKit nodes | Tốn **4.4×** allocs hơn UICraft |
| **500 controls** | **`uicraft-agent` `snapshot` / `observe` delta** | **322.5 µs / 291.8 µs** | 368.7 / 405.0 µs | — | **`58,153 B` → `48 B` (`-99.92%`)** | Độc quyền UICraft (GPUI: *không có*) |

---

## 8. B9 — 120 FPS Animation (`100 Springs`) & Rapid Tree Churn (`500 Nodes`)

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **100 Concurrent Springs** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **149.1 µs** | 1,996.4 µs | **228** | **Nhanh nhất ở median** *(chú ý p95 spike do Vulkan sync)* |
| **100 Concurrent Springs** | `gpui` (`LAYOUT+SCENE-ONLY`) | 196.8 µs | **250.9 µs** | 351 | p95 cực mượt vì chưa đồng bộ hàng đợi GPU |
| **100 Concurrent Springs** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 1,015.8 µs | 1,039.2 µs | 801 | ~984 FPS thuần CPU, p99 chỉ `1,049 µs` cực ổn định |
| **500-Node Tree Churn** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **850.7 µs** | **1,185.9 µs** | **2,671** | **Nhanh hơn GPUI `6.3×`, ít alloc hơn `12.7×`!** |
| **500-Node Tree Churn** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **3,248.3 µs** | 4,505.8 µs | 5,062 | **Nhanh hơn GPUI `1.65×` chỉ bằng CPU!** |
| **500-Node Tree Churn** | `gpui` (`LAYOUT+SCENE-ONLY`) | 5,360.1 µs | 7,653.1 µs | 33,992 | Tốn 34k heap allocs khi đổi cấu trúc cây |

---

## 9. B10 — Ma trận Đối chiếu Toàn diện 20 Tiêu chí (`UICraft` vs `GPUI`)

| # | Tiêu chí | **`UICraft 0.1.0`** | **`gpui-ce 0.3.0`** | Ai mạnh hơn? |
| :-: | :--- | :--- | :--- | :---: |
| 1 | **Exact Pixel Damage (Sub-tile CPU / Scissor GPU)** | ✅ 100.00% pixel-exact (`100 px²` caret blink) | ❌ Full GPU viewport redraw dù view cached | **UICraft** |
| 2 | **CPU Software Fallback Renderer** | ✅ `tiny-skia` (`1.23 MB` binary, `15 MB` RSS) | ❌ GPU-only (phụ thuộc Vulkan/Metal/D3D) | **UICraft** |
| 3 | **GPU Hardware Backend** | ✅ `wgpu 30` (Vulkan/Metal/DX12) | ✅ Blade/Metal/DX11 + custom GPU | Hòa *(GPUI nhiều primitive hơn)* |
| 4 | **Retained View Subtree Caching** | ❌ Chưa có (rebuild `Taffy` O(N) trước khi diff) | ✅ `Entity::cached` + `LayoutIsland` + `ReplaySummary` | **GPUI** |
| 5 | **Headless 0-Dep Logic & Testability** | ✅ 34 behaviors **0 runtime deps** (`0.39 MB`) | ❌ Logic gắn chặt `App`/`Entity`/`Context` (299 crates) | **UICraft** |
| 6 | **Built-in WAI-ARIA APG Primitives** | ✅ **57 primitives (29/29 APG, 100% Auto-Semantics)** | ❌ Core không có (cần crate ngoài `gpui-component`) | **UICraft** |
| 7 | **WAI-ARIA 1.2 Automated Linter** | ✅ `audit_semantics_tree()` (16 quy tắc ACT) | ❌ Không có (dev tự kiểm soát thủ công) | **UICraft** |
| 8 | **AccessKit OS Accessibility** | ✅ 2 chiều (`23–106 µs` kèm audit) | ✅ 2 chiều (`268–1,302 µs`, có `synthetic_children`) | **UICraft** *(tốc độ + auto)* |
| 9 | **WCAG 2.2 Contrast Audit & OS Reduced Motion** | ✅ `meets_wcag` + `StyleSheet::audit_contrast` + `UserPreferences` | ❌ Tài liệu xác nhận không có contrast check & không tự đọc OS reduced-motion | **UICraft** |
| 10 | **AI-Agent Native Bridge & Guardrails** | ✅ `snapshot`/`observe` (`-99.9%` delta)/`query`/`act` + `secret`/`off_limits`/`confirm` + MCP | ❌ Không có | **UICraft** |
| 11 | **B-Tree Rope 100k+ Code Editor** | ✅ Tích hợp sẵn (`<1 µs` edit, Multi-Cursor, Syntax HL) | ❌ Chỉ có ở tầng app (Zed), không có sẵn trong `gpui` crate | **UICraft** |
| 12 | **Variable-Height Virtual List** | ⚠️ Phải tự viết prefix-sum (chưa có primitive sẵn) | ✅ `list()` + `ListState` SumTree tích hợp sẵn | **GPUI** |
| 13 | **Rich GPU Primitives (`Shadow`, `BackdropFilter`, `Path`/`SVG`, `WavyUnderline`)** | ⚠️ Mới có RoundedRect/Border/Gradient/Image/Text | ✅ Đầy đủ `Shadow`, `BackdropFilter`, `Path`/`SVG`, `WavyUnderline`, `PaintSurface` | **GPUI** |
| 14 | **Layout Engine (`Flexbox` + `CSS Grid` + `@container`)** | ⚠️ `Taffy` Flexbox (chưa mở `Grid` / `@container` trong `UnstyledTree`) | ✅ `Taffy` Flexbox + **CSS Grid** + **`@container` queries** | **GPUI** |
| 15 | **Style System & Hot-Reload** | ✅ `StyleSheet` JSON/TOML + live hot-reload + Geist CLI | ✅ Tailwind-like builder (compile-time, không selector stylesheet) | **UICraft** *(theming/hot-reload)* |
| 16 | **Hierarchical KeyContext + Action Dispatch** | ⚠️ `ShortcutRegistry` (chord) chưa có DOM-like capture/bubble `KeyContext` | ✅ `KeyContext` + `KeyBinding` + capture/bubble `Action` rất mạnh | **GPUI** |
| 17 | **Animation & Style Transitions** | ✅ `Tween` + `Spring` + `prefers-reduced-motion` | ✅ `Animation` + `Spring` + `StyleTransitions` + `Motion` | **GPUI** *(có StyleTransitions)* |
| 18 | **Async Executors (Foreground / Background)** | ⚠️ `EventProxy::wake(u64)` (tự quản lý thread/tokio) | ✅ `ForegroundExecutor` + `BackgroundExecutor` + deterministic `TestDispatcher` | **GPUI** |
| 19 | **Live Element Inspector & Built-in Profiler** | ⚠️ Chưa có overlay inspector trực tiếp trong cửa sổ | ✅ `Window::toggle_inspector` + `DebugFrameOverlay` + `bench_metrics` | **GPUI** |
| 20 | **Touch / Trackpad Gestures (Pinch/Pan/Swipe)** | ⚠️ `TapGesture`, `CanvasViewport`, `Sheet` swipe | ✅ `gestures.rs` đầy đủ Pinch / Pan / Swipe / LongPress | **GPUI** |

---

## 10. Sổ Gap Trung Thực của UICraft (Phát hiện Trực tiếp từ Phase 1.1)

Đây là **5 hạng mục cụ thể có số liệu thực chứng** mà UICraft đang thua hoặc thiếu so với GPUI — làm danh sách ưu tiên nâng cấp trực tiếp cho các bản phát hành tới:

| Mức độ | Gap phát hiện ở UICraft | Bằng chứng số liệu từ Phase 1.1 | Giải pháp kiến trúc đề xuất |
| :---: | :--- | :--- | :--- |
| **P0** | **GPU `GpuOffscreenRenderer` chưa clip-cull draw commands ngoài viewport trước khi shaping & upload atlas** | `b3_full_2000`: `uicraft-gpu-radv` mất **`6,776 µs` (`40,137` allocs)** — chậm hơn cả `uicraft-cpu` (`5,216 µs`, `7,437` allocs)! | Kiểm tra giao với `current_clip` & `viewport` ngay đầu vòng lặp command của `GpuRenderer` trước khi gọi `TextEngine` / upload glyph. Dự kiến giảm **4–5×** thời gian & allocs! |
| **P0** | **Cold-line Scroll Shaping trong 100k CodeEditor còn chậm (`~67 µs/dòng`)** | `b7_editor_scroll`: `2,429 µs` cho 36 dòng syntax-highlighted lạnh (so với `gpui-canvas` `195 µs`). | Thêm **ASCII monospace fast-path** & pre-cached glyph advance table cho `FontFamily::Monospace` (chỉ gọi HarfBuzz cho dòng chứa ký tự non-ASCII/tiếng Việt/ligature) → kỳ vọng giảm `2.4 ms` xuống **`< 400 µs`**! |
| **P1** | **Thiếu Variable-Height Virtualized List tích hợp sẵn** | `b6_varlist_10k`: GPUI có sẵn `list()` (`303 µs`), UICraft mới có `virtual_visible_range` cố định chiều cao. | Bổ sung `VariableHeightVirtualizer` (Fenwick / prefix-sum $O(\log N)$, 0 runtime deps) vào `uicraft-behaviors::scroll`. |
| **P1** | **Thiếu Retained Layout Subtree Memoization ở quy mô 5,000+ nodes** | `b4_partial_5000`: Dù `uicraft-cpu` (`2.40 ms`) đã nhanh gấp `9×` `gpui-retained` (`21.6 ms`), phần lớn `2.40 ms` vẫn bị đốt vào rebuild `TaffyTree` `O(N)`. | Cho phép `UnstyledTree` giữ nguyên nhánh `Taffy` / `Scene` của các subtree không đổi (dirty flag theo subtree) để đẩy 5,000-node partial update xuống **`< 200 µs`**. |
| **P2** | **Thiếu Rich GPU Primitives & DevTools của GPUI** | Ma trận B10: thiếu `BoxShadow`, `BackdropBlur`, `Path`/`SVG`, `WavyUnderline`, `CSS Grid` trong `UnstyledTree`, Live Inspector Overlay. | Bổ sung từng primitive vào `Scene` + `wgpu` shader + `tiny-skia` software parity trong các Wave đồ họa tiếp theo. |
