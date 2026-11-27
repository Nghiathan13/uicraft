# Báo Cáo Kiểm Chứng Sau Tối Ưu (Phases G1–G4) — Before vs After & Bảng Xếp Hạng 6-Way Cập Nhật

Báo cáo này đo lại toàn bộ các kịch bản **UICraft** (`CPU tiny-skia` & `GPU wgpu 30 AMD RADV`) trong các tiến trình hệ điều hành cô lập (`--release`, `CountingAllocator`, `VmHWM`, `1280×720`) trên đúng cùng máy đo của Phần 1 (`AMD Ryzen 7 5800H` · `AMD Radeon Graphics RADV` · `Linux 7.3.6-1-cachyos` · `rustc 1.100.0`) sau khi hoàn tất 4 pha xử lý toàn bộ sổ Gap P0 + P1:

- **Phase G1 (`crates/uicraft-runtime/src/gpu.rs`)**: Bật Viewport/Clip Culling cho cả khung hình Full Redraw, chuyển sang `wgpu::Backends::PRIMARY` + `MemoryHints::MemoryUsage`, khởi tạo lười `ImageAtlas` (`64×64` → tự nâng `2048×2048` khi có ảnh/emoji), khởi tạo lười 2 pipeline Subpixel LCD, và tái sử dụng `clip_stack`.
- **Phase G2 (`crates/uicraft-runtime/src/text.rs`)**: Thêm bảng cache glyph O(1) `FastGlyphTable` (ASCII + precomposed Latin/tiếng Việt, hỗ trợ cả multi-run syntax-highlighted code) + tái sử dụng `scratch_buffer` (xóa bỏ `Buffer::new` mỗi dòng) + API khởi động nhanh `TextEngine::with_empty_font_db()` / `with_font_bytes()` / `load_font_data()`.
- **Phase G3 (`crates/uicraft-runtime/src/unstyled.rs`)**: Thêm Retained In-Place Mutation (`update_part_style`, `update_part_text`, `update_part_state`, `update_part_layout`, `update_part_semantics`, `set_focused`), Automatic Layout Cache trên `begin_frame()`, và tái sử dụng toàn bộ scratch `HashMap`/`Vec` trong `compute_layout()` & `rebuild_semantics()`.
- **Phase G4 (`uicraft-behaviors`, `uicraft-primitives`, `uicraft-runtime`)**: Thêm `VariableHeightVirtualizer` (Fenwick Tree $O(\log N)$, 0 dep) + Headless Primitive `VirtualList` (kèm Auto-Semantics `O(visible)` chuẩn WAI-ARIA 1.2), `UnstyledTree::add_canvas()` (`CanvasSlot`), zero-alloc `handle_event_into(&event, &mut effects)` trên `Listbox`/`FocusVisible`/`RovingFocus`/`PressBehavior`/`Typeahead`/`VirtualList`, và tái sử dụng `clip_stack` trong `SoftwareRenderer`.

> **Dữ liệu gốc tái lập 100%:**
> - **Before:** [`benchmarks/compare-frameworks/results/phase1_1_gpui.json`](../benchmarks/compare-frameworks/results/phase1_1_gpui.json)
> - **After:** [`benchmarks/compare-frameworks/results/phase1_after_fix.json`](../benchmarks/compare-frameworks/results/phase1_after_fix.json)
> - **Runner:** [`benchmarks/compare-frameworks/run_phase1_after_fix.py`](../benchmarks/compare-frameworks/run_phase1_after_fix.py)

---

## 1. Bảng So Sánh Trực Tiếp Before vs After (Cùng Kịch Bản — 100% Apples-to-Apples)

### 1.1. B1 — Cold Start & GPU Peak RSS

| Cấu hình | Cold Start Before | Cold Start After | Cải thiện | Peak RSS Before | Peak RSS After | Tiết kiệm RAM |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`uicraft-core`** *(0 deps)* | 0.88 ms | **0.80 ms** | `1.10×` | 25.51 MB | 25.62 MB | `+0.1 MB` |
| **`uicraft-cpu`** *(Software)* | 57.66 ms | **55.90 ms** | `1.03×` | 25.51 MB | 25.62 MB | `+0.1 MB` |
| **`uicraft-gpu-radv`** *(AMD RADV)* | 252.81 ms | **129.94 ms** | **`1.95×` (-122.9 ms)** | 116.93 MB | **60.68 MB** | **`-56.25 MB` (-48.1%)** |
| **`uicraft-gpu-rtx`** *(NVIDIA)* | 367.07 ms | **258.75 ms** | **`1.42×` (-108.3 ms)** | 165.78 MB | **112.12 MB** | **`-53.66 MB` (-32.4%)** |

> *Ghi chú:* Riêng ứng dụng nhúng sẵn font qua API mới `TextEngine::with_font_bytes(...)` / `with_empty_font_db()` bỏ qua hoàn toàn bước quét font OS (~40 ms) của `cosmic-text`.

---

### 1.2. B2–B9 — Độ Trễ (Median µs), Heap Allocations & Peak RSS (Mã Benchmark Không Đổi)

| Kịch bản | Backend | Before (µs) | After (µs) | Tăng tốc | Allocs/iter (Before → After) | Peak RSS (Before → After) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **B2: Input `100×`** | `uicraft-core` | 8.5 | **6.2** | **`1.36×`** | 201.3 → **101.3** | 6.0 → 6.1 MB |
| **B3: Full `500`** | `uicraft-gpu-radv` | 906.0 | **647.0** | **`1.40×`** | 2,643 → **1,505** | 115.9 → **55.2 MB (-60.7)** |
| **B3: Full `2,000`** | `uicraft-gpu-radv` | 6,776.3 | **1,293.6** | **`5.24×` 🔥** | 40,137 → **3,749 (-10.7×)** | 127.9 → **57.8 MB (-70.2)** |
| **B4: Partial `5,000`** *(imm)* | `uicraft-gpu-radv` | 3,111.2 | **2,660.9** | **`1.17×`** | 14,523 → **6,492** | 136.9 → **63.1 MB (-73.8)** |
| **B5: Table `100k × 8`** | `uicraft-cpu` | 1,985.8 | **948.3** | **`2.09×` 🔥** | 10,078 → **5,330** | 22.0 → **21.5 MB** |
| **B5: Table `100k × 8`** | `uicraft-gpu-radv` | 1,794.7 | **794.3** | **`2.26×` 🔥** | 10,123 → **5,288** | 119.4 → **61.1 MB (-58.3)** |
| **B6: VarList `10k`** | `uicraft-cpu` | 857.3 | **590.6** | **`1.45×`** | 1,763 → **1,144** | 20.8 → **19.1 MB (-1.7)** |
| **B6: VarList `10k`** | `uicraft-gpu-radv` | 738.1 | **405.0** | **`1.82×` 🔥** | 1,906 → **1,150** | 118.3 → **58.9 MB (-59.4)** |
| **B7: Editor Scroll (cold)** | `uicraft-cpu` | 2,467.0 | **657.1** | **`3.75×` 🔥** | 2,905 → **2,293** | 41.8 → 46.0 MB |
| **B7: Editor Scroll (cold)** | `uicraft-gpu-radv` | 2,429.0 | **500.9** | **`4.85×` 🔥** | 3,022 → **2,379** | 143.9 → **85.7 MB (-58.1)** |
| **B7: Editor Typing `100k`** | `uicraft-gpu-radv` | 213.5 | **199.1** | `1.07×` | 3,022 → **2,379** | 143.9 → **85.7 MB (-58.1)** |
| **B8: A11Y `500`** | `uicraft-a11y` | 106.0 | **102.9** | `1.03×` | 1,704 → 1,704 | 6.7 → **6.5 MB** |
| **B9: Springs `100`** | `uicraft-gpu-radv` | 149.1 | **136.3** | **`1.09×`** | 228 → **156** | 107.1 → **49.5 MB (-57.5)** |
| **B9: Churn `500`** | `uicraft-gpu-radv` | 850.7 | **796.1** | `1.07×` | 2,671 → **1,738** | 115.9 → **56.6 MB (-59.3)** |

---

## 2. Kết Quả Các API Fast-Path Mới (Phases G3–G4)

Khi ứng dụng dùng trực tiếp các API mới chuẩn công nghiệp (`handle_event_into`, `UnstyledTree::update_part_style`, `VirtualList`):

| Kịch bản API Mới | Backend | Before (Imm) | After (New API) | Tăng tốc | Ghi chú kỹ thuật |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **B2: `Listbox::handle_event_into`** (`100×`) | `uicraft-core` | 8.5 µs *(201 alloc)* | **5.4 µs** *(1.3 alloc)* | **`1.57×`** | ~0 heap alloc/sự kiện; **3.24× nhanh hơn C++ `Qt 6` (`17.5 µs`)** |
| **B4: `UnstyledTree::update_part_style` (`500`)** | `uicraft-cpu` | 278.6 µs | **112.7 µs** | **`2.47×` 🔥** | Exact damage `4,320 px²`, bỏ qua hoàn toàn Taffy |
| **B4: `UnstyledTree::update_part_style` (`500`)** | `uicraft-gpu-radv` | 422.2 µs | **179.7 µs** | **`2.35×` 🔥** | Exact scissor `4,320 px²`, RSS `56.8 MB` |
| **B4: `UnstyledTree::update_part_style` (`2,000`)** | `uicraft-cpu` | 929.7 µs | **271.7 µs** | **`3.42×` 🔥** | Nhanh hơn `iced-lazy CPU` (`479 µs`) & `Slint CPU` (`764 µs`) |
| **B4: `UnstyledTree::update_part_style` (`2,000`)** | `uicraft-gpu-radv` | 1,101.8 µs | **421.5 µs** | **`2.61×` 🔥** | **Đòi lại #1 GPU** từ `iced-gpu` (`668 µs`, nhanh hơn `1.58×`) |
| **B4: `UnstyledTree::update_part_style` (`5,000`)** | `uicraft-cpu` | 2,397.8 µs | **659.9 µs** | **`3.63×` 🔥** | Nhanh hơn `iced-lazy CPU` (`892 µs`) & `Slint CPU` (`1,754 µs`) |
| **B4: `UnstyledTree::update_part_style` (`5,000`)** | `uicraft-gpu-radv` | 3,111.2 µs | **768.1 µs** | **`4.05×` 🔥** | **Đòi lại #1 GPU** từ `iced-gpu` (`1,152 µs`, nhanh hơn `1.50×`) |
| **B6: `VirtualList` chính thức (`10,000`)** | `uicraft-gpu-radv` | 738.1 µs *(manual)* | **399.1 µs** *(p95 422)* | **`1.85×` 🔥** | Fenwick Tree $O(\log N)$ + đổi chiều cao động + Auto-Semantics |

---

## 3. Bảng Xếp Hạng 6-Way Cập Nhật (`UICraft After Fix` vs `GPUI` · `egui` · `iced` · `Slint` · `Qt 6`)

*(Chỉ so sánh công bằng trên các đối thủ render pixel thật `FULL-CPU-PIXEL` / `FULL-GPU-SYNC`; `egui*` & `gpui*` là headless cận dưới)*

| Kịch bản | **`UICraft` CPU (After)** | **`UICraft` GPU (After)** | `Qt 6 Widgets` | `Qt 6 Quick` | `Slint` CPU | `Slint` GPU | `iced` CPU | `iced` GPU | `egui`* | `gpui`* | Thay đổi thứ hạng của UICraft |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **GPU Peak RSS (min–max)** | — | **49.5–85.7 MB 🏆** | — | 162–356 MB | — | 55.5–75.5 MB | — | 50.9–75.5 MB | — | — | **Từ #3 lên #1 GPU RSS thấp nhất (`49.5 MB`)!** |
| **GPU Cold Start** | — | **129.9 ms** | — | 217.5 ms | — | 139.6 ms | — | **52.2 ms** | — | — | **Vượt `Slint GPU` & `Qt 6 Quick` lên #2!** |
| **B2: Input `100×`** | **5.4 µs 🏆** *(into)* | — | 17.5 | — | 144.3 | — | 7,947 | — | 3,330 | 2,054 | **Giữ vững #1 (tăng cách biệt lên `3.24×` trước Qt 6 C++)** |
| **B3: Full `500`** | 4,229 | **647 🏆** | **4,048** | 9,828 | 5,489 | 8,026 | 26,860 | 2,754 | 4,721 | 4,562 | **Giữ vững #1 tổng thể (`4.26×` nhanh hơn `iced-gpu`)** |
| **B3: Full `2,000`** | 4,978 | **1,294 🏆** | 4,072 | 46,583 | 6,088 | 8,658 | 35,358 | 10,190 | 16,449 | 33,995 | **#1 TUYỆT ĐỐI (`3.15×` nhanh hơn cả `Qt 6 Widgets`!)** |
| **B4: Partial `500`** | 112.7 *(ret)* | **179.7 🏆** *(ret)* | **35.4 🏆** | 1,033 | 225.9 | 4,023 | 286.4 | 480.6 | 1,733 | 1,187 | **#1 GPU & #1 Rust CPU (vượt cả `Slint` & `iced`)!** |
| **B4: Partial `2,000`** | 271.7 *(ret)* | **421.5 🏆** *(ret)* | **66.9 🏆** | 10,195 | 764.3 | 4,896 | 479.1 | 667.9 | 3,570 | 6,879 | **Đòi lại #1 GPU & #1 Rust CPU (`1.58×` nhanh hơn `iced`)!** |
| **B4: Partial `5,000`** | 659.9 *(ret)* | **768.1 🏆** *(ret)* | **120.7 🏆** | 64,925 | 1,754 | 5,032 | 892.2 | 1,152 | 8,240 | 21,600 | **Đòi lại #1 GPU & #1 Rust CPU (`1.50×` nhanh hơn `iced`)!** |
| **B5: Table `100k × 8`** | **948 🏆** *(CPU)* | **794 🏆** *(GPU)* | 3,292 | 2,479 | 4,280 | 4,753 | 2,238 | 1,032 | 1,124 | 1,724 | **#1 TUYỆT ĐỐI CẢ CPU LẪN GPU (thắng cả `egui*`/`gpui*`)!** |
| **B6: VarList `10k`** | **591 🏆** *(CPU)* | **399** *(GPU)* | 781 | **253 🏆** | 702 | 1,070 | 2,444 | 487 | 177 | 303 | **Lên #1 CPU (vượt `Slint` & `Qt 6`) & #2 GPU (vượt `iced`)!** |
| **B7: Editor Scroll (cold)** | **657 🏆** *(CPU)* | **501 🏆** *(GPU)* | 737 | 1,007 | 4,652 | 4,846 | 21,489 | 12,377 | 95 | 195 | **Lên #1 CẢ CPU LẪN GPU trong mọi framework pixel thật!** |
| **B8: A11Y `500`** | **102.9 🏆** | — | 9,002 | — | 496.2 | — | *không có* | — | 1,096 | 1,302 | **Giữ vững #1 (`4.8×–87.5×` nhanh hơn đối thủ!)** |
| **B9: Churn `500`** | **3,051 🏆** | **796 🏆** | 13,307 | 20,424 | 14,430 | 20,011 | 67,180 | 2,526 | 944 | 5,360 | **Giữ vững #1 cả CPU lẫn GPU!** |

---

## 4. Trạng Thái Sổ Gap Sau Phases G1–G4

| Hạng mục | Trước | Sau (Phases G1–G4) | Trạng thái |
| :--- | :--- | :--- | :---: |
| **P0-1: `TextEngine` cold line shaping** | `2,429 µs` (`b7_editor_scroll`), `1,795 µs` (`b5_vtable`) | **`500.9 µs` (`4.85×`)**, **`794.3 µs` (`2.26×`)** — #1 mọi framework pixel thật | ✅ ĐÃ FIX |
| **P0-2: GPU Full-Frame Viewport Culling** | `6,776 µs` (`b3_full_2000`, 40k allocs) | **`1,293.6 µs` (`5.24×`)**, 3.7k allocs — #1 tuyệt đối | ✅ ĐÃ FIX |
| **P0-3: GPU Peak RSS & Cold Start** | `107–144 MB` RSS, `252.8 ms` cold start | **`49.5–85.7 MB` (-58 đến -74 MB)**, **`129.9 ms` (`1.95×`)** — #1 GPU RSS thấp nhất | ✅ ĐÃ FIX |
| **P1-1: `UnstyledTree` Retained Dirty Path** | `279–3,111 µs` (rebuild Taffy mỗi frame) | **`113–768 µs` (`2.35×–4.05×`)** — #1 GPU & #1 Rust CPU | ✅ ĐÃ FIX |
| **P1-2: Fast Font Startup API** | Bắt buộc quét toàn bộ font OS (~40 ms) | `TextEngine::with_font_bytes` / `with_empty_font_db` / `load_font_data` | ✅ ĐÃ FIX |
| **P1-3: `VariableHeightVirtualizer` + `VirtualList` + `CanvasSlot` + Zero-Alloc Input** | Thiếu primitive & còn `Vec<Effect>` alloc | `VariableHeightVirtualizer` (0-dep Fenwick) + `VirtualList` + `add_canvas` + `handle_event_into` (`5.4 µs`, ~0 alloc) | ✅ ĐÃ FIX |
| **P2: Độ đa dạng đồ họa & OS Desktop** *(BoxShadow/BackdropBlur, Path/SVG, CSS Grid, Multi-Window, Native Dialogs, MCP HTTP+Screenshot)* | Giai đoạn tiếp theo (Roadmap Wave 9) | Chưa thuộc phạm vi sprint hiệu năng G1–G4 | 📋 Wave 9 |
