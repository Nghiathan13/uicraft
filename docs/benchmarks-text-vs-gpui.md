# Benchmark Đối Đầu Text & Code Editor 100.000 Dòng: `ui-lab` (Wave 8) vs `gpui-ce 0.3.0`

Báo cáo đo trực tiếp trên cùng máy Linux (Rust `--release`, khung nhìn **`1280×720`**, cùng tài liệu **100.000 dòng mã Rust ~5.2 MB** có tiếng Việt, chạy riêng từng tiến trình độc lập để đo `VmHWM` chính xác).

## 1. Lệnh tái lập (Reproducible Command)

```bash
cd benchmarks/compare-frameworks
cargo build --release --bin bench_text_vs_gpui
./target/release/bench_text_vs_gpui ui-lab-cpu 60
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json ./target/release/bench_text_vs_gpui ui-lab 60
./target/release/bench_text_vs_gpui gpui 60
```

*(Mã nguồn đo: [bench_text_vs_gpui.rs](../benchmarks/compare-frameworks/bench-suite/src/bin/bench_text_vs_gpui.rs), [bench-ui-lab/src/lib.rs](../benchmarks/compare-frameworks/bench-ui-lab/src/lib.rs), [bench-gpui/src/lib.rs](../benchmarks/compare-frameworks/bench-gpui/src/lib.rs))*

---

## 2. Kết quả đo thực tế (`1280×720`, 100.000 dòng, 60 iterations)

| Kịch bản (100.000 dòng Rust) | **`ui-lab` CPU** *(Exact Pixel Damage + Syntax HL)* | **`ui-lab` GPU Vulkan** *(Exact Pixel Damage + Syntax HL)* | **`gpui-ce 0.3.0`** *(TestAppContext headless)* | So sánh (`ui-lab` vs `gpui-ce`) |
| :--- | :---: | :---: | :---: | :--- |
| **Pure `Rope` $O(\log N)$ Edit** *(insert/backspace)* | **`932.5 ns`** | **`929.4 ns`** | — | **< 1 µs** trên tài liệu 5.2 MB (0 deps) |
| **Typing 1 ký tự + Render 1 frame** | **`226.9 µs`** | **`355.6 µs`** | `1,420.3 µs` | **CPU nhanh hơn `6.3×` · GPU nhanh hơn `4.0×`** |
| **Caret Blink (nhấp nháy con trỏ)** | **`103.3 µs`** *(chỉ vẽ `100 px²`!)* | **`319.0 µs`** | `1,486.7 µs` | **CPU nhanh hơn `14.4×` · GPU nhanh hơn `4.7×`** |
| **Scroll 100.000 dòng (Virtual $O(1)$)** | `3,003.9 µs` *(3.0 ms > 330 FPS)* | **`859.0 µs`** | `1,365.3 µs` | **GPU nhanh hơn `1.6×`** |
| **Peak RAM RSS (`VmHWM`)** | `49.16 MB` *(gồm FontSystem + Pixmap thật)* | `151.23 MB` *(gồm Vulkan RADV + Mesa)* | `27.30 MB` *(headless mock, chưa nạp GPU/font)* | Minh bạch đầy đủ chi phí driver & rasterizer |

---

## 3. Phân tích kỹ thuật (Tại sao `ui-lab` vượt trội?)

1. **Exact Pixel Damage (`100 px²` khi Caret Blink = `0.011%` màn hình `1280×720`)**:
   - Trong `gpui-ce`, mỗi nhịp nhấp nháy con trỏ hay gõ 1 chữ vẫn chạy lại layout + paint toàn bộ 36 dòng hiển thị (`~1.42–1.48 ms`).
   - Trong `ui-lab`, `DamageTracker` phát hiện chỉ có 1 lệnh `FillRoundedRect` `2×18 px` của caret (hoặc đúng 1 dòng chữ đang sửa) thay đổi — CPU chỉ rasterize đúng `100 px²` trong **`103.3 µs`** (**14.4× nhanh hơn**), GPU chỉ scissor & vẽ đúng dải bẩn trong **`319.0 µs`** (**4.7× nhanh hơn**).
2. **B-Tree `Rope` $O(\log N)$ + Per-Line / Document LRU Cache**:
   - Chèn/xóa ở dòng 50.010 trong 100.000 dòng tốn **`~930 ns`** (chưa tới 1 phần nghìn mili-giây).
   - 35/36 dòng không đổi hit cache định hình chữ hoàn toàn (0 lần gọi lại HarfBuzz), dù vẫn chạy `RustSyntaxHighlighter` tô màu cú pháp thật cho toàn bộ dòng hiển thị (trong khi mẫu `gpui-ce` trên bảng chỉ vẽ plain text chưa tô màu cú pháp).
3. **Minh bạch về Peak RAM & công bằng phép đo**:
   - `gpui-ce` `TestAppContext` chạy giả lập headless không nạp driver Vulkan và không xuất pixel RGBA8 thật, nên RSS thấp (`27.30 MB`).
   - `ui-lab-cpu` nạp thật toàn bộ font hệ thống (`cosmic-text` `FontSystem`) + khung hình `1280×720×4` + 100.000 dòng `Rope` và xuất pixel RGBA8 thật chỉ tốn **`49.16 MB`**. Khi mở thêm Vulkan RADV trên GPU thật (`ui-lab`), tổng RSS là **`151.23 MB`** (phần chênh ~102 MB thuộc về Mesa/Vulkan driver).
