# Phase 1.5 — Benchmark Đối Đầu Toàn Diện: `UICraft 0.1.0` (Rust) vs `Qt 6.12.1` (C++20)

Báo cáo này thuộc **Phần 1 — Phase 1.5**, lần đầu tiên đưa **UICraft (Native Rust)** ra đối đầu trực diện 1-đối-1 với **“ông hoàng C++ Desktop 30 năm tuổi” — `Qt 6.12.1`** (`g++ 16.2.1 -O3 -std=c++20`) trên **cả hai engine trụ cột của Qt**:

- **`qt6-widgets` (`[FULL-CPU-PIXEL]`)**: `QApplication` (`QT_QPA_PLATFORM=offscreen`) + `QRasterPaintEngine` (SIMD SSE2/AVX2 30 năm tối ưu) + HarfBuzz/FreeType + `QWidget::render(&img, offset, QRegion(dirty))` partial dirty-rect thật + `QTableView`/`QListView` + **`QPlainTextEdit`** (engine của Qt Creator) + `QAccessible`.
- **`qt6-quick-gpu` (`[FULL-GPU-SYNC]`)**: `QQuickWindow` + `QQuickRenderControl` + `QRhi` OpenGL/Mesa RadeonSI trên chính card **AMD Radeon Graphics** (`QQuickRenderTarget::fromRhiRenderTarget` offscreen + `rhi->finish()`, không readback CPU, không hiện cửa sổ).

> [!IMPORTANT]
> **Minh bạch tuyệt đối (`ScopeTag` & Phân bổ C++):**
> - **Cùng thang đo 100% với Rust:** Ghi đè `operator new` / `operator new[]` toàn cục ([common.hpp](../benchmarks/compare-frameworks/bench-qt6/common.hpp), tương đương `CountingAllocator` trong Rust) + `std::chrono::steady_clock` + đọc `VmHWM` thật từ `/proc/self/status` trên tiến trình OS độc lập (`1280×720`).
> - **Minh bạch B1 liên kết động vs tĩnh:** C++ Qt 6 liên kết động nên file thực thi chỉ ~110 KB, nhưng để chạy bắt buộc phải đi kèm các thư viện chia sẻ `libQt6*.so` — báo cáo ghi rõ **cả hai** (file exe + tổng `.so` đo thật bằng `ldd`).
> - **Ghi chú backend GPU:** Máy đo chưa cài header SDK `/usr/include/vulkan/vulkan.h` (nên Qt ẩn lớp `QVulkanInstance` ở lúc biên dịch); `QQuickRenderControl` chạy thật trên GPU **AMD Radeon Graphics (Mesa 26.3.1 RadeonSI OpenGL 4.6)** qua `QRhi` + `rhi->finish()`.
> - Dữ liệu thô tái lập 100%: [phase1_5_qt6.json](../benchmarks/compare-frameworks/results/phase1_5_qt6.json) (đối chiếu cùng máy với baseline UICraft tại [phase1_1_gpui.json](../benchmarks/compare-frameworks/results/phase1_1_gpui.json)).

**Lệnh tái lập Phase 1.5:**
```bash
cd benchmarks/compare-frameworks
python3 run_phase1_5_qt6.py
```

**Môi trường đo:** `AMD Ryzen 7 5800H` · `AMD Radeon Graphics (RADV Vulkan / RadeonSI GL 4.6)` · `Linux 7.3.6-1-cachyos x86_64` · `rustc 1.100.0` · `g++ 16.2.1` · `Qt 6.12.1` · Viewport `1280×720`.

---

## 1. B1 — Footprint: Binary + Shared Runtime `.so`, Build Time, Cold Start & Peak RSS

| Cấu hình | Binary stripped | Runtime `.so` bắt buộc (`ldd`) | Tổng dung lượng phân phối | Rebuild (`-O3`/`--release`) | Cold Start (median) | Cold Peak RSS (`VmHWM`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`uicraft-core`** *(0 deps)* | **0.39 MB** | `0 B` *(tĩnh)* | **0.39 MB** | **323.5 ms** | **0.88 ms** | **6.0 MB** |
| **`uicraft-cpu`** *(Software)* | 1.23 MB | `0 B` *(tĩnh)* | **1.23 MB** | **374.0 ms** | 57.7 ms | **14.9–23.4 MB** |
| **`qt6-widgets`** *(CPU C++)* | **0.10 MB** | 25.52 MB *(4 `libQt6*.so`)* | 25.62 MB *(gấp `20.8×`!)* | 3,759.6 ms | **39.5 ms** | 38.0 MB *(27–111 MB)* |
| **`uicraft-gpu-radv`** *(Vulkan)* | 9.33 MB | `0 B` *(tĩnh)* | **9.33 MB** | **797.4 ms** | 252.8 ms | **116.9 MB** *(107–144 MB)* |
| **`qt6-quick-gpu`** *(RadeonSI)* | **0.11 MB** | 35.54 MB *(10 `libQt6*.so`)* | 35.65 MB *(gấp `3.8×`!)* | 4,417.9 ms | **217.5 ms** | 187.0 MB *(162–356 MB)* |

> **Phát hiện cực ấn tượng từ B1:**
> - **Dung lượng phân phối:** `uicraft-cpu` (**`1.23 MB`**) nhỏ hơn gói phân phối `qt6-widgets` (`25.62 MB`) **`20.8×`**, và `uicraft-gpu` (**`9.33 MB`**) nhỏ hơn `qt6-quick` (`35.65 MB`) **`3.8×`**.
> - **Tiêu thụ RAM:** `uicraft-cpu` ăn ít RAM hơn `qt6-widgets` **`1.8×–2.6×`**; đặc biệt **`uicraft-gpu` ăn ít RAM hơn `qt6-quick-gpu` từ `1.5×` tới `2.6×`** (`107–144 MB` vs `162–356 MB`)!
> - **Tốc độ biên dịch lại:** Rust incremental (`374–797 ms`) nhanh hơn `g++ -O3` biên dịch lại file C++ Qt 6 (`3,760–4,418 ms`) gấp **`5.5×–10×`**.

---

## 2. B2 — Input Dispatch (`100× ArrowDown` trên List 100 mục)

| Pipeline (`ScopeTag`) | Median | p95 | p99 | Heap Allocs / iter | Peak RSS | So sánh |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **`uicraft-core`** (`LOGIC-ONLY`) | **8.5 µs** | **8.6 µs** | **9.0 µs** | 201 | **6.0 MB** | **🏆 Nhanh hơn cả C++ `QCoreApplication::sendEvent` gấp `2.06×`!** |
| `qt6-widgets` (`QT6-EVENT-DISPATCH`) | 17.5 µs | 17.6 µs | 30.9 µs | **0.0** *(stack `QKeyEvent`)* | 27.1 MB | Zero heap alloc — tiêu chuẩn C++ cực tốt! |

---

## 3. B3 — Dashboard Full Redraw (`500` & `2,000` Widgets, 100% Dynamic Mutation)

| Quy mô | Target (`ScopeTag`) | Median | p95 | p99 | Allocs / frame | Peak RSS | So sánh 1-đối-1 |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **500** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **906.0 µs** | **1,099.6 µs** | **7,726.4 µs** | **2,643** | **115.9 MB** | **🏆 Đè bẹp `qt6-quick-gpu` gấp `10.85×`, ít alloc hơn `3.7×`, ít RAM hơn `1.7×`!** |
| **500** | `qt6-quick-gpu` (`FULL-GPU-SYNC`) | 9,828.0 µs | 12,703.8 µs | 20,451.6 µs | 9,662 | 194.5 MB | QML binding + Scene Graph sync nặng khi 500 chữ đổi cùng lúc |
| **500** | **`qt6-widgets`** (`FULL-CPU-PIXEL`) | **4,048.2 µs** | **4,593.8 µs** | **5,537.7 µs** | **2,561** | 38.2 MB | Nhanh hơn `uicraft-cpu` chỉ **`11.7%`** (`QRasterPaintEngine` SIMD 30 năm!) |
| **500** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 4,521.1 µs | 5,089.7 µs | 9,482.9 µs | 5,089 | **15.3 MB** | Bám sát C++ Qt 6 trong vòng 12% với **ít RAM hơn `2.5×`!** |
| **2,000** | **`qt6-widgets`** (`FULL-CPU-PIXEL`) | **4,071.6 µs** | **5,071.5 µs** | 29,395.1 µs | **2,562** | 39.7 MB | Tự clip gọn ngoài viewport (`4.07 ms` không đổi từ 500 → 2,000!) |
| **2,000** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 5,215.7 µs | 6,065.3 µs | **8,594.9 µs** | 7,437 | **18.4 MB** | p99 mượt hơn `3.4×`, ít RAM hơn `2.2×` |
| **2,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **6,776.3 µs** | **8,477.0 µs** | **22,260.1 µs** | 40,137 | **127.9 MB** | **🏆 Nhanh hơn `qt6-quick-gpu` gấp `6.87×`!** *(dù chưa clip-cull!)* |
| **2,000** | `qt6-quick-gpu` (`FULL-GPU-SYNC`) | 46,582.9 µs | 50,290.2 µs | 120,804.9 µs | **38,881** | 235.0 MB | Rơi xuống ~21 FPS khi 2,000 QML item đổi mỗi frame |

---

## 4. B4 — Partial Single-Widget Update (`500` · `2,000` · `5,000` Widgets)

Đổi hover **đúng 1 nút duy nhất** (`damage_area_px = 4,012 px²` cho `qt6-widgets`, `4,320 px²` cho `uicraft`):

| Quy mô | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Damage (`px²`) | Peak RSS | Nhận xét |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **500** | **`qt6-widgets`** (`FULL-CPU-PIXEL`) | **35.4 µs** | **43.4 µs** | **22** | `4,012` | 37.8 MB | **🏆 Trần hiệu năng CPU tuyệt đối (`7.9×` nhanh hơn UICraft, chỉ 22 allocs!)** |
| **500** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 278.6 µs | 290.8 µs | 1,132 | `4,320` | **14.9 MB** | Ít RAM hơn `2.5×`, đang bị kẹt ở bước rebuild `TaffyTree` |
| **500** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **422.2 µs** | **1,206.3 µs** | 1,545 | `4,320` | **114.0 MB** | **🏆 Nhanh hơn `qt6-quick-gpu` `2.45×`, ít RAM hơn `1.65×`!** |
| **500** | `qt6-quick-gpu` (`FULL-GPU-SYNC`) | 1,033.2 µs | 1,562.2 µs | **84** | `921,600` | 187.9 MB | — |
| **2,000** | **`qt6-widgets`** (`FULL-CPU-PIXEL`) | **66.9 µs** | **84.8 µs** | **22** | `4,012` | 39.9 MB | **🏆 Không đổi số alloc (`22` allocs cố định dù có 2,000 widget!)** |
| **2,000** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 929.7 µs | 992.0 µs | 3,007 | `4,320` | **17.5 MB** | — |
| **2,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,101.8 µs** | **1,366.5 µs** | 5,409 | `4,320` | **122.2 MB** | **🏆 Đè bẹp `qt6-quick-gpu` gấp `9.25×`!** |
| **2,000** | `qt6-quick-gpu` (`FULL-GPU-SYNC`) | 10,195.1 µs | 13,029.2 µs | **407** | `921,600` | 234.7 MB | QML `Repeater` 2,000 item tụt mạnh ở Scene Graph traversal |
| **5,000** | **`qt6-widgets`** (`FULL-CPU-PIXEL`) | **120.7 µs** | **220.8 µs** | **22** | `4,012` | 43.1 MB | **🏆 Vẫn chỉ `120.7 µs` & đúng `22` allocs ở 5,000 widget (`19.9×` nhanh hơn UICraft CPU)!** |
| **5,000** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 2,397.8 µs | 3,308.0 µs | 6,530 | `4,320` | **23.4 MB** | — |
| **5,000** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **3,111.2 µs** | **4,956.7 µs** | 14,523 | `4,320` | **136.9 MB** | **🏆 Đè bẹp `qt6-quick-gpu` gấp `20.87×` (`2.6×` ít RAM hơn)!** |
| **5,000** | `qt6-quick-gpu` (`FULL-GPU-SYNC`) | 64,924.7 µs | 145,671.6 µs | **9,918** | `921,600` | 356.4 MB | Sập xuống ~15 FPS và ăn 356 MB RAM ở 5,000 QML item! |

> **🔥 BÀI HỌC KỸ THUẬT LỚN NHẤT CẢ PHẦN 1:**
> Nhìn con số **`35.4 µs` / `66.9 µs` / `120.7 µs` với đúng `22` heap allocations bất biến** của `qt6-widgets`: đó chính là **trần hiệu năng thực tế** mà `UICraft` hoàn toàn có thể chạm tới ngay sau khi tách *Visual-only mutation* khỏi bước dựng lại `TaffyTree` + thêm *Retained Layout Tree*!

---

## 5. B5 & B6 — Virtualized Table (`100k × 8`) & Variable-Height List (`10k`) *(Sân nhà `QTableView` / `QListView`!)*

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **B5: Table `100k × 8` CPU** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **1,985.8 µs** | **2,556.2 µs** | 10,078 | **22.0 MB** | **🏆 Thắng cả `QTableView` (`3,292 µs`) gấp `1.66×` ngay trên sân nhà Qt!** |
| **B5: Table `100k × 8` CPU** | `qt6-widgets` (`QTableView`, `FULL-CPU-PIXEL`) | 3,291.6 µs | 3,454.8 µs | **5,012** | 38.8 MB | Tốn `1.76×` RAM hơn UICraft |
| **B5: Table `100k × 8` GPU** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **1,794.7 µs** | **3,277.1 µs** | 10,123 | **119.4 MB** | **🏆 Thắng cả Qt Quick `ListView` (`2,479 µs`) gấp `1.38×`, ít RAM hơn `1.64×`!** |
| **B5: Table `100k × 8` GPU** | `qt6-quick-gpu` (`ListView`, `FULL-GPU-SYNC`) | 2,478.6 µs | 3,851.9 µs | **4,089** | 196.2 MB | — |
| **B6: VarList `10k` CPU** | **`qt6-widgets`** (`QListView`, `FULL-CPU-PIXEL`) | **781.0 µs** | **817.9 µs** | **326** | 38.7 MB | Nhỉnh hơn `uicraft-cpu` `9.8%` (`857 µs`) nhưng ăn gần gấp đôi RAM |
| **B6: VarList `10k` CPU** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 857.3 µs | 1,010.2 µs | 1,763 | **20.8 MB** | ~1,166 FPS thuần CPU |
| **B6: VarList `10k` GPU** | **`qt6-quick-gpu`** (`ListView`, `FULL-GPU-SYNC`) | **253.0 µs** | **383.4 µs** | **172** | 175.7 MB | **🏆 Nhanh hơn `uicraft-gpu` `2.92×`!** *(delegate reuse + GPU SDF text)* |
| **B6: VarList `10k` GPU** | `uicraft-gpu-radv` (`FULL-GPU-SYNC`) | 738.1 µs | 977.4 µs | 1,906 | **118.3 MB** | Ít RAM hơn `1.49×` |

---

## 6. B7 — Trận Chiến Lịch Sử 100,000-Line Code Editor (`UICraft::CodeEditor` vs `QPlainTextEdit` của Qt Creator & `Qt Quick`)

Lần đầu tiên trong Phần 1 có một đối thủ chạy nổi **trực tiếp widget editor có sẵn trên nguyên 100,000 dòng (~5.2 MB Rust)**:

| Thao tác | `uicraft-cpu` (`CodeEditor` + Syntax HL, 100k) | `qt6-widgets` (**`QPlainTextEdit` có sẵn**, plain, 100k) | `uicraft-gpu-radv` (`CodeEditor` + Syntax HL, 100k) | `qt6-quick-gpu` (custom 36-line viewport, plain, 100k) |
| :--- | :---: | :---: | :---: | :---: |
| **Typing 1 ký tự** | **190.8 µs** *(🏆 nhanh hơn `QPlainTextEdit` **`8.08×`**!)* | 1,542.2 µs *(110.4 MB RAM!)* | 213.5 µs | **112.4 µs** *(plain, GPU SDF text)* |
| **Caret Blink** | 101.4 µs *(`100 px²`)* | **27.2 µs** *(`36 px²`, 🏆 `3.73×`!)* | 192.4 µs | **55.3 µs** *(🏆 `3.48×`!)* |
| **Scroll (cold lines)** | 2,467.0 µs | **736.7 µs** *(🏆 `3.35×` — HarfBuzz+FreeType!)* | 2,429.0 µs | **1,006.6 µs** *(🏆 `2.41×` — GPU SDF text!)* |
| **Peak RSS (100k dòng)** | **41.8 MB** *(🏆 ít hơn `2.65×`!)* | 110.7 MB *(UTF-16 `QTextDocument`)* | **143.9 MB** *(🏆 ít hơn `1.34×`!)* | 192.6 MB |

> **Nhận xét B7 cực kỳ giá trị:**
> - **Gõ phím & RAM trên 100,000 dòng:** `UICraft::CodeEditor` (dù đang chạy kèm **Rust Syntax Highlighting** + UTF-8 `Rope`) **gõ nhanh gấp `8.08×`** và **ăn ít RAM hơn `2.65×`** so với **`QPlainTextEdit`** của Qt Creator!
> - **Cuộn dòng lạnh & Caret Blink:** Cả `QPlainTextEdit` (`736.7 µs` scroll, `27.2 µs` caret) lẫn `Qt Quick` (`1,006.6 µs` scroll, `55.3 µs` caret) một lần nữa **xác nhận P0 Gap #1 (cold-line text shaping)** và **P1 Gap (visual-only caret fast-path)** của UICraft!

---

## 7. B8 — Accessibility (`100` & `500` Controls) & AI-Agent Pipeline

| Quy mô | Pipeline (`ScopeTag`) | Median | p95 | Allocs / iter | Nodes | So sánh |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **100 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **23.0 µs** | **29.8 µs** | 356 | 101 | **🏆 Nhanh hơn `qt6-a11y` gấp `16.3×`!** |
| **100 controls** | `qt6-a11y` *(`QAccessible::queryAccessibleInterface`, `QT6-QACCESSIBLE`)* | 374.2 µs | 382.1 µs | **14** | 100 | Không có WAI-ARIA linter |
| **500 controls** | **`uicraft-a11y`** *(Semantics + 16-rule WAI-ARIA `audit()` + AccessKit)* | **106.0 µs** | **202.3 µs** | 1,704 | 501 | **🏆 Nhanh hơn `qt6-a11y` gấp `84.9×`!** |
| **500 controls** | `qt6-a11y` *(`QAccessible::queryAccessibleInterface`, `QT6-QACCESSIBLE`)* | 9,001.6 µs | 9,117.5 µs | **101** | 500 | Bị suy giảm bậc hai $O(N^2)$ khi gọi `child(i)` trên 500 widget! |
| **500 controls** | **`uicraft-agent` `observe` delta** | **291.8 µs** | 405.0 µs | — | **`58,153 B` → `48 B` (`-99.92%`)** | **Độc quyền UICraft** (`Qt 6`: *không có AI-Agent/MCP*) |

---

## 8. B9 — 100 Concurrent Springs & 500-Node Tree Churn

| Kịch bản | Target (`ScopeTag`) | Median | p95 | Allocs / frame | Peak RSS | Nhận xét |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **100 Springs CPU** | **`qt6-widgets`** (`QPainter`, `FULL-CPU-PIXEL`) | **295.2 µs** | **854.0 µs** | **104** | 26.0 MB | **🏆 `QPainter` SIMD nhanh hơn `uicraft-cpu` `3.44×`!** *(không qua layout)* |
| **100 Springs CPU** | `uicraft-cpu` (`FULL-CPU-PIXEL`) | 1,015.8 µs | 1,039.2 µs | 801 | **9.9 MB** | Ít RAM hơn `2.6×` |
| **100 Springs GPU** | **`qt6-quick-gpu`** (`FULL-GPU-SYNC`) | **101.7 µs** | **167.3 µs** | **32** | 161.7 MB | **🏆 `qt6-quick` nhanh hơn `uicraft-gpu` `1.47×`, chỉ `32` allocs!** |
| **100 Springs GPU** | `uicraft-gpu-radv` (`FULL-GPU-SYNC`) | 149.1 µs | 1,996.4 µs | 228 | **107.1 MB** | Ít RAM hơn `1.51×` |
| **500-Node Churn CPU** | **`uicraft-cpu`** (`FULL-CPU-PIXEL`) | **3,248.3 µs** | **4,505.8 µs** | **5,062** | **17.4 MB** | **🏆 Nhanh hơn `qt6-widgets` (`13.3 ms`) gấp `4.10×`, ít RAM hơn `2.2×`!** |
| **500-Node Churn CPU** | `qt6-widgets` (`FULL-CPU-PIXEL`) | 13,307.2 µs | 13,968.9 µs | 9,989 | 38.0 MB | Tạo/hủy 500 `QWidget`/`QObject` tốn rất nhiều thời gian |
| **500-Node Churn GPU** | **`uicraft-gpu-radv`** (`FULL-GPU-SYNC`) | **850.7 µs** | **1,185.9 µs** | **2,671** | **115.9 MB** | **🏆 Đè bẹp `qt6-quick-gpu` (`20.4 ms`) gấp `24.01×`, ít alloc hơn `11.9×`!** |
| **500-Node Churn GPU** | `qt6-quick-gpu` (`FULL-GPU-SYNC`) | 20,423.8 µs | 44,558.9 µs | 31,724 | 292.1 MB | QML `Loader` tạo/hủy 500 item chậm và ngốn `292 MB` RAM |

---

## 9. B10 — Ma trận Đối chiếu Toàn diện 20 Tiêu chí (`UICraft` vs `Qt 6.12.1`)

| # | Tiêu chí | **`UICraft 0.1.0` (Rust)** | **`Qt 6.12.1` (C++20)** | Ai mạnh hơn? |
| :-: | :--- | :--- | :--- | :---: |
| 1 | **Giấy phép (License)** | ✅ **100% `MIT OR Apache-2.0`** hoàn toàn tự do | ⚠️ **LGPLv3 / GPLv3** hoặc **Commercial** trả phí cao | **UICraft** |
| 2 | **An toàn bộ nhớ (Memory Safety)** | ✅ **Native Rust** (0 use-after-free, 0 dangling `QObject*`) | ⚠️ C++ thủ công (`QPointer`/parent ownership vẫn dễ UB/segfault) | **UICraft** |
| 3 | **Dung lượng phân phối & RAM** | ✅ **`1.23 MB` / `9.33 MB`** tĩnh · **`15–144 MB`** RAM | `25.6–35.7 MB` (`.so`) · `38–356 MB` RAM | **UICraft** |
| 4 | **Tốc độ GPU trên cây lớn / Full / Churn** | ✅ Nhanh hơn `qt6-quick` **`2.5×–24×`** (B3/B4/B5/B9 churn) | ⚠️ QML `Repeater` sập xuống ~15 FPS ở 5,000 item | **UICraft** |
| 5 | **CPU Partial Single-Widget Update** | ⚠️ `279–2,398 µs` (rebuild Taffy) | ✅ **`35.4–120.7 µs` (`22` allocs cố định!)** | **`Qt 6`** |
| 6 | **CPU Full Redraw SIMD Rasterizer** | `4.52–5.22 ms` (`tiny-skia`) | ✅ **`4.05–4.07 ms`** (`QRasterPaintEngine` AVX2 30 năm) | **`Qt 6`** *(nhỉnh 12%)* |
| 7 | **GPU Scissor Partial Damage** | ✅ Scissor damage thật (`192 µs` caret, `422 µs` 500-card) | ❌ Qt Quick vẽ lại toàn scene GPU (bù lại SDF text rất nhanh ở cây nhỏ) | **UICraft** |
| 8 | **Input Dispatch Latency** | ✅ **`8.5 µs`** (nhanh gấp `2.06×`) | `17.5 µs` (**0 heap allocs**) | **UICraft** *(latency)* / **`Qt 6`** *(0 alloc)* |
| 9 | **100k Virtual Table (`QTableView` vs `DataGrid`)** | ✅ Nhanh hơn **`1.66×`** (CPU) và **`1.38×`** (GPU) | `QAbstractTableModel` rất hoàn thiện về API & sorting/filtering | **UICraft** *(tốc độ)* / **`Qt 6`** *(tính năng)* |
| 10 | **100k Code Editor (Typing vs Scroll)** | ✅ **Gõ nhanh hơn `8.08×`** + Syntax HL + `2.65×` ít RAM hơn | ✅ **Cuộn lạnh nhanh hơn `3.35×`**, caret **`27.2 µs`**, widget có sẵn `QPlainTextEdit` | Hòa |
| 11 | **Accessibility Speed & WAI-ARIA Linter** | ✅ **`23–106 µs`** (**`16×–85×`** nhanh hơn!) + **29/29 APG** + 16-rule linter | `374–9,002 µs` ($O(N^2)$ ở 500 widget); không có WAI-ARIA linter | **UICraft** |
| 12 | **AI-Agent Native Bridge & Guardrails** | ✅ `snapshot`/`observe` (`-99.9%`)/`query`/`act` + 4 Guardrails + MCP | ❌ Không có | **UICraft** |
| 13 | **Unstyled Headless & Style Hot-Reload** | ✅ 34 behaviors 0 dep + 57 unstyled primitives + JSON/TOML hot-reload | ⚠️ QSS (Qt Style Sheets) khá hạn chế; Qt Quick tách QML riêng | **UICraft** |
| 14 | **GPU Distance-Field SDF Text & Effects** | ⚠️ Bitmap glyph atlas + RoundedRect/Gradient/Image | ✅ **SDF Text GPU**, `QtQuickEffects` (MultiEffect/Blur/Shadow), `QtQuickShapes`, `QtSvg` | **`Qt 6`** |
| 15 | **3D, Multimedia, WebEngine, PDF, Charts** | ❌ Chưa có | ✅ Đầy đủ `QtQuick3D`, `QtMultimedia`, `QtWebEngine`, `QtPdf`, `QtGraphs`, `QtSql` | **`Qt 6`** |
| 16 | **Native OS Controls & Printing / IME / RTL** | ⚠️ IME/RTL/BiDi cơ bản, chưa có Printing/Native Menubar | ✅ 30 năm hoàn thiện CJK/Arabic IME, BiDi, Printing, Native Dialogs/Menus | **`Qt 6`** |
| 17 | **Multi-Window, Docking & MDI** | ⚠️ Single-window `App` loop chính | ✅ `QDockWidget`, `QMdiArea`, multi-window hoàn chỉnh | **`Qt 6`** |
| 18 | **Cross-Platform Breadth** | Linux / macOS / Windows | Linux / macOS / Windows / Android / iOS / WASM / QNX / Embedded Linux | **`Qt 6`** |
| 19 | **Tooling & Visual Designer** | `uicraft-cli` + Live Inspector + Coding-Agent Skills | Qt Creator, Qt Designer, GammaRay, QML Profiler | **`Qt 6`** |
| 20 | **Build Speed & Modern Package Management** | ✅ Cargo 1 lệnh, incremental `0.37–0.80 s` | ⚠️ `moc`/CMake/qmake phức tạp, `g++ -O3` biên dịch `3.8–4.4 s` | **UICraft** |

---

## 10. Sổ Gap Mới Phát Hiện / Xác Nhận Thêm Từ Phase 1.5 (Cộng dồn vào Backlog Fix)

> Theo lộ trình đã thống nhất, chỉ ghi nhận bằng chứng định lượng, chưa sửa mã nguồn UICraft cho đến khi hoàn tất toàn bộ Phần 1.

| Mức độ | Gap của UICraft | Bằng chứng từ Phase 1.5 | Ý nghĩa cho đợt tối ưu sau Phần 1 |
| :---: | :--- | :--- | :--- |
| **P0** *(xác nhận lần 3 — trần lý thuyết đã rõ!)* | **Cold-line Text Shaping (`2,429–2,467 µs`) chậm hơn cả `QPlainTextEdit` (`737 µs` CPU) lẫn `Qt Quick` (`1,007 µs` GPU SDF) và `egui` (`94.7 µs`)** | `b7_editor_scroll`: `2,467 µs` vs `qt6-widgets` `737 µs` (`3.35×`) & `qt6-quick-gpu` `1,007 µs` (`2.41×`) | Tối ưu `TextEngine` (ASCII monospace fast-path / tái sử dụng buffer / nghiên cứu `harfrust`+`skrifa` + GPU SDF glyph atlas) là đòn bẩy số 1! |
| **P1** *(xác nhận lần 4 — đã thấy trần `35–120 µs`!)* | **Visual-Only Partial Update vẫn rebuild `TaffyTree` (`279–2,398 µs` & `1,132–6,530` allocs) so với trần `35.4–120.7 µs` & đúng `22` allocs cố định của `qt6-widgets`!** | `b4_partial_500/2k/5k` CPU: `qt6-widgets` đạt **`35.4 / 66.9 / 120.7 µs`** (`22` allocs bất biến); `b7` caret blink CPU: **`27.2 µs`** vs `101.4 µs` | Thiết kế `UnstyledTree` giữ lại `TaffyTree` qua các frame + tách biệt *Visual dirty* (0 layout, 0 rebuild) sẽ mở khóa tốc độ `O(1)` ngang hàng C++ Qt Widgets! |
| **P1** *(xác nhận)* | **Zero-Alloc Steady Input & GPU Springs (`qt6` = `0` allocs ở B2, `32` allocs / `101.7 µs` ở B9 GPU)** | `b2_input_100`: `uicraft-core` nhanh hơn `2.06×` (`8.5 µs`) nhưng tốn `201` allocs vs `0` allocs của Qt; `b9_springs_100` GPU: `149.1 µs` (`228` allocs) vs `101.7 µs` (`32` allocs) | Tái sử dụng `Vec<Effect>` / staging buffer để hạ steady-state allocations về gần `0`! |
| **P2** *(xác nhận)* | **Thiếu GPU SDF Text, Multi-Window/Docking, Native Menubar/Dialogs & Effects (`BoxShadow`/`Blur`/`SVG`)** | Ma trận B10 | Roadmap mở rộng cho các ứng dụng desktop chuyên sâu |
