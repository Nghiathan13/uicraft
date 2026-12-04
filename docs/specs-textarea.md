# Chuẩn của `textarea` — Nghiên cứu & Đối chiếu UICraft

> Tài liệu tham chiếu cho `TextArea` (`crates/uicraft-primitives/src/text_input.rs`) và recipe
> `crates/uicraft-components/src/textarea.rs`. Mọi mục dưới đây trích từ nguồn chuẩn **đã kiểm chứng trực tiếp**
> (không suy đoán), kèm khoảng trống của UICraft ở [§5](#5-đối-chiếu-uicraft).

---

## 1. Nguồn chuẩn (Primary Spec Authorities)

| Tầng | Nguồn | Điều khoản | Quy định |
| :--- | :--- | :--- | :--- |
| Hành vi / DOM | **WHATWG HTML Standard** | [§4.10.11 The `textarea` element](https://html.spec.whatwg.org/multipage/form-elements.html#the-textarea-element) | Nội dung là `raw value`; user chèn/xoá text **và line break dạng `U+000A` (LF) duy nhất**; `dirty value flag`; thuộc tính `rows`/`cols`/`wrap`/`maxlength`/`minlength`/`required`/`readonly`/`disabled`/`placeholder`/`autocomplete`/`dirname` |
| | | [§4.10.19.3 Limiting user input length](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#limiting-user-input-length:-the-maxlength-attribute) | `maxlength` đo bằng **`length`** (đơn vị code unit), với `textarea` thì **mọi newline tính là 1 ký tự** (không phải CRLF = 2); chỉ áp khi `dirty value flag` và "last changed by a user edit"; vượt → `tooLong`; UA **được phép chặn** không cho vượt |
| | | [§4.10.20 APIs for the text control selections](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#apis-for-the-text-control-selections) | `selectionStart` / `selectionEnd` / `selectionDirection`, `setSelectionRange()`, `setRangeText()`, `select()`, `textLength` |
| | | [§4.10.18.1 A form control's value](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#a-form-control's-value) | `dirty value flag` tách "value do user sửa" khỏi "default value" |
| | | [§15.3.10 Form controls (rendering)](https://html.spec.whatwg.org/multipage/rendering.html#form-controls) | UA buộc `textarea { white-space: pre-wrap }`; `wrap="off"` là *presentational hint*; `:autofill` → `field-sizing: fixed !important` |
| A11y | **WAI-ARIA 1.2** | [`textbox` role](https://www.w3.org/TR/wai-aria-1.2/#textbox) | `aria-multiline="true"` = nhận line break ("as in an HTML textarea"); **Accessible Name Required: true**; supported: `aria-placeholder`, `aria-required`, `aria-invalid`, `aria-readonly`, `aria-errormessage`, `aria-autocomplete` |
| | **HTML-AAM 1.0** | [§3.5.132 `textarea`](https://www.w3.org/TR/html-aam-1.0/#el-textarea) | Map sang **`textbox` role + `aria-multiline="true"`** (MSAA/UIA/ATK/AX đều "Use WAI-ARIA mapping") |
| | **WAI-ARIA APG** | [Patterns index](https://www.w3.org/WAI/ARIA/apg/patterns/) | **Không có pattern `Textbox`** — đã kiểm chứng: 30 pattern (accordion…windowsplitter) không có textbox; `patterns/textbox/` trả 404. → Đừng trích "APG Textbox Pattern"; chuẩn cho textarea là *role definition* + *HTML-AAM* |
| WCAG 2.2 | **W3C WCAG 2.2** | 1.3.5 · 1.4.4 · 1.4.10 · 1.4.12 · 2.1.1 · 2.4.3 · 2.5.3 · 3.3.1 · 3.3.2 · 3.3.3 · 3.3.7 · 4.1.2 · 4.1.3 | Identify Input Purpose (`autocomplete`), resize text, reflow, text spacing (line-height ≥ 1.5), keyboard, focus order, label in name, error identification/suggestion, labels-or-instructions, redundant entry, name-role-value, status messages (bộ đếm ký tự) |
| CSS | **CSS Form Control Styling 1** | [§7.1 `field-sizing`](https://drafts.csswg.org/css-forms-1/#field-sizing) | `fixed \| content` (initial `fixed`) — chuẩn hoá "autosize theo nội dung", áp cho "elements with default preferred size" (input/textarea) |
| | **CSS Basic UI 4** | [`resize`](https://drafts.csswg.org/css-ui-4/#resize) | `none \| both \| horizontal \| vertical \| block \| inline`; chỉ áp khi `overflow` ≠ `visible` |

---

## 2. Quy tắc giá trị (normative)

1. **LF-only.** Mọi line break do user tạo là `U+000A`. Khi insert/normalize phải đổi `CRLF`/`CR` → `LF`
   *trước* khi đo độ dài và trước khi commit vào buffer.
2. **`maxlength` đo bằng code unit, không phải grapheme.**
   - `"👨‍👩‍👧‍👦"` = nhiều code unit (ZWJ family) → có thể vượt giới hạn chỉ với 1 emoji.
   - Tiếng Việt NFD (`"ệ"` = `e` + combining) tốn nhiều code unit hơn NFC.
   - `"\r\n"` không tồn tại trong API value → **newline luôn đếm là 1**.
3. **Chỉ áp khi user sửa.** Set value bằng code (`set_text`) **không** được báo `tooLong`/`tooShort`
   (đúng theo "dirty value flag + last changed by a user edit").
4. **`required`** chỉ áp khi element **mutable** (`!disabled && !readonly`); `readonly` → *barred from
   constraint validation*.
5. **`minlength`** là `tooShort` (không chặn khi gõ), khác `maxlength` (UA được phép chặn hẳn).
6. **`placeholder` không phải nhãn.** Nhãn thật (`<label>` / `aria-label` / `aria-labelledby`) phải luôn tồn tại;
   newline trong `placeholder` được coi là line break khi render.
7. **`API value` ≠ `value`** khi `wrap="hard"`: lúc submit, UA chèn `LF` tại các điểm wrap và serialize `CRLF`
   (`\r\n`) cho form. Native UI không có form submission → chỉ cần tương đương khi *export/copy ra định dạng form*.

---

## 2.1 `length` chính xác là gì? (chuỗi dẫn chuẩn)

1. **HTML §4.10.19.3**: *"The number of characters is measured using `length` and, in the case of
   textarea elements, with all newlines normalized to a single character (as opposed to CRLF pairs)."*
2. **Infra Standard §6 (Strings)**: *"A string's `length` is the number of code units it contains."*
   — "code unit" ở đây là **UTF-16 code unit** (16-bit); Infra mô tả chuỗi bằng ví dụ cặp surrogate
   `0xD83D 0xDCA9` = `U+1F4A9` (`💩`).
3. Hệ quả: `maxlength` / `minlength` / `textLength` / `selectionStart` / `selectionEnd` /
   `setRangeText(start, end, …)` đều đếm bằng **UTF-16 code unit**:
   - **không** phải byte UTF-8 (`str::len()` trong Rust),
   - **không** phải code point (`chars().count()`),
   - **không** phải grapheme cluster (UAX #29).
4. HTML **không** yêu cầu chuẩn hoá Unicode (NFC/NFD). Chuỗi NFD dài hơn NFC và **đếm đúng như vậy**;
   chỉ có newline là được normalize (`CRLF`/`CR` → `LF`) **trước** khi đo.

### Số đo thực tế (kiểm chứng bằng Python `len(s.encode('utf-16-le'))//2`)

| Chuỗi | grapheme | **UTF-16 code unit → `length`** | code point (`chars()`) | UTF-8 byte (`len()`) |
| :--- | :---: | :---: | :---: | :---: |
| `ệ` NFC (`U+1EC7`) | 1 | **1** | 1 | 3 |
| `ệ` NFD (`e` + `U+0302` + `U+0323`) | 1 | **3** | 3 | 5 |
| `👨‍👩‍👧‍👦` (family, 3 ZWJ) | 1 | **11** | 7 | 25 |
| `🇻🇳` (cờ VN, 2 regional indicator) | 1 | **4** | 2 | 8 |
| `𝄞` (`U+1D11E`, ngoài BMP) | 1 | **2** | 1 | 4 |
| `Việt Nam` NFC | 8 | **8** | 8 | 10 |
| `Việt Nam` NFD | 8 | **10** | 10 | 12 |
| `"\n"` | 1 | **1** | 1 | 1 |
| `"\r\n"` (raw, trước normalize) | 1 (GB3) | **2** → sau normalize còn `"\n"` = **1** | 2 | 2 |

### Hệ quả cần lường trước

- **Cùng một chữ nhìn giống nhau, độ dài khác nhau**: dữ liệu dán vào có thể là NFD (macOS filesystem
  chuẩn hoá tên file sang NFD) hoặc NFC (web form, Windows) → `maxlength = 10` vừa đủ cho
  `"Việt Nam"` NFC (8) nhưng sát nút với NFD (10).
- **Emoji không còn là "1 ký tự"**: `maxlength = 10` **không thể** chứa nổi 1 emoji gia đình (11 code unit)
  dù người dùng chỉ thấy 1 glyph. Đây là hành vi *đúng spec* trên web (`maxlength` cũng là `.length` của JS).
- **Không bao giờ cắt giữa grapheme/surrogate pair**: spec chỉ nói UA *"may prevent"* việc vượt giới hạn,
  nhưng thực tế UA luôn tránh tách đôi surrogate pair (emoji không bị vỡ thành nửa). Vì vậy khi vượt:
  **từ chối cả lần chèn** (hoặc với paste: cắt tại grapheme boundary), không cắt giữa cụm.
- **Newline = 1** vì `maxlength` đo trên *API value* (đã normalize LF) — `CRLF` không thể chiếm 2 slot.

### UICraft nên đo bằng đơn vị nào?

Hiện tại **mọi offset trong `TextBuffer` là byte UTF-8** (`cursor: usize`, `clamp_char_boundary`,
`TextSelection` byte range, `Rope::len_bytes`) ⇒ `s.len()` **không dùng được** cho `maxlength`.

Đề xuất API unit tường minh (đừng hardcode một đơn vị):

```rust
pub enum LengthUnit {
    Graphemes,   // UAX #29 — cái người dùng nhìn thấy (native UX)
    CodePoints,  // chars().count()
    CodeUnits,   // UTF-16 — parity web (maxlength / JS .length)
}

impl TextBuffer {
    pub fn length_in(&self, unit: LengthUnit) -> usize;
}
```

| Lựa chọn | Ưu | Nhược |
| :--- | :--- | :--- |
| `Graphemes` (khuyến nghị cho native) | Bộ đếm khớp nhận thức; tiếng Việt NFD/NFC như nhau; emoji = 1 | Khác web (`"👨‍👩‍👧‍👦".length == 11`) |
| `CodeUnits` (parity spec web) | Khớp `maxlength`, `textLength`, `selectionStart` của HTML | UX lạ: emoji/NFD tốn nhiều slot |
| `CodePoints` | Trung dung, dễ tính (`chars().count()`) | Vẫn cắt được ZWJ emoji family |

Nguyên tắc bất kể chọn unit nào:

1. **Bộ đếm hiển thị và validation phải cùng unit** — nếu không user thấy `1/10` mà vẫn bị chặn.
2. **Luôn cắt tại grapheme boundary**, không bao giờ tại byte/code unit tuỳ tiện.
3. Preedit IME **không** tính vào length; chỉ tính buffer đã commit.
4. Chỉ áp khi `dirty value flag` = true (user edit), không áp cho `set_text()`.

---

## 3. Bàn phím, IME & focus

| Hành vi | Chuẩn / nguồn | Ghi chú triển khai native |
| :--- | :--- | :--- |
| `Enter` chèn **LF** | ARIA 1.2 `textbox` note: single-line → submit form, multi-line → line break | `TextArea` phải khác `TextInput`: `Enter` → `insert("\n")`, không emit `Activated` |
| `Tab` **rời khỏi** control | WCAG 2.1.1 Keyboard, 2.4.3 Focus Order, 2.1.2 No Keyboard Trap | Mặc định *không* chặn `Tab`. Nếu muốn `Tab` chèn indent (editor) thì phải có escape hatch hiển thị (vd `Esc` rồi `Tab`) |
| Chọn theo từ/dòng | Windows/Linux: `Ctrl+←/→`, `Ctrl+Home/End`, `Ctrl+Backspace/Delete`; macOS: `⌥←/→`, `⌘←/→`, `⌘↑/↓`, `⌥⌫`, `⌘⌫` | `PlatformProfile` phải chọn đúng bảng phím |
| Click ×2 / ×3 | UA convention | ×2 = từ, ×3 = **đoạn** (trong textarea) |
| IME composition | OS native IME | Preedit **không** được commit vào buffer, không tính vào `maxlength`; phải phát **caret rect** cho OS (`Effect::SetImeCursorArea`) mỗi khi caret/preedit/scroll đổi |
| `selectionDirection` | HTML `selectionDirection` | Cần cho `Shift+Click` mở rộng (anchor ≠ focus) |

---

## 4. Hành vi hiển thị

- `rows` mặc định **2**, `cols` mặc định **20** (intrinsic size khi không có CSS).
- Soft wrap là mặc định của UA (`white-space: pre-wrap`); `wrap="hard"` chỉ khác ở **giá trị submit**.
- Chiều cao "effective" của textarea = `rows` × character height + scrollbar.
- Autosize theo nội dung = `field-sizing: content` (min/max tự đặt qua `min-height`/`max-height`).
- Resize handle = `resize: both` + `overflow: auto` (không áp khi `overflow: visible`).

---

## 5. Đối chiếu UICraft

`TextArea` hiện là alias `pub type TextArea = TextInput` (`text_input.rs`) với `multiline` bật.

| Quy tắc | UICraft | Vị trí |
| :--- | :---: | :--- |
| Chỉ dùng `LF`, normalize `CRLF`/`CR` | ✅ | `filter_newlines_str` (`text_editing.rs`) |
| `Enter` → newline (chỉ multiline) | ✅ | `Key::Enter` handler (`text_input.rs`) |
| `Tab` không bị chặn (rời control) | ✅ | không xử lý `Key::Tab` |
| Preedit IME tách khỏi buffer | ✅ | `preedit` + `TextPartEditor` |
| Caret/scrolling + IME caret rect | ✅ | `ensure_caret_visible_in` (`text_input.rs`), `Effect::SetImeCursorArea` |
| Auto-semantics `textbox` + multiline + value | ✅ | `auto_semantics.rs`, `a11y.rs` |
| Soft wrap (`pre-wrap`) | ✅ | `text.rs` (`Wrap::WordOrGlyph` khi có `max_w`) |
| Selection bằng chuột (double/triple click, drag) | ✅ | `text_input.rs` (`pointer_down_at_index`…`pointer_up`) |
| **`maxlength` / `minlength`** | ✅ | `LengthUnit` + `with_max_length`/`with_min_length`/`with_length_unit`, `validation_state()`; cắt tại biên grapheme (`text_editing.rs`, `text_input.rs`). `Editable::with_max_length` dùng chung đường này (đã xoá `clip_line`, hết cắt vỡ NFD/emoji) |
| **Validation → `aria-invalid` + `INVALID` style** | ✅ | `input_part` / `textarea_part` suy ra từ `validation_state()` (không cần tham số mới) |
| **`required` → `aria-required` + `ValueMissing`** | ✅ | `with_required`/`is_required`, `ValidationState::ValueMissing` (bỏ qua `disabled`/`readonly`); `semantics_node` tự set `aria-required` (`auto_semantics.rs`) — AccessKit đã map `ak.set_required()` |
| **Công bố lỗi đúng thời điểm (`aria-invalid`)** | ✅ | `validate()` (HTML `reportValidity`) + `visible_validation()`; recipe chỉ tô `INVALID` sau lần `validate()` đầu tiên |
| **`aria-errormessage` + `aria-invalid`** | ⚠️ | `with_invalid` set qua `invalid: bool` ở recipe; `aria-errormessage` chỉ có ở primitive `Field` |
| **`autocomplete` (WCAG 1.3.5)** | ✅ | `AutofillPurpose` (54 token HTML) + `with_autocomplete`; vào `SemanticsNode.autofill` và JSON của agent. **Không** phải `aria-autocomplete` (gợi ý combobox) |
| **`field-sizing: content` (autosize)** | ✅ | `AutoSize { min_lines, max_lines }` + `with_auto_size`; đo bằng `TextPart::preferred_height` (runtime, dùng chung per-line cache với paint); recipe kẹp `min_height`/`max_height`, vượt `max_lines` → cuộn |
| **Cuộn khi nội dung tràn + scrollbar** | ✅ | Runtime tự cuộn caret **chỉ khi caret đổi** (không kéo ngược scroll tay); app cuộn bằng `TextPartEditor::scroll_offset` (wheel/scrollbar), đọc offset thật qua `UnstyledTree::text_scroll_offset`; demo vẽ thumb theo token |
| **Resize grip (1–2 trục)** | ✅ | `resize_grip_part` + `ResizeHandles { height, width: Option }` (`components::textarea`) trên nền `Resizable`: **một part duy nhất** (1 Tab stop) nhận 1 hoặc 2 `Resizable`; cursor `ns-resize` (1 trục) / `nwse-resize` (2 trục — đúng cursor gripper của browser, không phải cursor cửa sổ); hit 24×24 dùng chung hằng `RESIZABLE_OVERLAY_HIT_SIZE` (WCAG 2.5.8); mũi tên/`Home/End` là thay thế bàn phím (WCAG 2.5.7). Semantics: 1 trục = `Separator` 1D chuẩn; 2 trục = `aria-valuetext="W × H px"` (ARIA không có splitter 2D). Studio: neo cố định góc trên-trái, kéo thắng autosize, `Escape` reset cả 2 |
| **`setRangeText` / `selectionDirection`** | ❌ | `TextSelection` chỉ có anchor/focus byte |
| **Bộ đếm ký tự + status message (WCAG 4.1.3)** | ✅ | `validation::counter_text` / `counter_part` (paint-only, không live để khỏi đọc mỗi keystroke) + `status_part` (`Role::Status`, `aria-live=polite`, atomic) chỉ mount khi còn ≤ 10 ký tự hoặc có lỗi |
| **`aria-errormessage` hiển thị lỗi** | ✅ | `TextInput::with_error_message(id)`; `semantics_node` chỉ emit khi đang invalid nên không vi phạm `ErrorMessageWithoutInvalid` / `DanglingRelation` |
| **`spellcheck` / `autocorrect`** | ❌ | — |
| **`wrap="hard"` serialize `CRLF`** | ❌ | không có form submission (ưu tiên thấp) |

---

## 6. API đã triển khai & đề xuất còn lại

Đã có trong `TextBuffer` / `TextInput` / `TextArea`: `LengthUnit`, `with_max_length`, `with_min_length`,
`with_length_unit`, `length()`, `length_in(unit)`, `is_dirty()`, `with_required`, `validation_state()`,
`visible_validation()`, `is_valid()`, `validate()`.

```rust
// Đã triển khai (Sans-I/O, test headless)
TextArea::multiline(id, "", platform)
    .with_max_length(200)                                // đơn vị mặc định Graphemes
    .with_length_unit(LengthUnit::CodeUnits)             // tuỳ chọn: parity web (UTF-16)
    .with_min_length(20)
    .with_required(true)
    .with_auto_size(AutoSize::new(2).with_max_lines(10))   // field-sizing: content

area.length()                    // theo unit đã cấu hình
area.length_in(LengthUnit::CodeUnits)  // ệ NFC = 1, NFD = 3, 👨‍👩‍👧‍👦 = 11
area.validation_state()          // ValueMissing | TooLong | TooShort | Valid
area.validate();                 // HTML reportValidity: bật công bố lỗi
area.visible_validation()        // Valid cho tới lần validate() đầu tiên
area.is_valid()
```

```rust
// `field-sizing: content`: đo ở runtime rồi truyền chiều cao vào layout (2-pass).
let part = textarea_text_part(&area, "Write notes...", &tokens);
let height = part.preferred_height(&mut engine, content_width, scale, min_lines, max_lines);
tree.update_part_layout(area.id(), taffy::Style { height: taffy::Dimension::length(height as f32), ..layout });
tree.compute_layout(viewport);
```

```rust
// Counter + status message (WCAG 4.1.3 / 3.3.1 / 3.3.3) — components::validation
field.with_error_message(status_id);          // id của node lỗi (phải mount khi có lỗi)
let counter = validation::counter_part(&field, counter_id, &tokens, layout); // "12/80", paint-only
let status = validation::status_part(
    &field,
    status_id,
    &tokens,
    layout,
    &ValidationMessages::default(),           // override để bản địa hoá
);
```

```rust
// WCAG 1.3.5: khai báo mục đích field (metadata, không tự autofill).
// Token đúng của HTML là `street-address`/`email`/`tel`… — KHÔNG có `comment`.
TextArea::multiline(id, "", platform).with_autocomplete(AutofillPurpose::StreetAddress)
```

```rust
// Resize 2 trục (WCAG 2.5.7 drag alternative + 2.5.8 target size).
let (min_h, max_h) = textarea::resize_bounds(&tokens, AutoSize::new(2).with_max_lines(10));
let height = Resizable::new(height_id, Orientation::Vertical, min_h, max_h, h0, 16.0)
    .with_collapsible(false);
let width = Resizable::new(width_id, Orientation::Horizontal, 160.0, 640.0, w0, 16.0)
    .with_collapsible(false);

// Một grip duy nhất; truyền 1 hoặc 2 Resizable.
let grip = textarea::resize_grip_part(
    corner_id,
    textarea::ResizeHandles::both(&height, &width), // hoặc ::height_only(&height)
    &tokens,
);
```

```rust
// Đề xuất cho các wave tiếp theo (chưa triển khai):
// - `aria-autocomplete` (`inline|list|both`) + UI gợi ý cho Combobox
// - `setRangeText`/`selectionDirection`, `spellcheck`, `wrap="hard"` serialize
```

```rust
// Semantics: nối sẵn các state ARIA mà `SemanticsNode` đã hỗ trợ
area.semantics_node(label, bounds)
    .with_required(required)
    .with_invalid(invalid_state)
    .with_error_message(hint_id)
```

**Test bắt buộc khi triển khai:**

1. `maxlength` với emoji ZWJ + tiếng Việt NFD/NFC: không cắt giữa grapheme cluster.
   - `length_in(CodeUnits)` phải cho: `"ệ" NFC = 1`, `"ệ" NFD = 3`, `"👨‍👩‍👧‍👦" = 11`, `"🇻🇳" = 4`,
     `"𝄞" = 2`, `"\n" = 1`.
   - `max_length = 1` + gõ `👨‍👩‍👧‍👦` → **bị từ chối** (11 > 1) nhưng buffer không bao giờ chứa nửa surrogate.
   - `max_length = 10` + `"Việt Nam"` NFD (10) → **hợp lệ**; NFC (8) → hợp lệ, cùng nội dung hiển thị.
2. Preedit IME **không** bị tính vào `maxlength`, và `dirty value flag` chỉ bật khi commit.
3. `set_text("…vượt max…")` do code **không** báo `tooLong`; gõ phím mới báo.
4. `readonly` + `required` → **không** `ValueMissing` (barred from validation).
5. `multiline` + `Enter` → `LF`, không emit `Activated`; `single_line` + `Enter` → `Activated`.
6. `paste` chuỗi dài → cắt tại **grapheme boundary** gần nhất ≤ max (không cắt giữa `\r\n`, không tạo lone surrogate).
7. Luôn kết thúc bằng `assert!(audit_semantics_tree(&tree).is_empty())`.
