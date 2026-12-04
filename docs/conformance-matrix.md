# Standards Conformance Matrix — WAI-ARIA APG (29/29) · WAI-ARIA 1.2 · WCAG 2.2

Tài liệu này đối chiếu **1-1** toàn bộ các chuẩn WAI-ARIA / WCAG quốc tế với thành phần tương ứng và file kiểm định tự động trong workspace **UICraft** (`uicraft-behaviors` — **34 modules**, 0 runtime deps; `uicraft-primitives` — **57 primitives**, 100% Auto-Semantics; `uicraft-runtime` — AccessKit 2 chiều; `uicraft-agent` — AI Agent Bridge).

> Đối với **toàn bộ behaviors và primitives mở rộng nằm ngoài 29 mẫu WAI-ARIA APG** (Unicode UAX, W3C Pointer Events L3, CSS Selectors L4, Floating UI, React Aria, Zag.js, Radix/Reka, Apple HIG, VS Code/Figma/Vaul/Sonner, MCP), xem sổ cái đối chiếu 100% tại [docs/specs-and-references.md](specs-and-references.md).

---

## 1. Ma trận Phủ 29/29 WAI-ARIA Authoring Practices Guide (APG) Patterns

| # | WAI-ARIA APG Pattern | Primitive / Behavior tương ứng | Role WAI-ARIA 1.2 | Auto-Semantics (`audit() = 0`) | File kiểm định tự động |
| :-: | :--- | :--- | :--- | :---: | :--- |
| 1 | **Accordion** | `Accordion` ([accordion.rs](../crates/uicraft-primitives/src/accordion.rs)) | `Region`, `Button` (`expanded`, `controls`) | ✅ | [apg_controls.rs](../crates/uicraft-primitives/tests/apg_controls.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 2 | **Alert** | `ToastQueue` ([toast.rs](../crates/uicraft-primitives/src/toast.rs)), `Field` ([field.rs](../crates/uicraft-primitives/src/field.rs)) | `Alert` (`live = Assertive`) | ✅ | [aria_audit.rs](../crates/uicraft-behaviors/tests/aria_audit.rs), [phase_c_primitives.rs](../crates/uicraft-primitives/tests/phase_c_primitives.rs) |
| 3 | **Alert and Message Dialogs** | `AlertDialog` ([alert_dialog.rs](../crates/uicraft-primitives/src/alert_dialog.rs)) | `AlertDialog` (`modal = true`) | ✅ | [apg_overlays.rs](../crates/uicraft-primitives/tests/apg_overlays.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 4 | **Breadcrumb** | `Breadcrumb` ([breadcrumb.rs](../crates/uicraft-primitives/src/breadcrumb.rs)) | `Navigation`, `Link` (`pos_in_set`, `set_size`) | ✅ | [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 5 | **Button** *(+ Toggle Button)* | `Button`, `ToggleButton`, `ToggleGroup` ([button.rs](../crates/uicraft-primitives/src/button.rs)) | `Button` (`pressed`), `Group` | ✅ | [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 6 | **Carousel** *(Next/Prev + Slides + Pagination)* | `Carousel` ([carousel.rs](../crates/uicraft-primitives/src/carousel.rs)) + `Tween`/`Spring` | `Region`, `TabList`, `Button` | ✅ | [extended_primitives.rs](../crates/uicraft-primitives/tests/extended_primitives.rs), [animation.rs](../crates/uicraft-behaviors/src/animation.rs) |
| 7 | **Checkbox** *(2-state & Tri-state)* | `Checkbox` ([checkbox.rs](../crates/uicraft-primitives/src/checkbox.rs)) | `CheckBox` (`checked = Unchecked/Checked/Indeterminate`) | ✅ | [apg_controls.rs](../crates/uicraft-primitives/tests/apg_controls.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 8 | **Combobox** *(Editable + Select-Only + Multi-select)* | `Combobox`, `Select`, `CommandPalette`, `DatePicker` | `ComboBox` (`expanded`, `controls`, `active_descendant`), `Listbox` | ✅ | [apg_navigation.rs](../crates/uicraft-primitives/tests/apg_navigation.rs), [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 9 | **Dialog (Modal)** *(+ Sheet/Drawer)* | `Dialog` ([dialog.rs](../crates/uicraft-primitives/src/dialog.rs)), `Sheet` ([sheet.rs](../crates/uicraft-primitives/src/sheet.rs)) | `Dialog` (`modal`, `FocusTrap`, `FocusRecovery`) | ✅ | [apg_overlays.rs](../crates/uicraft-primitives/tests/apg_overlays.rs), [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 10 | **Disclosure (Show/Hide)** | `Collapsible` ([accordion.rs](../crates/uicraft-primitives/src/accordion.rs)), `Disclosure` | `Button` (`expanded`, `controls`), `Region` | ✅ | [apg_controls.rs](../crates/uicraft-primitives/tests/apg_controls.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 11 | **Feed** *(Virtualized Infinite List)* | `ScrollArea` + `virtual_visible_range` + `DataGrid` + `Timeline` | `Region`, `ScrollBar`, `pos_in_set`/`set_size` | ✅ | [collections_scroll.rs](../crates/uicraft-behaviors/tests/collections_scroll.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 12 | **Grid (Interactive Data Grid)** | `DataGrid` ([data_grid.rs](../crates/uicraft-primitives/src/data_grid.rs)), `Calendar` ([calendar.rs](../crates/uicraft-primitives/src/calendar.rs)) | `Grid`, `GridRow`, `ColumnHeader`, `GridCell` | ✅ | [apg_data.rs](../crates/uicraft-primitives/tests/apg_data.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 13 | **Landmarks** | `Role::{Navigation, Region, Window}` + `Heading` (`level 1..=6`) | `Navigation`, `Region`, `Heading` | ✅ | [aria_audit.rs](../crates/uicraft-behaviors/tests/aria_audit.rs), [a11y_conformance.rs](../crates/uicraft-runtime/tests/a11y_conformance.rs) |
| 14 | **Link** | `Breadcrumb` links + `Role::Link` (`Click`/`Focus` actions) | `Link` | ✅ | [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs), [a11y_conformance.rs](../crates/uicraft-runtime/tests/a11y_conformance.rs) |
| 15 | **Listbox** *(Single & Multi-select + Typeahead)* | `Listbox` ([listbox.rs](../crates/uicraft-primitives/src/listbox.rs)) | `Listbox` (`multiselectable`), `ListboxOption` (`selected`) | ✅ | [apg_navigation.rs](../crates/uicraft-primitives/tests/apg_navigation.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 16 | **Menu & Menu Bar** *(+ Submenu đa cấp + SafePolygon)* | `MenuBar`, `ContextMenu` ([menu.rs](../crates/uicraft-primitives/src/menu.rs)) | `MenuBar`, `Menu`, `MenuItem` (`checked`/`expanded`/`controls`) | ✅ | [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 17 | **Menu Button** | `Dropdown` ([dropdown.rs](../crates/uicraft-primitives/src/dropdown.rs)) | `Button` (`expanded`, `controls`), `Menu`, `MenuItem` | ✅ | [apg_navigation.rs](../crates/uicraft-primitives/tests/apg_navigation.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 18 | **Meter** | `Meter` ([progress.rs](../crates/uicraft-primitives/src/progress.rs)) | `Meter` (`value`, `range`, `Optimal/Suboptimal/Critical`) | ✅ | [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 19 | **Radio Group** *(+ SegmentedControl)* | `RadioGroup` ([radio_group.rs](../crates/uicraft-primitives/src/radio_group.rs)), `SegmentedControl` ([segmented_control.rs](../crates/uicraft-primitives/src/segmented_control.rs)) | `RadioGroup`, `Radio` (`checked`) | ✅ | [apg_controls.rs](../crates/uicraft-primitives/tests/apg_controls.rs), [phase_c_primitives.rs](../crates/uicraft-primitives/tests/phase_c_primitives.rs) |
| 20 | **Slider** | `Slider` ([slider.rs](../crates/uicraft-primitives/src/slider.rs)), `ColorPicker` | `Slider` (`value`, `range`, `orientation`, `PageUp/PageDown`) | ✅ | [apg_inputs.rs](../crates/uicraft-primitives/tests/apg_inputs.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 21 | **Slider (Multi-Thumb)** | `RangeSlider` ([range_slider.rs](../crates/uicraft-primitives/src/range_slider.rs)) | 2 × `Slider` (ràng buộc `min`/`max` động theo nhau + `Vertical`) | ✅ | [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 22 | **Spinbutton** | `NumberInput` ([number_input.rs](../crates/uicraft-primitives/src/number_input.rs)) | `SpinButton` (`value`, `range`, `value_text`) | ✅ | [apg_data.rs](../crates/uicraft-primitives/tests/apg_data.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 23 | **Switch** | `Switch` ([switch.rs](../crates/uicraft-primitives/src/switch.rs)) | `Switch` (`checked`, kích hoạt cả `Enter` & `Space`) | ✅ | [apg_controls.rs](../crates/uicraft-primitives/tests/apg_controls.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 24 | **Table** *(Sortable + Resizable + Virtualized)* | `DataGrid` ([data_grid.rs](../crates/uicraft-primitives/src/data_grid.rs)) | `Grid`, `GridRow`, `ColumnHeader` (`ascending/descending`), `GridCell` | ✅ | [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 25 | **Tabs** *(Manual & Automatic)* | `Tabs` ([tabs.rs](../crates/uicraft-primitives/src/tabs.rs)) | `TabList`, `Tab` (`selected`), `TabPanel` | ✅ | [apg_navigation.rs](../crates/uicraft-primitives/tests/apg_navigation.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 26 | **Toolbar** | `Toolbar` ([toolbar.rs](../crates/uicraft-primitives/src/toolbar.rs)) | `Toolbar` (`orientation`), `Button` | ✅ | [apg_controls.rs](../crates/uicraft-primitives/tests/apg_controls.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 27 | **Tooltip** *(+ SkipDelayGroup & HoverCard)* | `Tooltip` ([tooltip.rs](../crates/uicraft-primitives/src/tooltip.rs)), `HoverCard` ([hover_card.rs](../crates/uicraft-primitives/src/hover_card.rs)) | `Tooltip`, `Dialog` (non-modal) + `SafePolygon` | ✅ | [apg_overlays.rs](../crates/uicraft-primitives/tests/apg_overlays.rs), [apg_phase62.rs](../crates/uicraft-primitives/tests/apg_phase62.rs) |
| 28 | **Tree View** *(+ TreeGrid / Tri-state Checked)* | `Tree` ([tree.rs](../crates/uicraft-primitives/src/tree.rs)) | `Tree`, `TreeItem` (`level`, `expanded`, `selected`, `checked`) | ✅ | [apg_data.rs](../crates/uicraft-primitives/tests/apg_data.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |
| 29 | **Window Splitter** | `Resizable` ([resizable.rs](../crates/uicraft-primitives/src/resizable.rs)) | `Splitter` (`orientation`, `value`, `range`, `Enter` collapse) | ✅ | [apg_data.rs](../crates/uicraft-primitives/tests/apg_data.rs), [apg_phase63.rs](../crates/uicraft-primitives/tests/apg_phase63.rs) |

### Thành phần mở rộng chuẩn Desktop / Web hiện đại (28 primitives vượt ngoài 29 APG)
Xem chi tiết từng chuẩn gốc, bất biến hành vi và file test tại [docs/specs-and-references.md](specs-and-references.md):
- `TextInput`, `TextArea`, `PasswordInput`, `Editable`, `CodeEditor` (B-Tree `Rope` 100k+ lines + Multi-Cursor)
- `OtpInput`, `TagsInput`, `TimeField`, `DateRangePicker`, `ColorPicker`, `RatingGroup`, `FileDropZone`, `Field`
- `Popover`, `HoverCard`, `NavigationMenu`, `CommandPalette`, `ToastQueue`, `Sheet`, `Progress`, `Pagination`, `Stepper`, `SortableList`, `KanbanBoard`, `SegmentedControl`, `Avatar`, `Separator`, `Timeline`

---

## 2. Tuân thủ WAI-ARIA 1.2 & W3C ACT Rules (`audit_semantics_tree`)

Bộ kiểm định tự động [semantics.rs](../crates/uicraft-behaviors/src/semantics.rs) xác minh 16 loại lỗi WAI-ARIA 1.2 / ACT trên mọi cây ngữ nghĩa:
- **44 Roles đầy đủ** ánh xạ 1-1 không mất mát sang `accesskit 0.25` ([a11y.rs](../crates/uicraft-runtime/src/a11y.rs)) và `uicraft-agent` ([uicraft-agent/src/lib.rs](../crates/uicraft-agent/src/lib.rs)).
- **Cấu trúc cây:** cấm thiếu root, trùng `NodeId`, dangling child, đa cha / chu trình, node mồ côi.
- **Accessible Name & Required States:** bắt buộc nhãn (hoặc `labelled_by`) cho 23 role tương tác; bắt buộc `checked` cho `CheckBox`/`Switch`/`Radio`, `expanded` cho `ComboBox`, `selected` cho `Tab`, `value` + `range` cho `Slider`/`SpinButton`/`ScrollBar`/`Meter`, `level` (1..=6) cho `Heading`.
- **Required Context Roles:** kiểm tra quan hệ cha-con bắt buộc (`Tab ∈ TabList`, `ListboxOption ∈ Listbox`, `MenuItem ∈ Menu|MenuBar`, `TreeItem ∈ Tree|TreeItem`, `GridCell ∈ Grid|GridRow`, `Radio ∈ RadioGroup`).
- **Relationships & Live Regions:** xác minh tính toàn vẹn `labelled_by`, `described_by`, `controls`, `active_descendant` (cấm trỏ tới node disabled), `error_message` (phải đi kèm `invalid`), `pos_in_set`/`set_size` (1-based, tự dịch sang 0-based khi xuất `AccessKit`), `live` (`Off`/`Polite`/`Assertive`) + `live_atomic`.

---

## 3. Đối chiếu các Tiêu chí WCAG 2.2 Cốt lõi ở Tầng Kiến trúc

| Tiêu chí WCAG 2.2 | Cơ chế đảm bảo ở tầng thư viện |
| :--- | :--- |
| **1.4.3 / 1.4.6 / 1.4.11 Contrast** | `contrast_ratio`, `meets_wcag` (AA 4.5:1 / AAA 7:1 / Non-text 3:1) & `StyleSheet::audit_contrast` (cả 2 theme Geist `geist-dark` / `geist-light` đều đạt AAA). |
| **1.4.13 Content on Hover or Focus** | `Tooltip` & `HoverCard` hỗ trợ `Escape` để đóng tức thì, không tự đóng khi di chuột qua `SafePolygon` vào nội dung (`HoverCard`), và hỗ trợ `SkipDelayGroup`. |
| **2.1.1 Keyboard & 2.1.2 No Keyboard Trap** | 100% primitives điều khiển hoàn toàn bằng bàn phím; `FocusTrap` chỉ kích hoạt trong Modal (`Dialog`/`AlertDialog`/`Sheet`) và luôn giải phóng bằng `Escape` hoặc hành động xác nhận kèm `FocusRecovery`. |
| **2.3.3 Animation from Interactions** | `UserPreferences::prefers_reduced_motion()` & `effective_duration_ms()` (CSS Media Queries L5) kết nối trực tiếp vào `RuntimeCx::preferences()`, `Tween::new_with_prefs`/`retarget_with_prefs` và `Spring::set_reduced_motion`/`apply_preferences`. |
| **2.4.7 Focus Visible & 2.4.11 Focus Not Obscured** | `FocusVisible` chuẩn W3C `:focus-visible` (phân biệt Keyboard/Pointer/TextInput/SemanticAction); `ScrollModel::scroll_into_view` và `ensure_caret_visible` tự cuộn mục đang focus vào vùng nhìn thấy. |
| **2.5.1 Pointer Gestures & 2.5.7 Dragging Movements** | Mọi hành vi kéo (`Slider`, `RangeSlider`, `Resizable`, `ColorPicker`, `ReorderBehavior`, `CrossContainerDnd`, `CanvasViewport`, `DataGrid` resize) đều có tương đương bằng bàn phím / click đơn. |
| **2.5.2 Pointer Cancellation** | `PressBehavior` chỉ kích hoạt ở `PointerUp` trên cùng target (rời chuột ra ngoài hoặc blur cửa sổ sẽ hủy sạch). |
| **4.1.2 Name, Role, Value & 4.1.3 Status Messages** | Auto-Semantics 100% (57/57 primitives) + `audit_semantics_tree()` + `ToastQueue` / `Field` gắn `LiveRegion::Polite` / `Assertive`. |
