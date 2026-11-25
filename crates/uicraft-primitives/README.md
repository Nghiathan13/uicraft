# `uicraft-primitives`

> **Tầng 3 — 51 Unstyled Headless UI Primitives chuẩn WAI-ARIA APG (29/29 Patterns) + Reka / Ark / React Aria**  
> Chỉ phụ thuộc duy nhất `uicraft-behaviors` · **100% Auto-Semantics** · Không áp đặt giao diện hay theme cứng

`uicraft-primitives` ghép các hành vi nguyên tử từ [`uicraft-behaviors`](../uicraft-behaviors/README.md) thành 51 component không giao diện (triết lý **Reka UI / Radix / Ark UI / React Aria**): sở hữu trọn vẹn state machine, phím tắt, focus management, pointer capture và ngữ nghĩa WAI-ARIA 1.2 — để người dùng toàn quyền sáng tạo lớp hiển thị.

---

## Điểm nổi bật

- **Phụ thuộc tối giản:** Chỉ phụ thuộc duy nhất `uicraft-behaviors` (không biết `winit`, `taffy`, `wgpu`, `tiny-skia` hay `accesskit`).
- **29/29 WAI-ARIA APG Patterns + Desktop & SaaS Extended Primitives:** Đầy đủ từ `Button`, `Tabs`, `Dialog` đến `MenuBar`/`ContextMenu` (submenu đa cấp + `SafePolygon`), `NavigationMenu`, `Combobox` Multi-select Tags, `TagsInput`, `Editable`, `TimeField`, `DateRangePicker`, `Stepper`, `Carousel`, `SortableList`, `KanbanBoard`, `RatingGroup`, `FileDropZone`, `ColorPicker`, `CommandPalette`, và `DataGrid` ảo hóa $O(1)$ 100.000+ dòng.
- **100% Auto-Semantics (51/51 primitives):** Mọi primitive đều có phương thức `.semantics_node(...)` / `.semantics_nodes(...)` tự sinh `SemanticsNode` đạt **0 vi phạm** qua `uicraft_behaviors::audit_semantics_tree()`.

---

## Danh sách 51 Primitives

| Nhóm | Primitives |
| :--- | :--- |
| **Buttons & Toggles** | `Button`, `ToggleButton`, `ToggleGroup`, `Checkbox` (tri-state), `Switch`, `RadioGroup` |
| **Navigation & Structure** | `Toolbar`, `Tabs` (Automatic/Manual), `Accordion`, `Collapsible`, `Breadcrumb`, `Pagination`, `Stepper` (linear/non-linear), `NavigationMenu` (mega-menu + `SafePolygon`), `Carousel` (loop + autoplay pause on hover/focus), `Resizable` (Split Pane), `ScrollArea` (ảo hóa $O(1)$) |
| **Selection & Menus** | `Listbox` (typeahead + multi-select), `Select` (typeahead cả khi đóng), `Combobox` (Single + Multi-select Tags/Chips + Backspace xóa chip), `Dropdown`, `MenuBar`, `ContextMenu` (Submenu đa cấp + Checkbox/Radio item + `SafePolygon`), `CommandPalette` (`Cmd/Ctrl+K`) |
| **Overlays & Feedback** | `Dialog` (`FocusTrap` + `FocusRecovery` + `SemanticAction`), `AlertDialog`, `Sheet` / Drawer (`Spring`), `Popover`, `Tooltip` (`HoverIntent` + `SkipDelayGroup`), `HoverCard` (`SafePolygon`), `ToastQueue`, `Progress`, `Meter` |
| **Inputs & Pickers** | `TextInput`, `TextArea` (IME + Undo/Redo), `Editable` (inline click-to-edit), `TagsInput` (free-form tags + delimiter/backspace), `PasswordInput` (tự gắn `.with_secret()`), `NumberInput`, `OtpInput`, `TimeField` (segmented H12/H24), `Slider`, `RangeSlider` (2 thumbs + `min_gap`), `RatingGroup` (half-star), `Calendar`, `DatePicker`, `DateRangePicker` (hover preview), `ColorPicker`, `FileDropZone` (MIME/size/max validation) |
| **Data & Drag-and-Drop** | `Tree` (tri-state cascade + virtual visible rows), `DataGrid` ($O(1)$ 100k+ rows, sort xoay vòng, kéo resize cột, Shift-range selection, phím 2D tự cuộn), `SortableList` (`ReorderBehavior`), `KanbanBoard` (`CrossContainerDnd` đa cột) |

---

## Ví dụ sử dụng nhanh

```rust
use uicraft_behaviors::{Effect, InputEvent, Key, Modifiers, NodeId, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree};
use uicraft_primitives::{Button, Switch};

let mut btn = Button::new(NodeId(1));
let mut sw = Switch::new(NodeId(2), false);

// Tập trung và nhấn Enter trên nút bấm -> phát Effect::Activated
let _ = btn.set_focused(true);
let effects = btn.handle_event(&InputEvent::KeyDown {
    key: Key::Enter,
    repeat: false,
    modifiers: Modifiers::default(),
});
assert!(effects.contains(&Effect::Activated(NodeId(1))));

// Auto-Semantics: xuất thẳng SemanticsNode chuẩn WAI-ARIA 1.2
let mut tree = SemanticsTree::new(NodeId(0));
tree.push(
    SemanticsNode::new(NodeId(0), Role::Window, "Settings")
        .with_children([NodeId(1), NodeId(2)]),
);
tree.push(btn.semantics_node("Lưu cài đặt", Rect { x: 16.0, y: 16.0, width: 120.0, height: 36.0 }));
tree.push(sw.semantics_node("Chế độ tối", Rect { x: 16.0, y: 64.0, width: 120.0, height: 32.0 }));

assert!(audit_semantics_tree(&tree).is_empty());
```

---

## Kiểm thử & Đối chiếu chuẩn

```bash
cargo test -p uicraft-primitives
```

Xem bảng đối chiếu 1-1 toàn bộ 29/29 mẫu WAI-ARIA APG tại [`docs/conformance-matrix.md`](../../docs/conformance-matrix.md).
