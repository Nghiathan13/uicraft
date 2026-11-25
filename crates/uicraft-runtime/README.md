# `uicraft-runtime`

> **Tầng 1 Adapter & Tầng 4 Unstyled Composable Layer (chuẩn Reka UI)**  
> Dual **GPU (`wgpu 30`) + CPU (`tiny-skia` + `softbuffer`)** · **100.00% Exact Pixel Damage** · `taffy` · `cosmic-text` · `accesskit 0.25` · **0 theme cứng**

`uicraft-runtime` nối toàn bộ phần cứng & hệ điều hành (`winit`, `taffy`, `cosmic-text`, `accesskit`, GPU/CPU) với bất kỳ ứng dụng nào cài đặt `trait App`, đồng thời cung cấp lớp **Unstyled Composable Layer** (`UnstyledTree`, `PartState`, `Style`, `StyleHotReloader`, `ImageData`) giúp user sáng tạo giao diện hoàn toàn tự do mà không phải viết boilerplate layout/hit-test/a11y.

---

## Kiến trúc & Tính năng chính

- **Dual Renderer Backend với 100.00% Exact Pixel Damage:**
  - **GPU (`feature = "gpu"`):** Unified Instanced SDF Quad WGSL Shader (**1 draw call duy nhất** cho Solid Rounded Rect, Border, Soft Box Shadow, `R8Unorm` Glyph Atlas, Linear/Radial Gradient, Anti-aliased Rounded Clip Mask và **`2048×2048 Rgba8Unorm` Image/Icon Atlas**). Dùng Persistent Backing Texture + `LoadOp::Load` + `set_scissor_rect`.
  - **CPU Fallback (`feature = "software"`):** Sub-tile `tiny-skia` vừa khít L1/L2 cache + `scroll_blit_vertical` + `softbuffer::present_with_damage` (**nhanh hơn 101.6×** so với Full Redraw khi cập nhật 1 widget).
  - **Lazy `TextEngine` (`cosmic-text`):** Quét font lười + Bounded LRU Cache zero-alloc (FNV-1a).
- **Unstyled Composable Layer (Triết lý Reka UI — không theme cứng):**
  - `PartState` / `PartStateFlags`: cờ trạng thái 16-bit (`HOVER`, `PRESSED`, `FOCUSED`, `FOCUS_VISIBLE`, `OPEN`, `CHECKED`, `SELECTED`, `HIGHLIGHTED`, `DISABLED`, `INVALID`, `READ_ONLY`) + `orientation`, `side`, `progress`.
  - `BoxStyle` & `Style::new().base(...).when(...)`: giải style zero-alloc biên dịch thẳng xuống `PaintCx`.
  - `UnstyledTree`: tái sử dụng `TaffyTree` & `SemanticsTree`, tự tính `Rect` tuyệt đối, tự bơm `bounds` & cây con vào `SemanticsTree`, tự động **Z-order Overlay Hit-Testing** (`add_overlay` / `add_overlay_child`) và tích hợp sẵn **`FocusVisible`**.
  - **Render Slot Escape Hatch (`PartSpec::render_slot`):** Toàn quyền tự vẽ bằng `PaintCx` với `Rect` & `PartState`.
- **Hạ tầng sáng tạo & Design System opt-in:**
  - `ImageData` (`from_rgba8`, `from_alpha_mask`) + `PaintCx::draw_image` / `draw_icon`.
  - `StyleSheet` (`from_json`, `from_toml`, `from_file` với `$token`) + `StyleHotReloader` nạp nóng trực tiếp từ đĩa (tự giữ bản hợp lệ gần nhất khi file lỗi cú pháp).
  - Hàm kiểm tra tương phản **WCAG 2.2**: `relative_luminance`, `contrast_ratio` (tự alpha-composite), `WcagLevel`, `meets_wcag`.
- **Headless `TestHarness`:** Chạy test tương tác đầy đủ (click, keyboard, timer ảo, pointer capture, `SemanticsTree`, `uicraft-agent`) trong vài mili-giây mà không cần mở cửa sổ OS.

---

## Feature Flags

| Feature | Mặc định | Mô tả |
| :--- | :---: | :--- |
| `gpu` | Có | Bật GPU backend (`wgpu 30`, `bytemuck`, `pollster`) + `GpuOffscreenRenderer` |
| `software` | Có | Bật CPU fallback backend (`tiny-skia`, `softbuffer`) + `SoftwareRenderer` |

Có thể build độc lập từng backend:

```bash
cargo check -p uicraft-runtime --no-default-features --features software
cargo check -p uicraft-runtime --no-default-features --features gpu
```

---

## Ví dụ dùng `UnstyledTree` + `Style::when` + `render_slot`

```rust
use uicraft_behaviors::{NodeId, Rect, Size};
use uicraft_runtime::taffy::prelude::{Dimension, Size as TaffySize, Style as TaffyStyle};
use uicraft_runtime::{
    BoxStyle, Color, PaintCx, PartSpec, PartState, PartStateFlags, Scene, Style, UnstyledTree,
};

let mut tree = UnstyledTree::new(NodeId(0), "Demo");
tree.begin_frame(TaffyStyle::default(), Some(NodeId(1)));

let btn_style = Style::new()
    .base(BoxStyle::new().bg(Color::from_rgb8(30, 41, 59)).radius(8.0))
    .when(PartStateFlags::HOVER, BoxStyle::new().bg(Color::from_rgb8(51, 65, 85)))
    .when(
        PartStateFlags::FOCUS_VISIBLE,
        BoxStyle::new().focus_ring(2.0, 2.0, Color::from_rgb8(56, 189, 248)),
    );

tree.add_part(
    None,
    PartSpec::new(NodeId(1))
        .layout(TaffyStyle {
            size: TaffySize {
                width: Dimension::length(160.0),
                height: Dimension::length(40.0),
            },
            ..Default::default()
        })
        .interactive(true)
        .state(PartState::new())
        .text("Lưu thay đổi")
        .style(btn_style),
);

tree.compute_layout(Size { width: 400.0, height: 200.0 });
let mut scene = Scene::new();
{
    let mut cx = PaintCx::new(Size { width: 400.0, height: 200.0 }, &mut scene);
    tree.paint(&mut cx, Some(NodeId(1)));
}
```

---

## Kiểm thử & Ví dụ đi kèm

```bash
# Chạy toàn bộ test (trên máy hybrid AMD+NVIDIA Linux có thể thêm VK_DRIVER_FILES=...radeon_icd.json)
cargo test -p uicraft-runtime

# Chạy Unified Studio (27 Behaviors -> 51 Primitives + 3 Live Themes JSON/TOML)
cargo run -p studio
```
