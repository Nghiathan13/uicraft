# Phase 1.2 — Benchmark Đối Đầu Toàn Diện: `UICraft 0.1.0` vs `egui 0.37.0`

Báo cáo này thuộc **Phần 1 — Phase 1.2** của chiến dịch đánh giá đa framework công bằng, so sánh trực diện **`UICraft` (CPU `tiny-skia` & GPU Vulkan `wgpu`)** với **`egui 0.37.0`** (`epaint 0.37.0` dùng stack text đời mới **`harfrust 0.12` + `skrifa 0.44` + `vello_cpu 0.2` + `GalleyCache`**) trên đầy đủ **10 kịch bản (B1–B10)** — bao gồm các sân nhà mạnh nhất của `egui` (*100% Dynamic Mutation*, *Tree Churn*, *`ScrollArea::show_rows`/`show_viewport`*, *`Painter` + `GalleyCache`*, *Footprint*).

> [!IMPORTANT]
> **Minh bạch tuyệt đối (`ScopeTag`):**
> - Mọi bài đo chạy trên **tiến trình OS độc lập** (`--release`, `1280×720`) qua [bench_vs_egui.rs](../benchmarks/compare-frameworks/bench-suite/src/bin/bench_vs_egui.rs) tích hợp `CountingAllocator` (`allocs/iter`, `bytes/iter`) + đo `VmHWM` thật từ `/proc/self/status`.
> - Dữ liệu thô tái lập 100%: [phase1_2_egui.json](../benchmarks/compare-frameworks/results/phase1_2_egui.json) (đối chiếu cùng máy với baseline UICraft tại [phase1_1_gpui.json](../benchmarks/compare-frameworks/results/phase1_1_gpui.json)).
> - Lưu ý `ScopeTag`: **`egui`** dừng ở **`LAYOUT+TESSELLATE-ONLY`** (xuất mảng tam giác `ClippedPrimitive`, chưa raster pixel GPU/CPU); **`uicraft-cpu`** là **`FULL-CPU-PIXEL`** (raster RGBA8 thật); **`uicraft-gpu-radv`** là **`FULL-GPU-SYNC`** (vẽ xong pixel trên GPU Vulkan thật).

**Lệnh tái lập Phase 1.2:**
```bash
cd benchmarks/compare-frameworks
python3 run_phase1_2_egui.py
```

**Môi trường đo:** `AMD Ryzen 7 5800H` · `AMD Radeon Graphics (RADV Vulkan)` · `Linux 7.3.6-1-cachyos x86_64` · `rustc 1.100.0` · Viewport `1280×720`.

---

## 1. B1 — Footprint: Dependencies, Binary Size, Rebuild & Cold Start *(Sân nhà `egui`!)*

| Cấu hình | Unique Crates | Binary (raw / stripped) | Incremental Rebuild | Cold Start (median) | Peak RSS (`VmHWM`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`uicraft-core`** (`behaviors` + `primitives`) | **3** *(0 deps ngoài)* | **0.52 MB / 0.39 MB** | 323.5 ms | **0.88 ms** | **6.0 MB** |
| **`uicraft-cpu`** (`runtime` Software-only) | 185 *(tắt `gpu`)* | **1.71 MB / 1.23 MB** | 374.0 ms | 57.7 ms *(quét OS fonts)* | 14.9–23.4 MB |
| **`uicraft-gpu-radv`** (`wgpu` + AMD RADV) | 218 | 12.11 MB / 9.33 MB | 797.4 ms | 252.8 ms *(khởi tạo Vulkan)* | 113.9–136.9 MB |
| **`egui 0.37.0`** *(headless, chưa gồm `eframe`/GPU)* | **54** | 6.02 MB / 4.87 MB | **318.9 ms** | **15.5 ms** *(font nhúng sẵn)* | **7.3–28.6 MB** *(chưa mở GPU)* |

> **Phát hiện từ B1:** `uicraft-cpu` có binary stripped **nhỏ hơn `egui` gấp `4.0×`** (`1.23 MB` vs `4.87 MB` — vì `egui` nhúng sẵn `epaint_default_fonts`), nhưng đổi lại `egui` **khởi động lạnh nhanh hơn `3.7×`** (`15.5 ms` vs `57.7 ms`) vì không mất ~40 ms quét toàn bộ font hệ điều hành qua `fontdb` lúc mở app!

---

## 2. B2 — Input & Shortcut Dispatch (`100×`)

| Kịch bản (100 lần) | `uicraft-core` (`LOGIC-ONLY`) | `egui 0.37` (`IMMEDIATE-RUN-UI`) | Tỉ lệ tốc độ | Heap Allocs / iter |
| :--- | :---: | :---: | :---: | :---: |
| **100 × `ArrowDown` trên List 100 mục** | **8.5 µs** *(p95: 8.6 µs)* | 3,329.8 µs *(p95: 3,672.3 µs)* | **UICraft nhanh hơn `391.9×`** | `201` vs `20,155` (**-99.0%**) |
| **100 × Shortcut (`g → d` vs `Ctrl+K`)** | **6.1 µs** *(p95: 6.2 µs)* | 206.6 µs *(p95: 266.0 µs)* | **UICraft nhanh hơn `33.9×`** | `400` vs `1,808` (**-77.9%**) |

---

## 3. B3 — Dashboard Full Redraw (`500` & `2,000` Widgets, 100% Dynamic Mutation)

Kịch bản đổi **100% nhãn & màu của toàn bộ widget mỗi frame** (sân nhà của immediate-mode khi `DamageTracker` không còn lợi thế partial):

| Quy mô | Target (`ScopeTag`) | Median | p95 | p99 | Allocs / frame | Peak RSS | So sánh |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **500 widgets** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **906.0 µs** | **1,099.6 µs** | 7,726.4 µs | **2,643** | 115.9 MB | **🏆 Nhanh hơn `egui` `5.2×`** *(đã vẽ pixel GPU thật!)* |
| **500 widgets** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **4,521.1 µs** | **5,089.7 µs** | 9,482.9 µs | 5,089 | 15.3 MB | **Nhỉnh hơn `egui` (`4,720.6 µs`) chỉ bằng CPU!** |
| **500 widgets** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 4,720.6 µs | 5,181.8 µs | 5,653.3 µs | 16,940 | **13.0 MB** | Tốn **6.4×** allocs hơn `uicraft-gpu` |
| **2,000 widgets** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **5,215.7 µs** | **6,065.3 µs** | **8,594.9 µs** | **7,437** | **18.4 MB** | **🏆 Nhanh hơn `egui` `3.15×`, ít alloc hơn `9.2×`, ít RAM hơn!** |
| **2,000 widgets** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **6,776.3 µs** | 8,477.0 µs | 22,260.1 µs | 40,137 | 127.9 MB | **Nhanh hơn `egui` `2.4×`** *(chưa clip-cull!)* |
| **2,000 widgets** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 16,449.2 µs | 17,969.5 µs | 20,054.7 µs | 68,456 | 22.7 MB | Đốt `24.4 MB` heap/frame khi 2,000 chữ thay đổi |

---

## 4. B4 — Partial Single-Widget Update (`500` · `2,000` · `5,000` Widgets — Sân nhà UICraft!)

Đổi hover/fill **đúng 1 nút duy nhất** — đối chiếu Exact Pixel Damage (`4,320 px²` = `0.47%` màn hình) với độ dốc tuyến tính $O(N)$ của Immediate-Mode `egui`:

| Số Widgets | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | So với `egui` |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **500** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **278.6 µs** | **290.8 µs** | **1,132** | 15.0 MB | **🏆 Nhanh hơn `egui` `6.2×`, ít alloc hơn `3.8×`** |
| **500** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **422.2 µs** | 1,206.3 µs | 1,545 | 114.0 MB | **Nhanh hơn `egui` `4.1×`** |
| **500** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 1,733.4 µs | 1,911.1 µs | 4,358 | **11.5 MB** | Phải chạy lại toàn bộ 500 widget + tessellate |
| **2,000** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **929.7 µs** | **992.0 µs** | **3,007** | **17.5 MB** | **🏆 Nhanh hơn `egui` `3.8×`, ít alloc hơn `6.1×`** |
| **2,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,101.8 µs** | 1,366.5 µs | 5,409 | 122.2 MB | **Nhanh hơn `egui` `3.2×`** |
| **2,000** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 3,569.7 µs | 3,887.0 µs | 18,372 | 17.6 MB | Tốn `10.0 MB` heap/frame |
| **5,000** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **2,397.8 µs** | **3,308.0 µs** | **6,530** | **23.4 MB** | **🏆 Nhanh hơn `egui` `3.4×`, ít alloc hơn `7.4×`, ít RAM hơn!** |
| **5,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **3,111.2 µs** | 4,956.7 µs | 14,523 | 136.9 MB | **Nhanh hơn `egui` `2.6×`** |
| **5,000** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 8,239.5 µs | 9,040.4 µs | 48,633 | 28.6 MB | Tốn `21.5 MB` heap/frame |

---

## 5. B5 & B6 — Virtualized Table (`100k × 8`) & Variable-Height List (`10k`) *(Sân nhà `egui`!)*

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **B5: Table `100k × 8` active scroll** | **`egui`** (`show_rows`, `LAYOUT+TESSELLATE-ONLY`) | **1,124.0 µs** | **1,295.9 µs** | **5,293** | **8.2 MB** | **🏆 `egui` nhanh hơn `1.6×`** *(nhờ `harfrust` cold-shaping nhanh + chưa raster pixel)* |
| **B5: Table `100k × 8` active scroll** | `uicraft-gpu-radv` (`FULL-GPU-SYNC`) | 1,794.7 µs | 3,277.1 µs | 10,123 | 119.4 MB | Đã raster pixel GPU thật |
| **B5: Table `100k × 8` active scroll** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 1,985.8 µs | 2,556.2 µs | 10,078 | 22.0 MB | Đã raster pixel CPU thật (~500 FPS) |
| **B6: Variable-Height List `10k`** | **`egui`** (`show_viewport` + `Painter`, `LAYOUT+TESSELLATE-ONLY`) | **177.3 µs** | **221.5 µs** | **656** | **8.6 MB** | **🏆 `egui` nhanh hơn `4.2×`!** (`epaint` `harfrust` shaping cực nhanh!) |
| **B6: Variable-Height List `10k`** | `uicraft-gpu-radv` (`FULL-GPU-SYNC`) | 738.1 µs | 977.4 µs | 1,906 | 118.3 MB | Đã raster GPU thật |
| **B6: Variable-Height List `10k`** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 857.3 µs | 1,010.2 µs | 1,763 | 20.8 MB | Đã raster CPU thật (~1,160 FPS) |

---

## 6. B7 — 100,000-Line Code Editor (~5.2 MB Rust UTF-8)

Đo `egui` ở **đường chạy tối ưu nhất (`Painter::galley` + `GalleyCache`)**, cộng thêm **probe widget có sẵn `egui::TextEdit::multiline`** trên chỉ 1,000 dòng (nhỏ hơn 100×) để so với `UICraft::CodeEditor` (100,000 dòng + Syntax Highlighting + `Rope`):

| Thao tác | `uicraft-cpu` (`FULL-CPU-PIXEL` + Syntax HL, 100k) | `uicraft-gpu-radv` (`FULL-GPU-SYNC` + Syntax HL, 100k) | **`egui-painter`** (`LAYOUT+TESSELLATE-ONLY`, plain, 100k) | `egui::TextEdit` có sẵn *(chỉ 1,000 dòng!)* |
| :--- | :---: | :---: | :---: | :---: |
| **Typing 1 ký tự** | 190.8 µs | 213.5 µs | **124.5 µs** *(plain, chưa raster)* | **257.6 µs** *(7.23 MB heap/phím cho chỉ 1k dòng!)* |
| **Caret Blink (`100 px²`)** | **101.4 µs** *(p95: 105 µs)* | 192.4 µs | 111.6 µs *(p95: 119 µs)* | — |
| **Scroll (cold lines)** | 2,467.0 µs | 2,429.0 µs | **94.7 µs** *(p95: 211 µs)* | — |

> **🚨 XÁC NHẬN LẦN 2 CÙNG 1 GAP P0 CỰC QUAN TRỌNG:**
> - Khi dùng widget có sẵn (`TextEdit`), `egui` không gánh nổi 100k dòng (mới 1,000 dòng đã tốn `258 µs` và `7.23 MB` alloc mỗi phím!), trong khi `UICraft::CodeEditor` tích hợp sẵn `Rope` + Multi-Cursor + Syntax HL chạy 100,000 dòng chỉ mất `191 µs` và Caret Blink **`101.4 µs`** (nhanh hơn cả `egui-painter` chưa raster!).
> - Tuy nhiên khi dùng `Painter::layout_no_wrap` trực tiếp, **`epaint 0.37` (`harfrust` + `skrifa`) định hình 36 dòng lạnh chỉ mất `94.7 µs` (`~2.6 µs/dòng`)**, nhanh gấp **`25.6×`** so với `cosmic-text` multi-run shaping hiện tại của UICraft (`2,429 µs`, `~67 µs/dòng`)! **Đây là cơ hội tối ưu `10×–20×` lớn nhất cho `TextEngine` của UICraft ở đợt fix tổng thể!**

---

## 7. B8 — Real `AccessKit` (`100` & `500` Controls) & AI-Agent Pipeline

| Quy mô | Pipeline | Median | p95 | Allocs / iter | AccessKit Nodes | So sánh |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **100 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **23.0 µs** | **29.8 µs** | **356** | 101 | **🏆 Nhanh hơn `egui` `17.1×`!** |
| **100 controls** | `egui-a11y` *(`enable_accesskit()` + `run_ui`)* | 393.5 µs | 561.5 µs | 2,514 | 213 | Không có WAI-ARIA linter |
| **500 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **106.0 µs** | **202.3 µs** | **1,704** | 501 | **🏆 Nhanh hơn `egui` `10.3×`!** |
| **500 controls** | `egui-a11y` *(`enable_accesskit()` + `run_ui`)* | 1,095.8 µs | 1,168.6 µs | 8,248 | 1,012 | Tốn **4.8×** allocs hơn UICraft |
| **500 controls** | **`uicraft-agent` `observe` delta** | **291.8 µs** | 405.0 µs | — | **`58,153 B` → `48 B` (`-99.92%`)** | Độc quyền UICraft (`egui`: *không có*) |

---

## 8. B9 — 100 Concurrent Springs & 500-Node Tree Churn *(Sân nhà `egui`!)*

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **100 Concurrent Springs** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **149.1 µs** | 1,996.4 µs | 228 | **Nhanh nhất ở median** *(đã vẽ pixel GPU thật!)* |
| **100 Concurrent Springs** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 172.0 µs | **219.8 µs** | **55** | Chỉ 55 allocs/frame nhờ tái sử dụng `Mesh` buffer! |
| **100 Concurrent Springs** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 1,015.8 µs | 1,039.2 µs | 801 | ~984 FPS thuần CPU, p99 cực ổn định (`1,049 µs`) |
| **500-Node Tree Churn** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **850.7 µs** | **1,185.9 µs** | **2,671** | **🏆 Thắng `egui` (`943.8 µs`) ngay trên sân nhà Tree Churn!** |
| **500-Node Tree Churn** | `egui` (`LAYOUT+TESSELLATE-ONLY`) | 943.8 µs | 1,337.8 µs | 4,446 | Single-pass `Placer` nhanh gấp `5.7×` GPUI (`5,360 µs`) |
| **500-Node Tree Churn** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 3,248.3 µs | 4,505.8 µs | 5,062 | Đã raster pixel CPU thật (~308 FPS) |

---

## 9. B10 — Ma trận Đối chiếu Toàn diện 20 Tiêu chí (`UICraft` vs `egui 0.37.0`)

| # | Tiêu chí | **`UICraft 0.1.0`** | **`egui 0.37.0`** | Ai mạnh hơn? |
| :-: | :--- | :--- | :--- | :---: |
| 1 | **Exact Pixel Damage (Sub-tile CPU / Scissor GPU)** | ✅ 100.00% pixel-exact (`100 px²` caret blink) | ❌ Immediate-mode vẽ lại toàn màn hình mỗi thay đổi | **UICraft** |
| 2 | **CPU Software Fallback Renderer** | ✅ `tiny-skia` (`1.23 MB` binary, vẽ RGBA8 thật) | ❌ Chỉ xuất triangle mesh (cần OpenGL/wgpu/WebGL) | **UICraft** |
| 3 | **GPU Hardware Backend** | ✅ `wgpu 30` (1-draw-call SDF instancing) | ✅ Qua `egui_wgpu` / `egui_glow` (triangle mesh) | Hòa |
| 4 | **Layout Accuracy (2-pass Flexbox vs 1-pass Cursor)** | ✅ `Taffy` chính xác ngay frame đầu (0 lag) | ⚠️ Single-pass hay bị trễ 1 frame ở căn giữa/wrap động | **UICraft** |
| 5 | **Headless 0-Dep Logic & Unstyled Separation** | ✅ 34 behaviors **0 deps** + 57 unstyled primitives + JSON/TOML hot-reload | ❌ Opinionated styled (khó tùy biến hoàn toàn như Geist/Linear) | **UICraft** |
| 6 | **WAI-ARIA APG Coverage (/29) & Linter** | ✅ **29/29 APG** + 16-rule `audit_semantics_tree()` | ⚠️ Một phần widget cơ bản; không có WAI-ARIA linter | **UICraft** |
| 7 | **AccessKit OS Accessibility** | ✅ `23–106 µs` kèm audit 0 lỗi | ✅ `393–1,096 µs` (tích hợp sẵn `egui_kittest`) | **UICraft** |
| 8 | **WCAG 2.2 Contrast Audit & OS Reduced Motion** | ✅ `meets_wcag` + `StyleSheet::audit_contrast` + `UserPreferences` | ❌ Không có contrast auditor tích hợp | **UICraft** |
| 9 | **AI-Agent Native Bridge & Guardrails** | ✅ `snapshot`/`observe` (`-99.9%`)/`query`/`act` + Guardrails + MCP | ❌ Không có | **UICraft** |
| 10 | **Built-in 100k-Line Rope Code Editor** | ✅ `CodeEditor` (`Rope` $O(\log N)$, Multi-Cursor, Syntax HL) | ❌ `TextEdit` dùng `String` phẳng (chậm trên file lớn) | **UICraft** |
| 11 | **Cold-Line Text Shaping Speed** | ⚠️ `cosmic-text` multi-run ~67 µs/dòng | ✅ `epaint` (`harfrust`+`skrifa`) **~2.6 µs/dòng!** | **`egui`** |
| 12 | **Cold Start & Crate Footprint (Full UI)** | `185` crates (SW) / `57.7 ms` cold start | **`54` crates** / **`15.5 ms` cold start** / `319 ms` rebuild | **`egui`** |
| 13 | **Binary Size (Software vs Headless)** | **`1.23 MB`** stripped (SW) / `0.39 MB` (core) | `4.87 MB` stripped (gồm default fonts) | **UICraft** |
| 14 | **100% Safe Rust (`#![forbid(unsafe_code)]`)** | ⚠️ Có `unsafe` tối thiểu ở FFI/GPU | ✅ Core `egui` 0 `unsafe` | **`egui`** |
| 15 | **WebAssembly (WASM) Support** | ⚠️ Chưa có target Web chính thức | ✅ 1st-class WASM/WebGL (`eframe`) | **`egui`** |
| 16 | **Immediate-Mode Prototyping DX** | Retained `UnstyledTree` + `define_primitive!` | ✅ Viết `if ui.button("Click").clicked()` 1 dòng | **`egui`** |
| 17 | **Vector Shapes (`Circle`/`Bézier`/`Path`/`Mesh`/`Shadow`)** | ⚠️ RoundedRect/Border/Gradient/Image/Text | ✅ Đầy đủ trong `epaint::Shape` | **`egui`** |
| 18 | **Floating Sub-Windows (`egui::Window`) & `DragValue`** | ⚠️ Có `Dialog`/`Sheet`/`NumberInput`, chưa có floating MDI window | ✅ Tích hợp sẵn kiểu Dear ImGui (mạnh cho DevTools/Game Editor) | **`egui`** |
| 19 | **2D Pan/Zoom Canvas** | ✅ `CanvasViewport` (`uicraft-behaviors::canvas`) | ✅ `egui::Scene` | Hòa |
| 20 | **Game Engine Embedding (Bevy/Macroquad/etc.)** | ⚠️ Thiết kế cho native app (`winit`+`wgpu`/`tiny-skia`) | ✅ Xuất `Mesh` thuần, nhúng dễ vào mọi game engine | **`egui`** |

---

## 10. Sổ Gap Mới Phát Hiện / Xác Nhận Thêm Từ Phase 1.2 (Cộng dồn vào Backlog Fix)

| Mức độ | Gap của UICraft | Bằng chứng từ Phase 1.2 | Ghi chú so với Phase 1.1 |
| :---: | :--- | :--- | :--- |
| **P0** *(xác nhận kép!)* | **Cold-line Text Shaping chậm gấp `~25×` so với `epaint 0.37` (`harfrust` + `skrifa`)** | `b7_editor_scroll`: `2,429 µs` vs `egui-painter` **`94.7 µs`**; `b6_varlist_10k`: `738 µs` vs `177 µs`; `b5_vtable_100k`: `1,795 µs` vs `1,124 µs` | **Ưu tiên #1 khi vào đợt tối ưu!** Thêm ASCII monospace fast-path hoặc tái sử dụng `cosmic_text::Buffer` / chuyển sang `harfrust`+`skrifa` trực tiếp |
| **P1** | **Cold Start CPU (`57.7 ms`) do quét toàn bộ OS font (`fontdb`) lúc mở app** | `b1`: `egui` khởi động `15.5 ms` nhờ font nhúng sẵn | Bổ sung tùy chọn embedded fallback font + lazy OS font scan |
| **P1** | **Heap Allocations/frame trên vòng lặp thuần hình học (`b9_springs_100`)** | `uicraft-gpu`: `228` allocs, `uicraft-cpu`: `801` allocs vs `egui`: **`55` allocs** | Tái sử dụng `Vec` buffer bên trong `Scene` / `SoftwareRenderer` / `GpuRenderer` (zero-alloc steady frame!) |
| **P2** | **Chưa có WASM target, Vector Shapes (`Bézier`/`Path`/`Circle`/`Shadow`), & Floating MDI Sub-Window** | Ma trận B10 | Phục vụ công cụ sáng tạo, biểu đồ & bản demo chạy trực tiếp trên trình duyệt |
