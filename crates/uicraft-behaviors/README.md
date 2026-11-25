# `uicraft-behaviors`

> **Tầng 2 — Atomic UI Interaction Behaviors, Sans-I/O Animation & WAI-ARIA 1.2 Semantics Engine**  
> **0 runtime dependencies** · Thuần Rust Sans-I/O · Đồng hồ ảo `Timestamp` · **92.67%** LLVM line coverage

`uicraft-behaviors` cung cấp toàn bộ logic tương tác nguyên tử, mô hình ngữ nghĩa WAI-ARIA 1.2 và động cơ hoạt ảnh xác định cho ứng dụng UI Native — hoàn toàn tách biệt khỏi OS, `winit`, `taffy`, `accesskit` hay bất kỳ renderer đồ họa nào.

---

## Nguyên tắc thiết kế

1. **0 runtime dependencies:** Biên dịch tức thì, nhúng được vào desktop, embedded, WASM hoặc test headless (`proptest` chỉ dùng cho dev-dependencies).
2. **Kiến trúc Sans-I/O (`InputEvent → State → Vec<Effect>`):** Không dùng callback/closure lồng nhau (`Rc<RefCell<...>>`). Mọi tác vụ hệ thống (`SetFocus`, `CapturePointer`, `ScheduleTimer`, `RequestRedraw`, `CopyToClipboard`...) được trả về dạng dữ liệu `Effect`.
3. **Thời gian xác định (`Timestamp(u64)`):** Không gọi `Instant::now()`. Mọi timeout (`Typeahead`, `HoverIntent`, `Toast`), `Tween` và vật lý lò xo `Spring` đều chạy test trong `0.00s` không cần `sleep()`.

---

## 27 Modules cốt lõi

| Nhóm | Modules |
| :--- | :--- |
| **Focus & Navigation** | `roving_focus` (`RovingFocus`), `focus_trap` (`FocusTrap`), `focus_visible` (`FocusVisible` chuẩn W3C `:focus-visible`), `grid_focus` (`GridFocus` 2D), `tree` (`TreeModel` + tri-state checkbox) |
| **Activation & Selection** | `press` (`PressBehavior`), `checked` (`ToggleBehavior` / `CheckedState`), `selection` (`SelectionModel` Single/Multiple + Shift-range), `typeahead` (`Typeahead` 500ms), `pagination` (`PaginationModel` rút gọn `...`) |
| **Overlays & Positioning** | `disclosure` (`Disclosure`), `dismiss` (`LayerStack`, `FocusRecovery`), `popup` (`compute_popup_position` auto-flip/clamp), `hover_intent` (`HoverIntent`, `SkipDelayGroup`), `safe_polygon` (`SafePolygon` hover triangle) |
| **Pointer, Drag & Layout Math** | `drag` (`DragBehavior`), `resizable` (`ResizableBehavior`), `reorder` (`ReorderBehavior`), `cross_dnd` (`CrossContainerDnd` Kanban đa vùng), `scroll` (`ScrollModel`, `virtual_visible_range` $O(1)$) |
| **Inputs & Forms** | `text_editing` (`TextBuffer` IME/grapheme/selection), `history` (`History` Undo/Redo coalescing), `number_spin` (`NumberSpin`), `form` (`FormField` touched/dirty/error), `color` (`Color2D`, `HsvColor`), `shortcuts` (`ShortcutRegistry` đa nền tảng macOS/Win/Linux + chord) |
| **Animation & Semantics** | `animation` (`Easing`/`CubicBezier`, `Tween`, `Spring`/`SpringConfig`), `semantics` (`SemanticsTree`, `SemanticsNode` dùng `Cow<'static, str>`, `Role`, `AgentMark`, **`audit_semantics_tree()`** WAI-ARIA 1.2 Linter) |

---

## Ví dụ sử dụng nhanh

```rust
use uicraft_behaviors::{
    Effect, FocusItem, Key, NodeId, Orientation, RovingFocus, RovingFocusOptions,
};

let mut focus = RovingFocus::new(
    vec![
        FocusItem::enabled(NodeId(1)),
        FocusItem::disabled(NodeId(2)),
        FocusItem::enabled(NodeId(3)),
    ],
    RovingFocusOptions {
        orientation: Orientation::Horizontal,
        loop_navigation: true,
    },
);

// Nhấn ArrowRight: tự động nhảy qua NodeId(2) đang disabled tới NodeId(3)!
let effects = focus.handle_key(&Key::ArrowRight);
assert_eq!(focus.focused(), Some(NodeId(3)));
assert!(effects.contains(&Effect::SetFocus(NodeId(3))));
```

### Kiểm định cây Ngữ nghĩa WAI-ARIA 1.2 (`audit_semantics_tree`)

```rust
use uicraft_behaviors::{NodeId, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree};

let mut tree = SemanticsTree::with_capacity(NodeId(0), 8);
tree.push(
    SemanticsNode::new(NodeId(0), Role::Window, "My App")
        .with_children([NodeId(1)]),
);
tree.push(
    SemanticsNode::new(NodeId(1), Role::Button, "Lưu")
        .with_bounds(Rect { x: 16.0, y: 16.0, width: 100.0, height: 36.0 }),
);

assert!(audit_semantics_tree(&tree).is_empty());
```

---

## Kiểm thử

```bash
cargo test -p uicraft-behaviors
```

Bao gồm unit tests cho toàn bộ 27 modules và **property-based fuzzing (`proptest`)** cho `SafePolygon`, `PaginationModel`, `CrossContainerDnd`, `ScrollModel`, `TextBuffer` và `PopupPlacement`.
