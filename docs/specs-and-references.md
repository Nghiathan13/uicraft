# Specifications & Authoritative References Ledger (100% Traceability)

Tài liệu này khóa minh bạch **100% nguồn chuẩn tham chiếu** cho toàn bộ **36 Behaviors** (`uicraft-behaviors`) và **58 Primitives** (`uicraft-primitives`, 53 module files) của **UICraft** — đặc biệt là các thành phần **nằm ngoài 29 mẫu WAI-ARIA APG**.

> Mọi file trong `crates/uicraft-behaviors/src/` và `crates/uicraft-primitives/src/` bắt buộc khai báo dòng `//! Spec: <Primary Spec>` ở đầu file và được kiểm soát tự động trong CI bởi [scripts/check_budget.py](../scripts/check_budget.py) + [size-budget.json](../size-budget.json).

---

## 1. Danh mục Chuẩn Công nghiệp Nguồn (Primary Spec Authorities)

| Mã chuẩn | Tài liệu / Hệ tham chiếu gốc | Phạm vi áp dụng trong UICraft |
| :--- | :--- | :--- |
| **WAI-ARIA 1.2 & APG** | W3C WAI-ARIA 1.2 + Authoring Practices Guide (29 patterns) + ACT Rules | Toàn bộ 29 APG primitives, `SemanticsTree`, `audit_semantics_tree` |
| **WCAG 2.2** | W3C Web Content Accessibility Guidelines 2.2 | Tương phản màu (`meets_wcag`), Pointer Cancellation, Hover/Focus content, Reduced Motion, Timing Adjustable |
| **W3C Pointer Events L3** | W3C Pointer Events Level 3 | `PressBehavior`, `DragBehavior` (capture, threshold/hysteresis, cancel) |
| **W3C CSS Selectors L4** | W3C Selectors Level 4 (`:focus-visible`) | `FocusVisible` modality tracking (Keyboard / Pointer / TextInput / SemanticAction) |
| **W3C CSS Media Queries L5** | `prefers-color-scheme`, `prefers-contrast`, `prefers-reduced-motion` | `UserPreferences`, `RuntimeCx::preferences()`, `Tween`/`Spring` reduced motion |
| **W3C CSS Easing L2 + Apple Spring** | CSS Easing Functions L2 (Cubic Bézier) + SwiftUI Spring physics | `Tween`, `Spring` (bảo toàn vận tốc khi `retarget`) |
| **W3C CSS Color 4** | CSS Color Module Level 4 | `HsvColor` (RGB / HEX / HSL), `ColorPicker` |
| **Unicode UAX #29 / #9 / #14** | Unicode Standard Annexes (Grapheme/Word, BiDi, Line Breaking) | `TextBuffer`, `CodeEditor`, `TextEngine` shaping & hit-testing |
| **Floating UI + CSS Anchor** | Floating UI (`flip`/`shift`/`arrow`) + W3C CSS Anchor Positioning + Amazon Safe Polygon | `compute_popup_position`, `SafePolygon`, `HoverIntent`, `SkipDelayGroup` |
| **W3C Open UI + React Aria + Zag.js + Radix/Reka** | Tier-1 Headless UI State Machine & Composition Specs | 28 extended primitives (`Field`, `OtpInput`, `TagsInput`, `DateRangePicker`, `TimeField`, `HoverCard`, `RatingGroup`, `Stepper`, `ToastQueue`, `FileDropZone`, ...) |
| **Apple HIG + Fluent 2** | macOS Human Interface Guidelines + Microsoft Fluent 2 | Desktop windowing, `SegmentedControl`, `Sheet`, `MenuBar`, `ContextMenu`, `PlatformProfile` |
| **VS Code / Zed / Linear / Figma / Vaul / Sonner / dnd-kit** | De-facto Industry Specs cho Productivity & Direct Manipulation | `Rope`, `CodeEditor`, `CommandPalette`, `CanvasViewport`, `Sheet`, `ToastQueue`, `SortableList`, `KanbanBoard` |
| **MCP + Vercel UI SDK** | Model Context Protocol (JSON-RPC 2.0) + `vercel-labs/ui` (`definePrimitive`, `agent`, `observe`) | `define_primitive!`, `ComposedPrimitive`, `uicraft-agent` (`snapshot`, `observe`, `query`, `act`, Guardrails, MCP stdio) |

---

## 2. Sổ cái 36 Behaviors (`crates/uicraft-behaviors/src/`)

| Module | Primary Spec | Bất biến cốt lõi | Trạng thái | Contract Tests |
| :--- | :--- | :--- | :---: | :--- |
| `animation` | W3C CSS Easing L2 + Apple Spring + CSS MQ L5 | Cubic Bézier đơn điệu, Spring giữ vận tốc khi retarget, `prefers-reduced-motion` snap tức thì (`retarget_with_prefs`, `Spring::set_reduced_motion`) | ✅ | `animation::tests`, `properties.rs` |
| `canvas` | Figma / tldraw 2D Direct Manipulation | `zoom_at` giữ cố định điểm world dưới con trỏ, pan capture, `fit_bounds`, `Ctrl+0` reset | ✅ | `canvas::tests`, `phase_c_foundation.rs` |
| `checked` | WAI-ARIA 1.2 (`aria-checked`) | Chuyển trạng thái 2-nấc / 3-nấc (`Indeterminate` → `Checked`) | ✅ | `checked::tests` |
| `color` | W3C CSS Color 4 + React Aria Color | HSV ↔ RGB ↔ HEX (`#RGB`/`#RGBA`/`#RRGGBB`/`#RRGGBBAA`) ↔ HSL (`to_hsl`/`from_hsl`) chính xác | ✅ | `color::tests`, `properties.rs` |
| `compose` | Vercel UI SDK `definePrimitive` + Reka Parts | `SlotIds` tất định, conditional `.present(bool)`, `SlotFlags` 1-1 `PartStateFlags`, auto-semantics | ✅ | `compose::tests`, `composable_primitives.rs` |
| `cross_dnd` | Atlassian Pragmatic DnD + dnd-kit + React Aria DnD | Kéo-thả đa vùng chứa (pointer + keyboard fallback + `Escape` hủy), bảo toàn multiset | ✅ | `cross_dnd::tests`, `phase61_behaviors.rs` |
| `disclosure` | WAI-ARIA APG Disclosure | Emit `OpenChanged` chỉ khi trạng thái thực sự đổi | ✅ | `disclosure::tests`, `overlays_geometry.rs` |
| `dismiss` | Radix / Reka DismissableLayer + FocusRecovery | Chồng lớp `LayerStack` LIFO, `FocusRecovery` khôi phục đúng 1 lần | ✅ | `dismiss::tests`, `overlays_geometry.rs` |
| `drag` | W3C Pointer Events L3 + React Aria `useMove` | Pointer Capture, blur cancel, hysteresis `with_threshold(px)` + `Escape` cancel (`is_cancelled()`) | ✅ | `drag::tests`, `pointer_drag.rs`, `properties.rs` |
| `focus_trap` | WAI-ARIA APG Dialog Modal | Vòng `Tab`/`Shift+Tab` bỏ qua mục disabled, chặn focus lọt ra ngoài | ✅ | `focus_trap::tests`, `focus_navigation.rs` |
| `focus_visible` | W3C CSS Selectors L4 (`:focus-visible`) + React Aria | Phân biệt Keyboard / Pointer / TextInput / SemanticAction, giữ modality qua window blur | ✅ | `focus_visible::tests`, `phase61_behaviors.rs` |
| `form` | React Aria / Zag.js Form Validation Lifecycle | Ẩn lỗi trước khi `touched` hoặc `submitted`, `set_error` / `validate` | ✅ | `form::tests`, `text_history_keys.rs` |
| `grid_focus` | WAI-ARIA APG Grid 2D Navigation | Di chuyển 4 hướng, `Home`/`End`, `Ctrl+Home`/`End`, bỏ qua ô disabled | ✅ | `grid_focus::tests`, `focus_navigation.rs` |
| `history` | VS Code / Desktop Undo-Redo Coalescing | Gộp sửa đổi trong khoảng coalesce, cắt nhánh redo, giới hạn capacity | ✅ | `history::tests`, `properties.rs`, `text_history_keys.rs` |
| `hover_intent` | Radix Tooltip + Floating UI `HoverIntent` | Delay mở/đóng theo đồng hồ ảo, `SkipDelayGroup` mở tức thì khi chuyển nhanh | ✅ | `hover_intent::tests`, `pointer_drag.rs` |
| `number_spin` | WAI-ARIA APG Spinbutton + React Aria NumberField | Kẹp `[min, max]`, `step`/`large_step`, chống trôi số thực IEEE-754 | ✅ | `number_spin::tests`, `properties.rs` |
| `pagination` | Material / Ark UI Pagination | Thu gọn dấu `…` trái/phải/2 phía, luôn kẹp an toàn khi `total_pages` co | ✅ | `pagination::tests`, `phase61_behaviors.rs` |
| `popup` | Floating UI (`flip`/`shift`/`arrow`) + CSS Anchor Positioning | Auto-flip 4 cạnh, clamp viewport, `arrow_offset` clamping sau `flip`/`shift` (`arrow_padding`) | ✅ | `popup::tests`, `overlays_geometry.rs`, `properties.rs` |
| `preferences` | W3C CSS Media Queries L5 (`prefers-*`) | `ColorScheme`, `ContrastPreference`, `MotionPreference`, `effective_duration_ms()` | ✅ | `preferences::tests`, `phase_c_foundation.rs` |
| `press` | W3C WCAG 2.5.2 Pointer Cancellation + React Aria `usePress` | Chỉ kích hoạt tại `PointerUp` trên đúng target, bỏ qua key `repeat: true` | ✅ | `press::tests`, `pointer_drag.rs` |
| `reorder` | dnd-kit / React Aria Sortable | Đổi thứ tự bằng chuột + bàn phím (`Escape` khôi phục mảng cũ) | ✅ | `reorder::tests`, `pointer_drag.rs` |
| `resizable` | WAI-ARIA APG Window Splitter | Kéo vách ngăn + bàn phím + `Enter` collapse/restore, kẹp `[min, max]` | ✅ | `resizable::tests`, `pointer_drag.rs` |
| `rope` | Xi-Editor / Zed B-Tree Rope | $O(\log N)$ insert/remove/line-lookup trên 100k+ dòng, 0 deps, bảo toàn UTF-8 | ✅ | `rope::tests`, `benchmarks-text-vs-gpui.md` |
| `roving_focus` | WAI-ARIA APG Roving Tabindex | Phím mũi tên ngang/dọc, `Home`/`End`, loop, bỏ qua mục disabled | ✅ | `roving_focus::tests`, `focus_navigation.rs` |
| `safe_polygon` | Amazon Mega-Menu + Floating UI `safePolygon` + Radix | Hành lang tam giác an toàn hướng tới submenu/hover card | ✅ | `safe_polygon::tests`, `phase61_behaviors.rs` |
| `scroll` | W3C CSSOM View + Virtualized Viewport | `scroll_by`, `scroll_into_view`, `virtual_visible_range` $O(1)$ | ✅ | `scroll::tests`, `collections_scroll.rs`, `properties.rs` |
| `selection` | WAI-ARIA APG Selection (Single / Multi / Shift-Range) | Anchor range, `allow_empty`, không trùng lặp | ✅ | `selection::tests`, `collections_scroll.rs` |
| `semantics` | WAI-ARIA 1.2 + W3C ACT Rules + `uicraft-agent` | 44 roles, 16 quy tắc `audit_semantics_tree()`, 4 Guardrail marks | ✅ | `aria_audit.rs`, `overlays_geometry.rs` |
| `shortcuts` | Apple HIG / Windows Keybinding + VS Code Chord | Chuỗi phím chord (`g` → `d`), timeout hết hạn, phân biệt `PlatformProfile` | ✅ | `shortcuts::tests`, `text_history_keys.rs` |
| `storage` | Web Storage / Desktop Persistent UI State | Key-value `Bool`/`Int`/`Float`/`Text`, escape newline/backslash 0 deps | ✅ | `storage::tests`, `phase_c_foundation.rs` |
| `tap_gesture` | OS Native Multi-Click & Long-Press Gesture | Single/Double/Triple-click theo bán kính & cửa sổ thời gian, Long-Press | ✅ | `tap_gesture::tests`, `phase83_text_editing_e2e.rs` |
| `text_editing` | Unicode UAX #29 (Grapheme) + Cocoa/Windows Text | Không bao giờ cắt giữa UTF-8 / NFD / ZWJ Emoji / Flag, `preferred_column`, `ensure_caret_visible` | ✅ | `text_editing::tests`, `properties.rs`, `phase83_text_editing_e2e.rs` |
| `text_selection` | W3C Selection API (`Range` anchor/focus) + VS Code multi-part copy | Chiếu vùng chọn qua nhiều part theo thứ tự đọc, kẹp `clamp_char_boundary`, copy kèm separator giữa part | ✅ | `text_selection::tests` |
| `tree` | WAI-ARIA APG Tree View + Tri-State Cascade | `TreeCollection` phẳng hóa theo `expanded`, `TreeChecked` lan truyền cha↔con | ✅ | `tree::tests`, `collections_scroll.rs` |
| `typeahead` | WAI-ARIA APG Listbox/Menu Typeahead | Bộ đệm gõ nhanh 500ms, gõ lặp cùng ký tự xoay vòng mục khớp | ✅ | `typeahead::tests`, `focus_navigation.rs` |
| `virtual_list` | WAI-ARIA 1.2 (Feed/List Virtualization) + Fenwick Tree | `VariableHeightVirtualizer` $O(\log N)$ `set_height`, `offset_of`, `index_at_offset`, `visible_range`, 0 deps | ✅ | `virtual_list::tests` |

---

## 3. Sổ cái 29 Primitives Mở rộng Ngoài 29 Mẫu WAI-ARIA APG (`crates/uicraft-primitives/src/`)

*(29 mẫu chuẩn WAI-ARIA APG đã được đối chiếu đầy đủ trong [docs/conformance-matrix.md](conformance-matrix.md).)*

| Primitive | File | Primary Spec | Trạng thái | Ghi chú nâng cấp (Phases 3–4) |
| :--- | :--- | :--- | :---: | :--- |
| `TextInput` & `TextArea` | `text_input.rs` | Unicode UAX #29 + OS Native IME + HTML `maxlength`/`required` + WCAG 2.2 | ✅ | Double/triple-click, drag-select, IME cursor area, `maxlength`/`minlength` (`LengthUnit`: grapheme/code point/UTF-16, luôn cắt tại biên grapheme), `ValueMissing`/`aria-required`, công bố lỗi sau `validate()`, `AutoSize` (`field-sizing: content` 2→N dòng), counter `n/max` + `aria-errormessage` (WCAG 4.1.3), `AutofillPurpose` (WCAG 1.3.5), resize handle (WCAG 2.5.7/2.5.8) |
| `PasswordInput` | `password_input.rs` | React Aria / Zag.js PasswordInput + `uicraft-agent` | ✅ | Tự gắn `.with_secret()`, toggle reveal |
| `Editable` | `editable.rs` | Ark UI / Zag.js Editable | ✅ | Chế độ đọc/sửa tại chỗ, `Enter` commit, `Escape` revert |
| `CodeEditor` | `code_editor.rs` | VS Code / Zed / Xi-Editor Rope Editor | ✅ | B-Tree `Rope`, Multi-Cursor, $O(\log N)$ Undo/Redo, Virtual Viewport, `SyntaxHighlighter` |
| `OtpInput` | `otp_input.rs` | Zag.js `PinInput` + WebAuthn OTP UX | ✅ | `.with_mask(bool)` + `display_slot` + tự gắn `Role::PasswordInput` & `.with_secret()` |
| `TagsInput` | `tags_input.rs` | Zag.js / Reka `TagsInput` | ✅ | `ClipboardPaste` tự tách đa thẻ theo `delimiters`/newline, tôn trọng `allow_duplicates` & `max_tags` |
| `ColorPicker` | `color_picker.rs` | React Aria Color + W3C CSS Color 4 | ✅ | `hsl()`, `set_from_hex()`, `ClipboardPaste` `#RGB`/`#RGBA`/`#RRGGBB`/`#RRGGBBAA` |
| `DateRangePicker` | `date_range_picker.rs` | React Aria `DateRangePicker` | ✅ | `.with_min_date()`/`.with_max_date()`, `is_date_allowed()`, `apply_preset()` tự kẹp biên |
| `TimeField` | `time_field.rs` | React Aria `TimeField` | ✅ | Chia ô Hour/Minute/Second/AM-PM, 12h/24h |
| `Field` | `field.rs` | React Aria / Ark UI / Vercel UI SDK `Field` | ✅ | Tự nối `labelled_by`, `described_by`, `error_message`, `Alert` live |
| `SegmentedControl` | `segmented_control.rs` | Apple macOS HIG + Vercel UI SDK `SegmentedControl` | ✅ | `RadioGroup` + `Radio`, bỏ qua disabled |
| `Avatar` | `avatar.rs` | Ark UI / Radix / UI SDK `Avatar` | ✅ | Loading/Loaded/Fallback + chữ viết tắt Unicode |
| `Separator` | `separator.rs` | WAI-ARIA `separator` + Radix `Separator` | ✅ | Horizontal/Vertical + `decorative` ẩn khỏi a11y |
| `Timeline` | `timeline.rs` | Vercel UI SDK `Timeline` | ✅ | Completed/Active/Pending/Error + vertical `RovingFocus` |
| `RatingGroup` | `rating.rs` | Ark UI / Zag.js `RatingGroup` | ✅ | 1–5 sao, hỗ trợ nửa sao 0.5, bàn phím + hover preview |
| `FileDropZone` | `file_drop_zone.rs` | Ark UI / React Aria `DropZone` | ✅ | Kiểm duyệt MIME/extension/max_size/max_files, nối OS `FileDropped` |
| `Popover` | `popover.rs` | W3C Open UI Popover + Radix `Popover` | ✅ | Non-modal, `LayerStack`, `FocusRecovery`, click-outside |
| `HoverCard` | `hover_card.rs` | Radix `HoverCard` + Floating UI `SafePolygon` | ✅ | Delay mở/đóng + hành lang chuột an toàn |
| `NavigationMenu` | `navigation_menu.rs` | Radix / Reka `NavigationMenu` | ✅ | Mega-menu ngang + `SafePolygon` + keyboard |
| `CommandPalette` | `command.rs` | VS Code / Linear / `cmdk` Command Palette | ✅ | Fuzzy subsequence scoring (`fuzzy_score`), `group` + `grouped_commands()`, `record_recent()` MRU boost |
| `ToastQueue` | `toast.rs` | W3C Open UI + Sonner / Zag.js `Toast` + WCAG 2.2.1 | ✅ | Auto hover-pause & resume qua `handle_event_at(event, now)` + `.with_pause_on_hover(bool)` |
| `Sheet` | `sheet.rs` | Vaul / Apple HIG Sheet + Radix Dialog | ✅ | `.with_backdrop(NodeId)` click-outside + swipe-to-dismiss 4 cạnh (`.with_swipe_threshold`, `swipe_offset`) |
| `Progress` | `progress.rs` | WAI-ARIA `progressbar` (Determinate & Indeterminate) | ✅ | Tự gắn `NumericRange` / indeterminate |
| `Pagination` | `pagination.rs` | Ark UI / Material Pagination | ✅ | Ellipsis động, Prev/Next disable tại biên |
| `Stepper` | `stepper.rs` | Reka / Ark UI `Stepper` | ✅ | Linear/non-linear, 4 trạng thái bước |
| `Carousel` | `carousel.rs` | WAI-ARIA APG Carousel + Reka | ✅ | Prev/Next, dots tablist, loop, auto-semantics |
| `SortableList` & `KanbanBoard` | `kanban.rs` | dnd-kit / Atlassian Pragmatic DnD | ✅ | Pointer + Keyboard DnD đa cột |
| `ScrollArea` | `scroll_area.rs` | Radix `ScrollArea` + W3C CSSOM View | ✅ | Custom thumb drag + wheel + virtual range |
| `VirtualList` | `virtual_list.rs` | WAI-ARIA 1.2 List/Feed Virtualization | ✅ | Variable-height Fenwick $O(\log N)$, keyboard scroll, `handle_event_into`, `O(visible)` Auto-Semantics (`set_size`/`pos_in_set`) |

---

## 4. Tầng Runtime & AI Agent Specs

| Thành phần | Primary Spec | Tài liệu / Kiểm định |
| :--- | :--- | :--- |
| `uicraft-runtime::a11y` | AccessKit 0.25 + WAI-ARIA 1.2 | [a11y_conformance.rs](../crates/uicraft-runtime/tests/a11y_conformance.rs) |
| `uicraft-runtime::style` (`meets_wcag`) | W3C WCAG 2.2 Relative Luminance & Contrast | [unstyled_reka_layer.rs](../crates/uicraft-runtime/tests/unstyled_reka_layer.rs) |
| `uicraft-runtime::text` / `text_metrics` | Unicode UAX #9/#14/#29 + FreeType 5-tap LCD Subpixel + GPUI `LineLayoutCache` | [phase81_rich_text.rs](../crates/uicraft-runtime/tests/phase81_rich_text.rs), [phase82_text_metrics_and_line_cache.rs](../crates/uicraft-runtime/tests/phase82_text_metrics_and_line_cache.rs) |
| `uicraft-runtime` OS Bridge | Backend-agnostic `CursorIcon`, `OsClipboard`, `EventProxy`, `ThemeChanged`, `FileStorage` | [phase_b_os_bridge.rs](../crates/uicraft-runtime/tests/phase_b_os_bridge.rs), [phase_c_foundation.rs](../crates/uicraft-runtime/tests/phase_c_foundation.rs) |
| `uicraft-agent` | MCP JSON-RPC 2.0 (`2024-11-05`) + Vercel UI SDK `agent` & `observe` | [mcp_and_cli.rs](../crates/uicraft-agent/tests/mcp_and_cli.rs), [observe.rs](../crates/uicraft-agent/tests/observe.rs), [agent_compliance.rs](../crates/uicraft-agent/tests/agent_compliance.rs) |
