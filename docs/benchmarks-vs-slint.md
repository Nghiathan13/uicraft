# Phase 1.4 — Benchmark Đối Đầu Toàn Diện: `UICraft 0.1.0` vs `Slint 1.19.1`

Báo cáo này thuộc **Phần 1 — Phase 1.4** của chiến dịch đánh giá đa framework công bằng, đối đầu trực diện giữa **`UICraft 0.1.0`** và **`Slint 1.19.1`** — framework UI native bằng Rust toàn diện nhất trên thị trường hiện nay (biên dịch AOT `.slint` DSL + đồ thị `Property<T>` reactive + `parley`/`skrifa` + `SoftwareRenderer` partial dirty-region + **`FemtoVGWGPURenderer` chạy trên chính xác `wgpu 30`** giống hệt UICraft + MCP Server tích hợp sẵn!).

> [!IMPORTANT]
> **Minh bạch tuyệt đối (`ScopeTag`):**
> - **Cả CPU lẫn GPU đều đo 1-đối-1 cùng cấp độ thật 100%:**
>   - **`slint-cpu`** (`MinimalSoftwareWindow` + `SoftwareRenderer` + `RepaintBufferType::ReusedBuffer`) vs **`uicraft-cpu`** (`tiny-skia` + `DamageTracker`) → cùng **`FULL-CPU-PIXEL`** (raster pixel thật + trả về `damage_area_px` thật: `4,012 px²` cho 1 nút `118×34`, `36 px²` cho caret `2×18`!).
>   - **`slint-gpu-radv`** (`FemtoVGWGPURenderer::render_to_texture_view` trên **`wgpu 30.0.2`**) vs **`uicraft-gpu-radv`** (`wgpu 30` SDF instancing) → cùng **`FULL-GPU-SYNC`** trên cùng card AMD RADV Vulkan, không readback CPU!
>   - **`slint-a11y`** (`i-slint-backend-testing::ElementQuery` vì `AccessKitAdapter` trong `i-slint-backend-winit` yêu cầu cửa sổ winit thật) được gắn nhãn rõ **`SLINT-TESTING-A11Y`** vs **`uicraft-a11y`** (`A11Y+AUDIT+ACCESSKIT`).
> - Mọi bài đo chạy trên **tiến trình OS độc lập** (`--release`, `1280×720`) qua [bench-slint](../benchmarks/compare-frameworks/bench-slint/src/main.rs) tích hợp `CountingAllocator` + đo `VmHWM` thật từ `/proc/self/status`.
> - Dữ liệu thô tái lập 100%: [phase1_4_slint.json](../benchmarks/compare-frameworks/results/phase1_4_slint.json) (đối chiếu cùng máy với baseline UICraft tại [phase1_1_gpui.json](../benchmarks/compare-frameworks/results/phase1_1_gpui.json)).

**Lệnh tái lập Phase 1.4:**
```bash
cd benchmarks/compare-frameworks
python3 run_phase1_4_slint.py
```

**Môi trường đo:** `AMD Ryzen 7 5800H` · `AMD Radeon Graphics (RADV Vulkan)` · `Linux 7.3.6-1-cachyos x86_64` · `rustc 1.100.0` · Viewport `1280×720`.

---

## 1. B1 — Footprint: Dependencies, Binary Size, Rebuild & Cold Start

| Cấu hình | Unique Crates | Binary (raw / stripped) | Incremental Rebuild | Cold Start (median) | Cold Peak RSS (`VmHWM`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`uicraft-core`** (`behaviors` + `primitives`) | **3** *(0 deps ngoài)* | **0.52 MB / 0.39 MB** | **323.5 ms** | **0.88 ms** | **6.0 MB** |
| **`uicraft-cpu`** (`runtime` Software-only) | **185** | **1.71 MB / 1.23 MB** | **374.0 ms** | 57.7 ms | **14.9–23.4 MB** |
| **`slint-cpu`** (`SoftwareRenderer` + `parley` + `std-widgets`) | 213 | 14.28 MB / 11.49 MB | — | **37.8 ms** | 17.7 MB |
| **`uicraft-gpu-radv`** (`wgpu 30` + AMD RADV) | **218** | **12.11 MB / 9.33 MB** | **797.4 ms** | 252.8 ms | 116.9 MB |
| **`slint-gpu-radv`** (`FemtoVG wgpu 30` + AMD RADV) | 251 | 22.88 MB / 17.89 MB | 973.4 ms | **139.6 ms** | **61.0 MB** |

> **🔥 BẰNG CHỨNG VÀNG TỪ B1:**
> - **Kích thước binary:** `uicraft-cpu` stripped **nhỏ hơn `slint-cpu` gấp `9.34×`** (`1.23 MB` vs `11.49 MB`) và `uicraft-gpu` **nhỏ hơn `slint-gpu` `1.92×`** (`9.33 MB` vs `17.89 MB`), kèm incremental rebuild nhanh hơn `1.22×` (vì Slint phải biên dịch thêm mã nguồn `.slint` + `parley`/`icu`/`resvg`).
> - **🚨 Xác nhận dứt điểm nguyên nhân Gap P0 GPU RAM:** Cả hai cùng dùng **`wgpu 30.0.2`** trên cùng driver AMD RADV, nhưng `slint-gpu-radv` chỉ tốn **`55.5–75.5 MB` Peak RSS** (so với UICraft `107.1–143.9 MB`) và khởi động nhanh hơn `1.81×` (`139.6 ms` vs `252.8 ms`). Điều này chứng minh **100% khoảng dư `~60 MB` RAM không phải do `wgpu 30`**, mà nằm ngay trong cách khởi tạo device/atlas/buffer của `uicraft-runtime`!

---

## 2. B2 — Input Dispatch (`100× ArrowDown` trên List 100 mục)

| Pipeline (`ScopeTag`) | Median | p95 | p99 | Heap Allocs / iter | Peak RSS | So sánh |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **`uicraft-core`** (`LOGIC-ONLY`) | **8.5 µs** | **8.6 µs** | **9.0 µs** | **201** | **6.0 MB** | **🏆 Nhanh hơn `slint` `17.0×`, ít alloc hơn `10.6×` (-90.6%)!** |
| `slint 1.19.1` (`SLINT-EVENT-DISPATCH`) | 144.3 µs | 181.6 µs | 195.1 µs | 2,134 | 17.6 MB | Rất nhanh so với GPUI (`2,054 µs`), egui (`3,330 µs`), iced (`7,947 µs`) nhờ reactive `FocusScope` |

---

## 3. B3 — Dashboard Full Redraw (`500` & `2,000` Widgets, 100% Dynamic Mutation)

Đổi **100% nhãn & màu của toàn bộ widget mỗi frame** — so trực diện cùng `FULL-CPU-PIXEL` và cùng `FULL-GPU-SYNC` (`wgpu 30`):

| Quy mô | Target (`ScopeTag`) | Median | p95 | p99 | Allocs / frame | Peak RSS | So sánh 1-đối-1 |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **500** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **906.0 µs** | **1,099.6 µs** | **7,726.4 µs** | **2,643** | 115.9 MB | **🏆 Nhanh hơn `slint-gpu` `8.86×`, ít alloc hơn `5.0×`!** *(SDF instancing vs FemtoVG)* |
| **500** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 8,026.4 µs | 30,034.2 µs | 35,309.1 µs | 13,206 | **61.3 MB** | FemtoVG tessellation nặng khi 500 nút đổi liên tục |
| **500** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **4,521.1 µs** | **5,089.7 µs** | 9,482.9 µs | **5,089** | **15.3 MB** | **🏆 Nhanh hơn `slint-cpu` `1.21×`, ít alloc & RAM hơn!** |
| **500** | `slint-cpu` (`FULL-CPU-PIXEL`) | 5,489.2 µs | 6,041.3 µs | **6,935.4 µs** | 5,631 | 18.7 MB | — |
| **2,000** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **5,215.7 µs** | **6,065.3 µs** | 8,594.9 µs | **7,437** | **18.4 MB** | **🏆 Nhanh hơn `slint-cpu` `1.17×`, ít alloc hơn `1.3×`, ít RAM hơn!** |
| **2,000** | `slint-cpu` (`FULL-CPU-PIXEL`) | 6,088.2 µs | 6,294.9 µs | **6,371.9 µs** | 9,640 | 20.3 MB | — |
| **2,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **6,776.3 µs** | **8,477.0 µs** | 22,260.1 µs | 40,137 | 127.9 MB | **🏆 Nhanh hơn `slint-gpu` `1.28×`** *(dù UICraft GPU chưa clip-cull!)* |
| **2,000** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 8,657.5 µs | 8,978.3 µs | **10,158.4 µs** | **18,037** | **62.7 MB** | — |

---

## 4. B4 — Partial Single-Widget Update (`500` · `2,000` · `5,000` Widgets — Sân nhà Reactive của Slint!)

Đổi hover **đúng 1 nút duy nhất**: `slint-cpu` đạt vùng dirty chính xác **`4,012 px²`** (`118 × 34 px`) và `uicraft-cpu` đạt **`4,320 px²`** (kèm border):

| Quy mô | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Damage (`px²`) | Peak RSS | Nhận xét |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **500** | **`slint-cpu`** (`FULL-CPU-PIXEL`) | **225.9 µs** | **245.4 µs** | 1,545 | `4,012` | 18.7 MB | **🏆 Nhanh hơn `uicraft-cpu` `1.23×`** *(O(1) `VecModel::set_row_data`)* |
| **500** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 278.6 µs | 290.8 µs | **1,132** | `4,320` | **14.9 MB** | **Ít alloc hơn `1.37×` và ít RAM hơn!** |
| **500** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **422.2 µs** | **1,206.3 µs** | **1,545** | `4,320` | 114.0 MB | **🏆 Đè bẹp `slint-gpu` gấp `9.53×` (`5.7×` ít alloc hơn)!** |
| **500** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 4,022.7 µs | 4,737.7 µs | 8,830 | `921,600` *(full)* | **61.1 MB** | `FemtoVGWGPURenderer` chưa có GPU scissor damage |
| **2,000** | **`slint-cpu`** (`FULL-CPU-PIXEL`) | **764.3 µs** | **785.7 µs** | 4,850 | `4,012` | 20.0 MB | **🏆 Nhanh hơn `uicraft-cpu` `1.22×`** |
| **2,000** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 929.7 µs | 992.0 µs | **3,007** | `4,320` | **17.5 MB** | **Ít alloc hơn `1.61×` và ít RAM hơn!** |
| **2,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,101.8 µs** | **1,366.5 µs** | **5,409** | `4,320` | 122.2 MB | **🏆 Nhanh hơn `slint-gpu` gấp `4.44×`!** |
| **2,000** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 4,895.6 µs | 5,068.4 µs | 12,465 | `921,600` | **62.6 MB** | — |
| **5,000** | **`slint-cpu`** (`FULL-CPU-PIXEL`) | **1,753.5 µs** | **1,810.0 µs** | 11,645 | `4,012` | **22.8 MB** | **🏆 Nhanh hơn `uicraft-cpu` `1.37×`** *(chưa vượt nổi `iced-lazy` `892 µs` vì Slint vẫn quét item tree để tính dirty region)* |
| **5,000** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 2,397.8 µs | 3,308.0 µs | **6,530** | `4,320` | 23.4 MB | **Ít alloc hơn `1.78×`** |
| **5,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **3,111.2 µs** | **4,956.7 µs** | **14,523** | `4,320` | 136.9 MB | **🏆 Nhanh hơn `slint-gpu` `1.62×`!** |
| **5,000** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 5,031.5 µs | 5,864.7 µs | 19,971 | `921,600` | **64.7 MB** | — |

---

## 5. B5 & B6 — Virtualized Table (`100k × 8`) & Variable-Height List (`10k`) *(Sân nhà `ListView` + Zero-Copy `Model` của Slint!)*

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **B5: Table `100k × 8` CPU** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **1,985.8 µs** | **2,556.2 µs** | 10,078 | 22.0 MB | **🏆 `uicraft-cpu` nhanh hơn `slint-cpu` `2.16×`!** |
| **B5: Table `100k × 8` CPU** | `slint-cpu` (`FULL-CPU-PIXEL`) | 4,280.2 µs | 4,417.4 µs | **4,033** | **19.3 MB** | Ít allocs hơn nhưng `ListView` 8 cột/hàng raster chậm hơn |
| **B5: Table `100k × 8` GPU** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,794.7 µs** | **3,277.1 µs** | 10,123 | 119.4 MB | **🏆 `uicraft-gpu` nhanh hơn `slint-gpu` `2.65×`!** |
| **B5: Table `100k × 8` GPU** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 4,753.0 µs | 4,888.2 µs | **6,840** | **75.5 MB** | — |
| **B6: VarList `10k` CPU** | **`slint-cpu`** (`FULL-CPU-PIXEL`) | **701.7 µs** | **889.7 µs** | **460** | **18.8 MB** | **🏆 `slint-cpu` nhanh hơn `1.22×`, ít alloc hơn `3.8×`!** (`ListView` + zero-copy `Model`) |
| **B6: VarList `10k` CPU** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 857.3 µs | 1,010.2 µs | 1,763 | 20.8 MB | ~1,166 FPS thuần CPU |
| **B6: VarList `10k` GPU** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **738.1 µs** | **977.4 µs** | **1,906** | 118.3 MB | **🏆 `uicraft-gpu` nhanh hơn `1.45×`, p95 mượt hơn `24.7×`!** |
| **B6: VarList `10k` GPU** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 1,069.9 µs | 24,134.7 µs | 3,517 | **60.2 MB** | p95 giật `24.1 ms` |

---

## 6. B7 — 100,000-Line Code Editor (~5.2 MB Rust UTF-8) + Probe `slint::TextEdit` 1k Dòng

| Thao tác | `uicraft-cpu` (`FULL-CPU-PIXEL` + Syntax HL, 100k) | `slint-cpu` (`FULL-CPU-PIXEL`, plain, 100k) | `uicraft-gpu-radv` (`FULL-GPU-SYNC` + Syntax HL, 100k) | `slint-gpu-radv` (`FULL-GPU-SYNC`, plain, 100k) | `slint::TextEdit` có sẵn *(chỉ 1,000 dòng!)* |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Typing 1 ký tự** | 190.8 µs | **167.8 µs** *(plain, O(1) 1 dòng)* | **213.5 µs** *(🏆 `5.47×` nhanh hơn!)* | 1,167.6 µs | **58,800.9 µs** *(chậm hơn **`308×`** dù ít dòng hơn 100×!)* |
| **Caret Blink** | 101.4 µs *(`100 px²`)* | **49.3 µs** *(`36 px²`, 🏆 `2.06×`!)* | **192.4 µs** *(🏆 `5.39×` nhanh hơn!)* | 1,036.4 µs *(full redraw)* | — |
| **Scroll (cold lines)** | **2,467.0 µs** *(🏆 `1.89×` nhanh hơn!)* | 4,652.1 µs *(`parley`+`skrifa`)* | **2,429.0 µs** *(🏆 `1.99×` nhanh hơn!)* | 4,845.9 µs | — |

> **Nhận xét B7:**
> - **Trên GPU (`wgpu 30`)**, UICraft thắng **tuyệt đối 3/3 hạng mục (`2.0×–5.5×` nhanh hơn)** nhờ SDF instancing + GPU scissor damage!
> - **Trên CPU**, Slint thể hiện đúng uy lực của reactive `Property<bool>` + `ReusedBuffer` ở **Caret Blink (`49.3 µs` / `36 px²`)**, nhưng khi cuộn dòng lạnh **UICraft (`2,467 µs`) lại nhanh gần gấp đôi Slint (`4,652 µs`)**, và widget **`slint::TextEdit` có sẵn ở chỉ 1,000 dòng tốn tới `58.8 ms`/phím** (~17 FPS, chậm hơn `UICraft::CodeEditor` 100k dòng tới **`308×`**!).

---

## 7. B8 — Accessibility (`100` & `500` Controls) & So sánh MCP Server Gốc

| Quy mô | Pipeline (`ScopeTag`) | Median | p95 | Allocs / iter | Nodes | So sánh |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **100 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **23.0 µs** | **29.8 µs** | **356** | 101 | **🏆 Nhanh hơn `slint-a11y` `3.97×`, ít alloc hơn `2.5×`!** |
| **100 controls** | `slint-a11y` *(`ElementQuery` traversal, `SLINT-TESTING-A11Y`)* | 91.3 µs | 94.7 µs | 898 | 100 | Chưa tính WAI-ARIA audit hay `AccessKitAdapter` |
| **500 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **106.0 µs** | **202.3 µs** | **1,704** | 501 | **🏆 Nhanh hơn `slint-a11y` `4.68×`, ít alloc hơn `2.6×`!** |
| **500 controls** | `slint-a11y` *(`ElementQuery` traversal, `SLINT-TESTING-A11Y`)* | 496.2 µs | 516.5 µs | 4,401 | 500 | — |
| **500 controls** | **`uicraft-agent` `observe` delta** | **291.8 µs** | 405.0 µs | — | **`58,153 B` → `48 B` (`-99.92%`)** | **Độc quyền UICraft** (Slint MCP chưa có incremental delta!) |

**Đối chiếu Kiến trúc AI-Agent / MCP Server (`UICraft` vs `Slint 1.19.1` — 2 framework hiếm hoi đều có MCP gốc!):**
- **`uicraft-agent` (UICraft):** Chỉ **3 runtime deps** (`serde`, `serde_json`, `uicraft-behaviors`), JSON-RPC 2.0 stdio + CLI, **incremental `observe` delta giảm `-99.92%` payload**, **4 lớp Guardrails bảo mật** (`secret` che PIN/mật khẩu, `off_limits`, `confirm` cho hành động nguy hiểm, audit log), và **16-rule WAI-ARIA 1.2 linter**.
- **`i-slint-backend-testing::mcp_server` (Slint 1.19.1):** Hướng QA/testing (kéo theo stack nặng `prost`/`pbjson`/`protox`/`async-net`/`image`), nhưng có **3 tính năng rất hay mà UICraft nên học hỏi**: (1) **Streamable HTTP transport**, (2) **`take_screenshot`** trả ảnh PNG inline cho agent xác minh thị giác, và (3) bộ tool cử chỉ chi tiết (`drag_element`, `hover_element`, `scroll_element`, `start/stop_event_recording`).

---

## 8. B9 — 100 Concurrent Springs & 500-Node Tree Churn

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **100 Springs CPU** | **`slint-cpu`** (`FULL-CPU-PIXEL`) | **219.0 µs** | **313.8 µs** | **531** | 15.4 MB | **🏆 `slint-cpu` nhanh hơn `4.64×`!** *(reactive `x`/`y` + scanline raster không qua Taffy)* |
| **100 Springs CPU** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 1,015.8 µs | 1,039.2 µs | 801 | **9.9 MB** | ~984 FPS, ít RAM hơn `1.55×` |
| **100 Springs GPU** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **149.1 µs** | 1,996.4 µs | **228** | 107.1 MB | **🏆 `uicraft-gpu` nhanh hơn `slint-gpu` `4.34×`, ít alloc hơn `8.5×`!** |
| **100 Springs GPU** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 647.3 µs | **791.7 µs** | 1,944 | **55.5 MB** | — |
| **500-Node Churn CPU** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **3,248.3 µs** | **4,505.8 µs** | **5,062** | **17.4 MB** | **🏆 `uicraft-cpu` nhanh hơn `slint-cpu` `4.44×`, ít alloc hơn `2.5×`!** |
| **500-Node Churn CPU** | `slint-cpu` (`FULL-CPU-PIXEL`) | 14,430.0 µs | 15,343.8 µs | 12,645 | 20.4 MB | Khởi tạo/hủy 500 AOT component lặp lại rất tốn kém |
| **500-Node Churn GPU** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **850.7 µs** | **1,185.9 µs** | **2,671** | 115.9 MB | **🏆 `uicraft-gpu` đè bẹp `slint-gpu` gấp `23.52×`, ít alloc hơn `9.5×`!** |
| **500-Node Churn GPU** | `slint-gpu-radv` (`FULL-GPU-SYNC`) | 20,011.2 µs | 53,019.7 µs | 25,503 | **64.2 MB** | — |

---

## 9. B10 — Ma trận Đối chiếu Toàn diện 20 Tiêu chí (`UICraft` vs `Slint 1.19.1`)

| # | Tiêu chí | **`UICraft 0.1.0`** | **`Slint 1.19.1`** | Ai mạnh hơn? |
| :-: | :--- | :--- | :--- | :---: |
| 1 | **Giấy phép (License)** | ✅ **100% `MIT OR Apache-2.0`** tự do hoàn toàn | ⚠️ **GPL-3.0** hoặc Commercial/Royalty-Free có ràng buộc | **UICraft** |
| 2 | **GPU Performance (`wgpu 30` trên AMD RADV)** | ✅ **Thắng 100% kịch bản GPU (`1.3×–23.5×` nhanh hơn!)** | ⚠️ `FemtoVG` nặng ở full redraw, partial & churn | **UICraft** |
| 3 | **GPU Scissor Partial Damage** | ✅ Scissor damage thật (`192 µs` caret, `422 µs` 500-card) | ❌ Vẽ lại toàn khung hình GPU (`1,036 µs` / `4,023 µs`) | **UICraft** |
| 4 | **CPU Partial Pixel Damage** | ✅ `DamageTracker` (`tiny-skia`, nhanh hơn ở full/table/scroll/churn) | ✅ `SoftwareRenderer` (`ReusedBuffer`, nhanh hơn ở partial/caret/springs) | Hòa |
| 5 | **Software & GPU Binary Size** | ✅ **`1.23 MB`** (SW) / **`9.33 MB`** (GPU) | `11.49 MB` (SW) / `17.89 MB` (GPU) | **UICraft** |
| 6 | **GPU Cold Start & Peak RSS (`wgpu 30`)** | ⚠️ `252.8 ms` / `107–144 MB` RSS | ✅ **`139.6 ms` / `55–75 MB` RSS** | **`Slint`** |
| 7 | **Reactive O(1) Partial Property Updates** | ⚠️ Rebuild `TaffyTree` mỗi frame | ✅ Đồ thị `Property<T>` + `VecModel::set_row_data` | **`Slint`** |
| 8 | **100% Pure Rust Headless & Unstyled DX** | ✅ 34 behaviors **0 deps** + 57 unstyled primitives + `define_primitive!` + JSON/TOML hot-reload | ⚠️ Bắt buộc DSL `.slint` biên dịch tĩnh; khó dựng cây động tùy biến | **UICraft** |
| 9 | **Structural Churn & Dynamic UI Trees** | ✅ Nhanh hơn **`4.4×`** (CPU) và **`23.5×`** (GPU) | ⚠️ Chậm khi bật/tắt nhánh `if` quy mô lớn | **UICraft** |
| 10 | **WAI-ARIA APG Coverage (/29) & Linter** | ✅ **29/29 APG** + 16-rule `audit_semantics_tree()` | ⚠️ Bộ `std-widgets` cơ bản; không có WAI-ARIA linter | **UICraft** |
| 11 | **Accessibility Speed (`100` & `500` controls)** | ✅ **`23–106 µs`** (kèm `audit()` + AccessKit) | `91–496 µs` (`ElementQuery` thuần) | **UICraft** |
| 12 | **WCAG 2.2 Contrast Audit & Reduced Motion** | ✅ `audit_contrast` + `UserPreferences` (`prefers-reduced-motion`) | ⚠️ Có `MotionPreference::Reduced`; không có contrast auditor | **UICraft** |
| 13 | **AI-Agent Bridge & MCP Server** | ✅ **3 deps**, **`observe` delta (`-99.9%`)**, **4 Guardrails** (`secret`/`off_limits`/`confirm`) | ✅ **16 tool Streamable HTTP + `take_screenshot` + gesture**, nhưng nặng (`prost`) & thiếu delta/guardrails | **UICraft** *(bảo mật & token)* / **`Slint`** *(HTTP & screenshot)* |
| 14 | **Built-in 100k-Line Code Editor** | ✅ `CodeEditor` (`Rope`, Multi-Cursor, Syntax HL — `191 µs`) | ❌ `TextEdit` tốn **`58,801 µs`** ở chỉ 1,000 dòng (`308×` chậm hơn!) | **UICraft** |
| 15 | **Built-in Virtualized `ListView` + Zero-Copy `Model`** | ⚠️ Có `DataGrid` fixed-height; chưa có `VariableHeightVirtualizer` | ✅ `ListView` + `Model` trait không cần nhân bản dữ liệu (`460` allocs!) | **`Slint`** |
| 16 | **Rich 2D Effects (`BoxShadow`/`BackdropBlur`/`Path`/`SVG`)** | ⚠️ RoundedRect/Border/Gradient/Image/Text | ✅ Đầy đủ `drop-shadow`, `BackdropBlur`, `Path`, `SVG` (`resvg`), `Markdown` | **`Slint`** |
| 17 | **Multi-Backend Choice** | `wgpu 30` + `tiny-skia` | `Software` (`no_std`) + `FemtoVG` (GL/wgpu) + `Skia` (Vulkan/GL/CPU) + `Vello` | **`Slint`** |
| 18 | **Multi-Platform & Embedded MCU (`#![no_std]`)** | Desktop (Linux/macOS/Windows) | Desktop + Android + iOS + WASM + LinuxKMS + **MCU STM32/ESP32** | **`Slint`** |
| 19 | **Multi-Language Bindings & Live Preview** | Rust-first + JSON/TOML Style Hot-Reload | Rust + C++ + Node.js + Python + Live Preview IDE plugin | **`Slint`** |
| 20 | **100% Safe Rust Software Renderer** | ⚠️ Có `unsafe` tối thiểu | ✅ `i-slint-renderer-software` `#![deny(unsafe_code)]` + `#![no_std]` | **`Slint`** |

---

## 10. Sổ Gap Mới Phát Hiện / Xác Nhận Thêm Từ Phase 1.4 (Cộng dồn vào Backlog Fix)

> Theo lộ trình đã thống nhất, chỉ ghi nhận bằng chứng định lượng, chưa sửa mã nguồn UICraft cho đến khi hoàn tất toàn bộ Phần 1.

| Mức độ | Gap của UICraft | Bằng chứng từ Phase 1.4 | Ghi chú tích lũy |
| :---: | :--- | :--- | :--- |
| **P0** *(xác nhận tuyệt đối trên cùng `wgpu 30`!)* | **GPU Peak RSS (`107–144 MB`) & Vulkan Cold Start (`253 ms`) cao gấp `~2×` `Slint` trên CHÍNH XÁC cùng crate `wgpu 30.0.2`!** | `b1`: `slint-gpu-radv` chỉ tốn **`61.0 MB`** RSS & **`139.6 ms`** cold start trên cùng `wgpu 30.0.2` + AMD RADV | Loại trừ hoàn toàn giả thuyết do `wgpu 30` — lỗi nằm ngay ở buffer/atlas/adapter init của `uicraft-runtime`! |
| **P1** *(xác nhận lần 3!)* | **Thiếu Visual-Only Dirty Path & Retained Layout Subtree Cache trong `UnstyledTree`** | `b4_partial` CPU: `slint-cpu` (`226 / 764 / 1,754 µs`) nhanh hơn `uicraft-cpu` (`279 / 930 / 2,398 µs`); `b7` caret blink CPU: `slint` **`49.3 µs`** vs UICraft `101.4 µs` | Thêm fast-path bỏ qua `taffy.compute_layout` khi chỉ đổi màu/caret + retained layout cache sẽ hạ `b4_partial` & `caret_blink` xuống mức sub-50 µs! |
| **P1** *(xác nhận)* | **Thiếu `VariableHeightVirtualizer` tích hợp sẵn + Direct Geometry Canvas Layer** | `b6_varlist_10k` CPU: `slint` `702 µs` (`460` allocs) vs UICraft `857 µs` (`1,763` allocs); `b9_springs_100` CPU: `slint` **`219 µs`** vs UICraft `1,016 µs` | Thiết kế `VariableHeightList` zero-copy + `CanvasSlot` không qua Taffy layout |
| **P2** *(mới cho AI-Agent / Phần 2!)* | **Nâng cấp `uicraft-agent` MCP bổ sung Streamable HTTP transport, `take_screenshot` inline PNG & gesture tools (`drag`/`hover`/`scroll`)** | `i-slint-backend-testing::mcp_server` có sẵn 16 tool Streamable HTTP + `take_screenshot` | Giữ nguyên thế mạnh 3 deps + `observe` delta `-99.9%` + 4 Guardrails, bổ sung tùy chọn HTTP + screenshot để hoàn hảo cả **text-only** lẫn **multimodal vision**! |
| **P2** *(xác nhận)* | **Thiếu `BoxShadow`, `BackdropBlur`, `Path`/`SVG` & WASM/Mobile targets** | Ma trận B10 | Roadmap đồ họa & nền tảng các wave sau |
