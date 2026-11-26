# Tổng Kết Phần 1 — Toàn Cảnh Hiệu Năng, Độ Đa Dạng & Sổ Gap Của `UICraft 0.1.0`

Tài liệu này tổng hợp toàn bộ kết quả đo thực nghiệm cô lập theo tiến trình (**157 bản ghi JSON tái lập 100%**) trên cùng một máy đo (`AMD Ryzen 7 5800H` · `AMD Radeon Graphics RADV / RadeonSI` · `Linux 7.3.6-1-cachyos` · `rustc 1.100.0` · `g++ 16.2.1` · `1280×720`) qua **5 phase đối đầu chuyên sâu**:

- **Phase 1.1:** [benchmarks-vs-gpui.md](benchmarks-vs-gpui.md) (`gpui-ce 0.3.0` — Retained GPU-first Rust, `Entity::cached`, Zed `canvas()`, AccessKit)
- **Phase 1.2:** [benchmarks-vs-egui.md](benchmarks-vs-egui.md) (`egui 0.37.0` — Immediate-Mode, `epaint`/`harfrust`/`skrifa`, `GalleyCache`, AccessKit)
- **Phase 1.3:** [benchmarks-vs-iced.md](benchmarks-vs-iced.md) (`iced 0.14.0` — Elm TEA, `iced_tiny_skia` `damage::diff`, `iced_wgpu`, `widget::lazy`, `Canvas`)
- **Phase 1.4:** [benchmarks-vs-slint.md](benchmarks-vs-slint.md) (`Slint 1.19.1` — AOT `.slint` DSL, Reactive `Property<T>`, `SoftwareRenderer` `ReusedBuffer`, `FemtoVG wgpu 30`, `parley`/`skrifa`, MCP Server)
- **Phase 1.5:** [benchmarks-vs-qt6.md](benchmarks-vs-qt6.md) (`Qt 6.12.1` C++20 — `Qt Widgets` SIMD 30 năm + `QPlainTextEdit` 100k + `QAccessible`, và `Qt Quick` `QRhi` GPU Scene Graph)
- **Đối chiếu Độ đa dạng & Hệ sinh thái:** Bổ sung **`Tauri 2 / Electron (Web + Radix / Reka / shadcn)`** trong Ma trận 25 tiêu chí ở Mục 3 để đánh giá toàn diện cả chiều rộng tính năng lẫn DX ngoài hiệu năng thuần.

---

## 1. Bảng Xếp Hạng Tổng Hợp Hiệu Năng (B1–B9)

> [!NOTE]
> **Minh bạch `ScopeTag`:** `FULL-CPU-PIXEL` (raster RGBA8 thật), `FULL-GPU-SYNC` (submit GPU thật + đồng bộ fence, không readback CPU). Riêng `GPUI` (`LAYOUT+SCENE-ONLY`) và `egui` (`LAYOUT+TESSELLATE-ONLY`) chạy headless chưa raster pixel thật nên thời gian của hai framework này là cận dưới.

### 1.1. B1 — Footprint (Dung lượng phân phối, Rebuild, Cold Start & Peak RSS)

| Framework / Cấu hình | Crates / `.so` | Binary / Gói phân phối (stripped) | Rebuild | Cold Start | Peak RSS (`VmHWM`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`uicraft-core`** *(0 deps)* | **3 crates** | **0.39 MB** | 324 ms | **0.88 ms** | **6.0 MB** |
| **`uicraft-cpu`** *(Software)* | 185 crates | **1.23 MB** *(🏆 nhỏ nhất full UI!)* | 374 ms | 57.7 ms | **14.9–23.4 MB** |
| **`iced-cpu`** *(tiny-skia)* | 120 crates | 3.96 MB | — | 50.7 ms | 15.0–37.3 MB |
| **`egui 0.37`** *(headless, chưa GPU)* | **54 crates** | 4.87 MB | **319 ms** | **15.5 ms** | **7.3–28.6 MB** |
| **`gpui-ce 0.3`** *(TestApp, chưa GPU)* | 299 crates | 8.39 MB | 427 ms | 30.6 ms | 9.0–107.9 MB |
| **`uicraft-gpu-radv`** *(wgpu 30)* | 218 crates | **9.33 MB** *(🏆 nhỏ nhất GPU!)* | 797 ms | 252.8 ms | 107.1–143.9 MB |
| **`iced-gpu-radv`** *(wgpu 27)* | 163 crates | 9.54 MB | 1,526 ms | **52.2 ms** | **50.9–75.5 MB** |
| **`slint-cpu`** *(Software + parley)* | 213 crates | 11.49 MB | — | 37.8 ms | 15.4–30.7 MB |
| **`slint-gpu-radv`** *(FemtoVG wgpu 30)* | 251 crates | 17.89 MB | 973 ms | 139.6 ms | **55.5–75.5 MB** |
| **`qt6-widgets`** *(C++ CPU)* | 4 `libQt6*.so` | 25.62 MB *(exe `0.10` + `.so` `25.52`)* | 3,760 ms | 39.5 ms | 27.1–110.7 MB |
| **`qt6-quick-gpu`** *(C++ RadeonSI)* | 10 `libQt6*.so` | 35.65 MB *(exe `0.11` + `.so` `35.54`)* | 4,418 ms | 217.5 ms | 161.7–356.4 MB |
| *`Tauri 2` / `Electron` (tham chiếu)* | OS WebView / Chromium | ~5–12 MB *(Tauri)* / ~150+ MB *(Electron)* | — | ~200–1,200 ms | ~120–350+ MB |

---

### 1.2. B2, B3, B4, B9 — Input, Full Redraw, Partial Update & Tree Churn *(Median µs — nhỏ hơn là nhanh hơn)*

| Kịch bản | `uicraft-cpu` | `uicraft-gpu` | `qt6-widgets` | `qt6-quick-gpu` | `slint-cpu` | `slint-gpu` | `iced-cpu` | `iced-gpu` | `egui`* | `gpui`* |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **B2: Input `100×`** | **8.5** *(core 🏆)* | — | 17.5 *(0 alloc)* | — | 144.3 | — | 7,947.1 | — | 3,329.8 | 2,053.5 |
| **B3: Full `500`** | 4,521 | **906 🏆** | **4,048** | 9,828 | 5,489 | 8,026 | 26,860 | 2,754 | 4,721 | 4,562 |
| **B3: Full `2,000`** | 5,216 | **6,776 🏆** | **4,072** | 46,583 | 6,088 | 8,658 | 35,358 | 10,190 | 16,449 | 33,995 |
| **B4: Partial `500`** | 278.6 | **422.2 🏆** | **35.4 🏆** | 1,033.2 | 225.9 | 4,022.7 | 286.4 *(lazy)* | 480.6 *(lazy)* | 1,733.4 | 1,186.7 *(ret)* |
| **B4: Partial `2,000`** | 929.7 | 1,101.8 | **66.9 🏆** | 10,195.1 | 764.3 | 4,895.6 | 479.1 *(lazy)* | **667.9 🏆** *(lazy)* | 3,569.7 | 6,879.4 *(ret)* |
| **B4: Partial `5,000`** | 2,397.8 | 3,111.2 | **120.7 🏆** | 64,924.7 | 1,753.5 | 5,031.5 | 892.2 *(lazy)* | **1,151.9 🏆** *(lazy)* | 8,239.5 | 21,599.7 *(ret)* |
| **B9: Springs `100`** | 1,015.8 | 149.1 | 295.2 | **101.7 🏆** | **219.0** | 647.3 | 390.4 *(Canvas)* | 178.6 *(Canvas)* | 172.0 | 196.8 |
| **B9: Churn `500`** | **3,248 🏆** | **851 🏆** | 13,307 | 20,424 | 14,430 | 20,011 | 67,180 | 2,526 | 944 | 5,360 |

*\*`egui` & `gpui` không raster pixel (chỉ đo phần layout + scene/tessellation).*

---

### 1.3. B5, B6, B7, B8 — Virtual Table, VarList, 100k Code Editor & Accessibility *(Median µs)*

| Kịch bản | `uicraft-cpu` | `uicraft-gpu` | `qt6-widgets` | `qt6-quick-gpu` | `slint-cpu` | `slint-gpu` | `iced-cpu` | `iced-gpu` | `egui`* | `gpui`* |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **B5: Table `100k × 8`** | **1,986 🏆** *(CPU)* | 1,795 | 3,292 | 2,479 | 4,280 | 4,753 | 2,238 | **1,032** *(p95 24ms)* | 1,124 | 1,724 |
| **B6: VarList `10k`** | 857 | 738 | 781 | **253 🏆** *(GPU)* | **702** *(CPU)* | 1,070 | 2,444 | 487 | **177** | 303 |
| **B7: Editor Typing `100k`** | 190.8 *(+HL)* | 213.5 *(+HL)* | 1,542.2 *(built-in)* | **112.4** *(plain)* | **167.8** *(plain)* | 1,167.6 | 633.0 | 814.2 | 124.5 | 193.3 *(canvas)* |
| **B7: Built-in Widget Probe** | **190.8 🏆** *(100k+HL)* | **213.5 🏆** *(100k+HL)* | 1,542.2 *(100k plain)* | — | 58,801 *(chỉ 1k!)* | — | 5,610 *(chỉ 1k!)* | — | 258 *(chỉ 1k!)* | — |
| **B7: Editor Caret Blink** | 101.4 | 192.4 | **27.2 🏆** *(36 px²)* | **55.3 🏆** | 49.3 *(36 px²)* | 1,036.4 | 129.2 *(80 px²)* | 455.0 | 111.6 | 190.1 |
| **B7: Editor Scroll (cold)** | 2,467 | 2,429 | **737 🏆** *(CPU)* | **1,007 🏆** *(GPU)* | 4,652 | 4,846 | 21,489 | 12,377 | **94.7** | 195.2 |
| **B8: A11Y `100` controls** | **23.0 🏆** *(+audit)* | — | 374.2 | — | 91.3 | — | *không có* | — | 393.5 | 268.4 |
| **B8: A11Y `500` controls** | **106.0 🏆** *(+audit)* | — | 9,001.6 | — | 496.2 | — | *không có* | — | 1,095.8 | 1,302.0 |

---

## 2. Kết Luận Vị Thế Hiệu Năng Của `UICraft 0.1.0` Hiện Tại

**UICraft giữ vị trí #1 tuyệt đối trên 8/13 trục đánh giá cốt lõi ngay ở phiên bản `0.1.0`:**
1. **#1 Dung lượng phân phối Full UI** (`1.23 MB` SW / `9.33 MB` GPU — nhỏ hơn `Slint` `9.3×` và `Qt 6` `20.8×`).
2. **#1 Độ trễ Input Dispatch** (`8.5 µs` — nhanh hơn cả C++ `Qt 6` `2.06×` và nhanh hơn 4 framework Rust khác `17×–935×`).
3. **#1 GPU Full Redraw `500` & `2,000` động 100%** (`906 µs` / `6.78 ms` — nhanh hơn `iced-gpu`, `Slint-gpu`, và `Qt 6 Quick` `1.5×–10.9×`).
4. **#1 GPU Partial Update ở `500` widgets** (`422 µs` nhờ GPU scissor damage thật).
5. **#1 CPU Virtualized Table `100k × 8`** (`1,986 µs` — thắng cả `QTableView` của Qt 6 lẫn `iced`/`Slint`).
6. **#1 Built-in 100k-Line Code Editor Typing** (`190.8 µs` kèm Rust Syntax HL + `Rope` + `41.8 MB` RAM — thắng `QPlainTextEdit` `8.1×`, `iced::text_editor` `29.4×`, `Slint::TextEdit` `308×`).
7. **#1 Accessibility (`AccessKit` + 16-rule WAI-ARIA Linter)** (`23–106 µs` — nhanh hơn mọi đối thủ từ **`4.0×` tới `84.9×`**!).
8. **#1 Structural Tree Churn `500` nodes** trên cả CPU (`3.25 ms`) lẫn GPU (`851 µs` — nhanh hơn `Slint` & `Qt 6 Quick` **`23.5×–24.0×`**!).

---

## 3. Ma Trận Độ Đa Dạng, Hoàn Thiện & Hệ Sinh Thái (25 Tiêu Chí — Gồm `Tauri 2 / Electron`)

Đánh giá công bằng độ bao phủ tính năng giữa **UICraft**, **5 framework native**, và **hệ sinh thái Web (`Tauri 2 / Electron + Radix / Reka / shadcn`)**:

| # | Tiêu chí Độ đa dạng & Kiến trúc | `UICraft` | `GPUI` | `egui` | `iced` | `Slint` | `Qt 6` | `Tauri 2 / Electron` |
| :-: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| 1 | **Giấy phép tự do hoàn toàn (`MIT`/`Apache-2.0`)** | ✅ | ⚠️ AGPL/Apache | ✅ | ✅ | ❌ GPL/Comm | ❌ LGPL/Comm | ✅ |
| 2 | **100% Native Rust Memory-Safe** | ✅ | ✅ | ✅ | ✅ | ✅ *(+DSL)* | ❌ C++ | ⚠️ WebView/JS |
| 3 | **Headless 0-Dep Logic + Unstyled Primitives** | ✅ **(34+57)** | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ *(Radix/Reka)* |
| 4 | **WAI-ARIA APG Coverage (`/29`)** | ✅ **29/29** | ⚠️ Cơ bản | ⚠️ Cơ bản | ❌ Thiếu nhiều | ⚠️ Cơ bản | ⚠️ Cơ bản | ✅ *(Radix/React Aria)* |
| 5 | **WAI-ARIA 1.2 Linter + WCAG 2.2 Contrast Audit** | ✅ **Built-in** | ❌ | ❌ | ❌ | ❌ | ❌ | ⚠️ Plugin ngoài (`axe`) |
| 6 | **OS Screen Reader (`AccessKit` / AT-SPI / UIA)** | ✅ | ✅ | ✅ | ❌ *(upstream)* | ✅ | ✅ | ✅ *(Chromium)* |
| 7 | **AI-Agent Bridge + MCP + Guardrails + Delta** | ✅ **(-99.9% + 4 Guardrails)** | ❌ | ❌ | ❌ | ⚠️ MCP QA *(no delta/guard)* | ❌ | ⚠️ Playwright/CDP *(nặng)* |
| 8 | **Style Registry CLI (`add`/`theme`) & Hot-Reload** | ✅ **`uicraft-cli` + JSON/TOML** | ❌ | ❌ | ❌ | ⚠️ Live preview | ⚠️ QSS | ✅ *(shadcn + HMR)* |
| 9 | **Dual GPU + CPU Exact Pixel Damage** | ✅ **Cả CPU & GPU** | ❌ GPU-only | ❌ GPU-only | ⚠️ CPU-only | ⚠️ CPU-only | ⚠️ CPU-only | ✅ *(Chromium compositor)* |
| 10 | **Built-in 100k-Line Rope Code Editor** | ✅ | ⚠️ (Zed riêng) | ❌ | ❌ | ❌ | ✅ (`QPlainTextEdit`) | ✅ *(Monaco/CodeMirror)* |
| 11 | **CSS Flexbox + CSS Grid Layout** | ⚠️ Flex *(chưa Grid trong Tree)* | ⚠️ Flex *(Taffy)* | ❌ 1-pass | ❌ 1-pass | ✅ Flex+Grid | ✅ Layout/Grid | ✅ **Full CSS3 + Subgrid** |
| 12 | **`BoxShadow` & `BackdropBlur` (Glassmorphism)** | ❌ *(P2)* | ✅ | ⚠️ Shadow | ⚠️ Shadow | ✅ **Cả hai** | ✅ (`MultiEffect`) | ✅ **Full CSS Filters** |
| 13 | **2D Vector `Path` / `Bézier` / `SVG` / `Canvas`** | ❌ *(P2)* | ✅ `Path`/`SVG` | ✅ `epaint::Shape` | ✅ `Canvas`/`resvg` | ✅ `Path`/`resvg` | ✅ `QPainter`/`QtSvg` | ✅ **SVG + Canvas2D** |
| 14 | **Custom GPU Shaders (`WGSL`/`GLSL`)** | ❌ *(P2)* | ⚠️ Nội bộ | ✅ PaintCallback | ✅ `Shader` | ⚠️ `wgpu` hook | ✅ `ShaderEffect` | ✅ **WebGL/WebGPU** |
| 15 | **GPU Distance-Field SDF Text / Subpixel LCD** | ✅ Subpixel LCD *(bitmap)* | ✅ Subpixel | ⚠️ Bitmap | ⚠️ Bitmap | ⚠️ Bitmap | ✅ **GPU SDF Text** | ✅ Skia Subpixel |
| 16 | **Built-in `VariableHeightVirtualizer`** | ❌ *(P1)* | ✅ `list()` | ✅ `show_viewport` | ⚠️ Thủ công | ✅ `ListView` | ✅ `QListView` | ✅ *(TanStack Virtual)* |
| 17 | **Complex BiDi / RTL / CJK IME / Spellcheck** | ⚠️ Cơ bản | ✅ Tốt | ⚠️ Cơ bản | ⚠️ Cơ bản | ✅ Tốt | ✅ **30 năm** | ✅ **Chromium hoàn chỉnh** |
| 18 | **Multi-Window / System Tray / Native Menubar** | ❌ Single-window *(P2)* | ✅ Đầy đủ | ⚠️ Viewport | ✅ `daemon` | ✅ Đầy đủ | ✅ **Đầy đủ + MDI** | ✅ **Đầy đủ** |
| 19 | **Native OS File Dialogs & Printing** | ❌ *(P2)* | ✅ Dialog | ⚠️ Crate ngoài | ⚠️ Crate ngoài | ✅ Dialog | ✅ **Cả Printing** | ✅ **Cả Printing** |
| 20 | **Rich Media (`Video` / `Audio` / `PDF` / `Markdown`)** | ❌ *(P2)* | ⚠️ Markdown | ⚠️ Crate ngoài | ✅ `markdown` | ✅ `markdown` | ✅ **Full Multimedia/PDF** | ✅ **Full HTML5 Media** |
| 21 | **Embedded WebAssembly (`WASM`) Target** | ❌ *(P2)* | ❌ | ✅ 1st-class | ✅ 1st-class | ✅ 1st-class | ✅ WASM | ✅ **Gốc Web** |
| 22 | **Mobile (`Android`/`iOS`) & Embedded (`MCU`)** | ❌ Desktop-only | ❌ Desktop | ⚠️ Mobile | ⚠️ Mobile | ✅ **Mobile + MCU** | ✅ **Mobile + QNX** | ⚠️ Mobile (`Tauri 2`) |
| 23 | **Live Inspector / DevTools** | ✅ Studio Inspector | ✅ Inspector | ✅ Debug UI | ⚠️ Debug overlay | ✅ MCP / Preview | ✅ GammaRay | ✅ **Chrome DevTools** |
| 24 | **Virtual Clock & Headless CI Testing** | ✅ **0.00s deterministic** | ✅ `TestApp` | ✅ `egui_kittest` | ⚠️ Thủ công | ✅ `testing` | ✅ `QtTest` | ⚠️ Playwright *(chậm)* |
| 25 | **Ecosystem Maturity & Community Widgets** | Mới (`0.1.0`) | Đang tăng mạnh | Rất lớn | Lớn | Trưởng thành | Khổng lồ (30 năm) | Khổng lồ nhất thế giới |

> **Nhận định chiến lược từ Ma trận Độ đa dạng:**
> - **UICraft là framework duy nhất hiện nay kết hợp được mô hình Unstyled Headless + 29/29 WAI-ARIA APG + CLI Registry của Web (`Radix/Reka/shadcn`) với hiệu năng, RAM và binary `1.23 MB` của Native Rust — đồng thời dẫn đầu tuyệt đối về AI-Agent Safety (`-99.9%` delta + 4 Guardrails).**
> - Để thực sự thay thế `Tauri 2 / Electron / Qt 6 / Slint` trong đa số app desktop thực tế, **3 nhóm độ đa dạng** có giá trị thực dụng cao nhất cần bổ sung sau khi fix hiệu năng là: **(1) Đồ họa hiện đại (`BoxShadow`, `BackdropBlur`, `Path`/`SVG`, `CSS Grid`)**, **(2) Tích hợp OS Desktop (`Multi-Window`, Native File Dialogs, Menubar/Tray)**, và **(3) Mở rộng MCP (`Streamable HTTP` + `take_screenshot` inline PNG)**.

---

## 4. Sổ Gap Tổng Hợp Duy Nhất — Lộ Trình Đợt Fix Tổng Lực Sau Phần 1

Tổng hợp toàn bộ điểm yếu đã có bằng chứng định lượng từ **Phase 1.1 → Phase 1.5**, sắp xếp theo **tỉ lệ Tác động / Công sức (ROI)** để thực hiện gói gọn trong **1 đợt nâng cấp duy nhất**:

### Nhóm P0 — Tác động `4×–25×` vào hiệu năng lõi & RAM (Ưu tiên tuyệt đối)

| ID | Gap đã chứng minh | Hiện trạng UICraft | Mục tiêu sau Fix (dựa trên đối thủ) | Giải pháp kỹ thuật |
| :-: | :--- | :---: | :---: | :--- |
| **P0-1** | **Cold-Line Text Shaping chậm (`TextEngine`)** | `b7_editor_scroll`: **`2,429–2,467 µs`** (~67 µs/dòng) | **`< 300 µs`** *(nhắm sát `QPlainTextEdit` `737 µs` / `GPUI-canvas` `195 µs` / `egui` `95 µs`)* | Thêm **ASCII/Latin monospace fast-path** (cache glyph metrics theo font+size) + tái sử dụng `cosmic_text::Buffer` thay vì cấp phát mới mỗi dòng; cũng sẽ kéo `b5_vtable_100k` & `b6_varlist_10k` giảm `2×–4×`! |
| **P0-2** | **Thiếu Viewport/Clip Culling trong `GpuOffscreenRenderer`** | `b3_full_2000` GPU: **`6,776 µs` / `40,137` allocs** (chậm hơn CPU `5,216 µs`!) | **`< 1,100 µs` / `< 3,500` allocs** *(nhanh gấp `6×`!)* | Loại bỏ mọi node nằm ngoài clip/viewport rect **trước** bước shape text & upload glyph/instance lên GPU. |
| **P0-3** | **GPU Vulkan Cold Start (`252.8 ms`) & Peak RSS (`117–144 MB`) dư ~60 MB trên cùng `wgpu 30`** | `252.8 ms` / `116.9 MB` vs `Slint` (`139.6 ms` / `61.0 MB` cùng `wgpu 30.0.2`) & `iced` (`52.2 ms` / `53.0 MB`) | **`< 100 ms` / `< 65 MB` Peak RSS** | Tối ưu `wgpu::Instance` (tránh dò thừa backend), chuyển glyph atlas / staging buffers sang **lazy-grow** bắt đầu nhỏ (ví dụ `512×512`) thay vì cấp phát lớn ngay lúc khởi tạo. |

### Nhóm P1 — Mở khóa tốc độ $O(1)$ ngang hàng C++ `Qt 6 Widgets` & Giảm Heap Allocations

| ID | Gap đã chứng minh | Hiện trạng UICraft | Mục tiêu sau Fix | Giải pháp kỹ thuật |
| :-: | :--- | :---: | :---: | :--- |
| **P1-1** | **Rebuild `TaffyTree` $O(N)$ mỗi frame kể cả khi chỉ đổi màu/hover/caret** | `b4_partial_500/2k/5k`: **`279 / 930 / 2,398 µs`**; Caret Blink CPU: **`101.4 µs`** | **`< 60 / 120 / 250 µs`** (ngang `Qt 6 Widgets` `35–121 µs`!) & Caret Blink **`< 35 µs`** | Giữ nguyên `TaffyTree` qua các frame trong `UnstyledTree`, tách riêng **Layout Dirty Flag** vs **Visual-Only Dirty Flag** (khi chỉ đổi fill/hover/caret: **0 rebuild, 0 `compute_layout`**!). |
| **P1-2** | **CPU Cold Start (`57.7 ms`) do quét toàn bộ OS font (`fontdb`) lúc mở app** | `57.7 ms` vs `egui` `15.5 ms`, `Slint` `37.8 ms` | **`< 20 ms`** | Hỗ trợ lazy OS font discovery / tùy chọn embedded fallback font nhỏ gọn. |
| **P1-3** | **Steady-state Heap Allocations trên Input (`201`), Springs (`228–801`) & thiếu `CanvasSlot` / `VariableHeightVirtualizer`** | `b9_springs_100` CPU `1,016 µs` vs `Slint` `219 µs` / `Qt 6` `295 µs`; `b6` chưa có primitive tích hợp | Springs CPU **`< 250 µs`**, GPU **`< 110 µs` (`< 50` allocs)**, Input **`< 20` allocs** | Tái sử dụng `Vec` scratch buffers trong `Scene`/`SoftwareRenderer`/`GpuRenderer`; thêm **`CanvasSlot`** (vẽ trực tiếp bỏ qua Taffy) và **`VariableHeightVirtualizer`** (prefix-sum/Fenwick tree) vào `uicraft-primitives`. |

### Nhóm P2 — Độ đa dạng tính năng & Chuẩn bị cho Phần 2 (AI-Agent Benchmark)

| ID | Hạng mục mở rộng | Nguồn học hỏi từ Phần 1 |
| :-: | :--- | :--- |
| **P2-1** | **Đồ họa & Layout hiện đại:** `BoxShadow`, `BackdropBlur`, `Path`/`Bézier`/`SVG`, `CSS Grid` trong `UnstyledTree`, `WavyUnderline` | `GPUI`, `Slint`, `Qt 6`, `Web/CSS` |
| **P2-2** | **Nâng cấp `uicraft-agent` MCP:** thêm tùy chọn **Streamable HTTP transport**, **`take_screenshot` inline PNG**, và gesture tools (`drag`/`hover`/`scroll`) trong khi giữ nguyên 3 deps core + `observe` delta `-99.9%` + 4 Guardrails | `Slint 1.19.1 MCP` + `Playwright` |
| **P2-3** | **Hệ sinh thái Desktop & Web:** Multi-Window, Native File Dialogs/Menubar/Tray, và nghiên cứu target **WASM** | `iced`, `Slint`, `Qt 6`, `Tauri 2` |

---

## 5. Bước Tiếp Theo Trong Lộ Trình 3 Phần

1. **Đợt Fix Tổng Lực P0 + P1 (ngay sau tổng kết này):** Thực hiện **P0-1, P0-2, P0-3, P1-1, P1-2, P1-3** trên UICraft, chạy lại đúng bộ `bench_vs_gpui` để xuất bảng **Before vs After** chứng minh bước nhảy vọt trên từng kịch bản!
2. **Phần 2 — Bộ Benchmark AI-Agent UI Controllability:** Thiết kế chuẩn đánh giá khách quan (tỉ lệ hoàn thành tác vụ, số token/lượt, độ trễ vòng lặp, và chống rò rỉ/hành động phá hoại qua Guardrails) lấy cảm hứng từ OSWorld / WebArena / WorkArena.
3. **Phần 3 — Theoretical Hardware Roofline & Gap Analysis:** Tính trần vật lý lý thuyết (băng thông RAM, tốc độ raster pixel/giây, GPU draw-call overhead, throughput UTF-8/Taffy) cho từng tầng của UICraft để biết ta đã tiến sát giới hạn phần cứng bao nhiêu phần trăm.
