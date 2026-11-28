# Building Interfaces with UICraft (58 Verified Primitives)

> **Rule #1:** Never hand-roll focus, keyboard navigation, or manual `Role::*` nodes for patterns UICraft already ships. Check the table below first.

## Exact Styling & Tree API (Avoid Compile Errors!)
- **Colors:** `Color::from_rgb8(r, g, b)`, `Color::from_rgba8(r, g, b, a)`, `Color::TRANSPARENT` *(NOT `Color::rgb`)*.
- **Styles:** `Style::new().base(BoxStyle::new().bg(c).border(w, c).radius(r).text(size, bold, (r, g, b))).when(PartStateFlags::HOVER, ...)` *(NOT `Style::base` or `.background()`)*.
- **UnstyledTree:** `UnstyledTree::new(NodeId(0), "Title")`, `tree.begin_frame(root_taffy, focused)`, `tree.add_part(parent, spec)`, `tree.add_canvas(id, rect, z, draw_fn)`, `tree.update_part_style/text/state(id, ...)`, `tree.compute_layout(viewport)`, `tree.paint(cx, hovered)`, `tree.semantics_tree()` *(0 args)*.
- **PaintCx:** `cx.fill_rounded_rect(rect, radius, color)`, `cx.stroke_rounded_rect(rect, radius, width, color)` *(NOT `cx.fill_rect`)*.
- **Window:** `WindowConfig::new("Title", 960.0, 620.0).with_min_size(640.0, 400.0).with_decorations(false)`.
- **Text Inputs:** Always set `.text_input(true)` on `PartSpec` for W3C `:focus-visible`.

## Neutral Desktop Copy-Paste Recipes (`uicraft-cli` — 65 Components)
Standard control geometry: `h=32 · font=12 · lh=16 · pad=8x12 · r=8 · icon=16 · gap=8` (`Default -> Hover -> Pressed -> FocusVisible -> Disabled`, 0 forced variants).
```bash
uicraft new my-app --uicraft-path /path/to/uicraft/crates/uicraft
uicraft add button input dialog data-grid titlebar   # or: uicraft add --all (65 recipes)
uicraft theme geist-dark   # or geist-light | high-contrast
```

## Complete 57-Primitive Verified Signature Lookup

### 1. Controls & Form Inputs
| Primitive | Constructor | `handle_event(...)` | Semantics |
| :--- | :--- | :--- | :--- |
| `Button` | `Button::new(id)` | `(&event)` | `.semantics_node(label, bounds)` |
| `ToggleButton` | `ToggleButton::new(id, pressed)` | `(&event)` | `.semantics_node(label, bounds)` |
| `ToggleGroup` | `ToggleGroup::new(group_id, items, mode, orient)` | `(&event)` | `.semantics_nodes(...)` |
| `Checkbox` | `Checkbox::new(id, CheckedState)` | `(&event)` | `.semantics_node(label, bounds)` |
| `Switch` | `Switch::new(id, initial_on)` | `(&event)` | `.semantics_node(label, bounds)` |
| `RadioGroup` | `RadioGroup::new(items, orient, initial)` | `(&event)` | `.semantics_nodes(...)` |
| `SegmentedControl` | `SegmentedControl::new(group_id, items, initial)` | `(&event)` | `.semantics_nodes(label, grp_r, item_r_fn)` |
| `Field` | `Field::new(grp_id, lbl_id, ctrl_id, label)` | `set_error` / `mark_blurred` | `.decorate_control(node)` + `.semantics_nodes(...)` |
| `TextInput` / `TextArea` | `TextInput::single_line(id, init, prof)` / `::multiline(...)` | `(&event, now)` | `.semantics_node(label, bounds)` |
| `PasswordInput` | `PasswordInput::new(input_id, reveal_id, prof)` | `(&event, now)` | `.semantics_node(label, bounds)` |
| `Editable` | `Editable::new(id, init, prof)` | `(&event, now)` | `.semantics_node(label, bounds)` |
| `NumberInput` | `NumberInput::new(in_id, inc_id, dec_id, min, max, step, init)` | `(&event)` | `.semantics_nodes(...)` |
| `OtpInput` | `OtpInput::new(root_id, slot_ids, numeric_only).with_mask(bool)` | `(&event)` | `.semantics_nodes(...)` *(auto `.with_secret()` when masked)* |
| `TagsInput` | `TagsInput::new(grp_id, in_id, tag_base).with_delimiters(...)` | `(&event, now)` *(multi-tag `ClipboardPaste`)* | `.semantics_nodes(label, grp_r, in_r)` |
| `Slider` | `Slider::new(id, min, max, step, init)` | `(&event, track_rect)` | `.semantics_node(label, bounds)` |
| `RangeSlider` | `RangeSlider::new(lo, hi, min, max, step, init_lo, init_hi)` | `(&event, track_rect)` | `.semantics_nodes(lo_lbl, hi_lbl, lo_r, hi_r)` |
| `RatingGroup` | `RatingGroup::new(id, max_stars, init)` | `(&event, bounds)` | `.semantics_node(label, bounds)` |
| `ColorPicker` | `ColorPicker::new(area, hue, alpha, HsvColor)` | `(&event, area_r, hue_r, alpha_r)` *(`#hex` paste + `.hsl()`)* | `.semantics_nodes(...)` |
| `TimeField` | `TimeField::new(id, TimeValue::new(h, m, s))` | `(&event)` | `.semantics_node(label, bounds)` |
| `Calendar` | `Calendar::new(CalendarDate::new(y,m,d), mode)` | `(&event)` | `.semantics_nodes(...)` |
| `DatePicker` | `DatePicker::new(trigger_id, popup_id, date)` | `(&event)` | `.semantics_nodes(...)` |
| `DateRangePicker` | `DateRangePicker::new(trig, pop, month).with_min_date(d).with_max_date(d)` | `(&event)` + `.apply_preset(s, e)` | `.semantics_nodes(lbl, trig_r, pop_r)` |
| `FileDropZone` | `FileDropZone::new(zone_id, trig_id, base)` | `(&event)` + `.drop_files(vec)` | `.semantics_nodes(lbl, zone_r, trig_r)` |

### 2. Selection, Overlays, Menus & Feedback
| Primitive | Constructor | `handle_event(...)` | Semantics |
| :--- | :--- | :--- | :--- |
| `Select` | `Select::new(trig, list, opts, init, timer)` | `(&event, now)` | `.semantics_nodes(lbl, trig_r, list_r, opt_r_fn)` |
| `Combobox` | `Combobox::new(in_id, pop_id, items)` / `::new_multi(...)` | `(&event)` | `.semantics_nodes(lbl, in_r, pop_r, item_r_fn)` |
| `Listbox` | `Listbox::new(items, mode, timer)` | `(&event, now)` | `.semantics_nodes(...)` |
| `Dropdown` | `Dropdown::new(trig, menu, items, timer)` | `(&event, now)` | `.semantics_nodes(...)` |
| `MenuBar` | `MenuBar::new(bar_id, entries)` | `(&event)` | `.semantics_nodes(lbl, bar_r, node_r_fn)` |
| `ContextMenu` | `ContextMenu::new(menu_id, items)` | `(&event, trigger_region)` | `.semantics_nodes(node_r_fn)` |
| `NavigationMenu` | `NavigationMenu::new(nav, vp, timer, items)` | `(&event, vp_rect, now)` | `.semantics_nodes(lbl, bar_r, trig_rs, vp_r)` |
| `CommandPalette` | `CommandPalette::new(pal, bg, cmds, prof, timer)` *(`CommandItem::new`, `grouped_commands`, `record_recent`, `fuzzy_score`)* | `(&event, now, current_focus)` | `.semantics_nodes(...)` |
| `Dialog` | `Dialog::new(dlg, backdrop, cancel, confirm)` | `(&event)` | `.semantics_node(title, r, [cancel, confirm])` |
| `AlertDialog` | `AlertDialog::new(dlg, cancel, confirm)` | `(&event)` | `.semantics_node(title, r, [cancel, confirm])` |
| `Sheet` | `Sheet::new(id, SheetSide, focus_items).with_backdrop(id).with_swipe_threshold(0.35)` | `(&event, now, sheet_rect)` | `.semantics_node(lbl, r, children)` |
| `Popover` | `Popover::new(trig, content, inner_ids)` | `(&event)` | `.semantics_nodes(...)` |
| `Tooltip` | `Tooltip::new(trig, tip, timer, open_ms, close_ms)` | `(&event, now, skip_group)` | `.semantics_nodes(...)` |
| `HoverCard` | `HoverCard::new(trig, card, timer)` | `(&event, now, trig_r, card_r)` | `.semantics_node(lbl, r)` |
| `ToastQueue` | `ToastQueue::new(max_visible).with_pause_on_hover(true)` | `(&event)` or `.handle_event_at(&event, now)` | `.semantics_nodes(...)` |
| `Progress` / `Meter` | `Progress::new(...)` / `Meter::new(id, min, max, init)` | state setters | `.semantics_node(lbl, r)` |
| `Avatar` | `Avatar::new(id, name, src)` | `mark_loaded` / `mark_error` | `.semantics_node(r)` |
| `Separator` | `Separator::horizontal(id)` / `::vertical(id)` | static | `.semantics_node(lbl, r) -> Option` |

### 3. Navigation, Layout, Data & Code Editing
| Primitive | Constructor | `handle_event(...)` | Semantics |
| :--- | :--- | :--- | :--- |
| `Tabs` | `Tabs::horizontal(ids, TabsActivationMode)` | `(&event)` | `.semantics_nodes(...)` |
| `Accordion` / `Collapsible` | `Accordion::new(sections, mode, open)` / `Collapsible::new(trig, body, open)` | `(&event)` | `.semantics_nodes(...)` |
| `Breadcrumb` | `Breadcrumb::new(nav_id, items)` | `(&event)` | `.semantics_nodes(lbl, nav_r, item_r_fn)` |
| `Pagination` | `Pagination::new(nav, prev, next, base, total, init)` | `(&event)` | `.semantics_nodes(lbl, nav_r, node_r_fn)` |
| `Stepper` | `Stepper::new(nav_id, steps, orient)` | `(&event)` | `.semantics_nodes(lbl, nav_r, step_rs)` |
| `Toolbar` | `Toolbar::horizontal(item_ids)` | `(&event)` | `.semantics_nodes(...)` |
| `Carousel` | `Carousel::new(reg, prev, next, status, tablist, dots)` | `(&event)` | `.semantics_nodes(...)` |
| `Resizable` | `Resizable::new(handle, orient, min, max, init, step)` | `(&event)` | `.semantics_node(lbl, r)` |
| `ScrollArea` | `ScrollArea::new(area, v_thumb, viewport, content)` | `(&event, v_track_len)` | `.semantics_nodes(...)` |
| `VirtualList` | `VirtualList::new(id, heights, vp)` / `::with_uniform(...)` | `(&event)` / `.handle_event_into(&event, &mut out)` | `.semantics_nodes(lbl, vp_r, id_fn, lbl_fn)` |
| `Tree` | `Tree::new(nodes, expanded, checkable, timer)` | `(&event, now)` | `.semantics_nodes(...)` |
| `DataGrid` | `DataGrid::new(id, hdr, cols, rows, row_h, vp, mode)` | `(&event, viewport_h)` | `.semantics_nodes(...)` |
| `SortableList` / `KanbanBoard` | `SortableList::new(id, items)` / `KanbanBoard::new(...)` | `(&event, hovered_idx)` | `.semantics_nodes(...)` |
| `Timeline` | `Timeline::new(root_id, items)` | `(&event)` | `.semantics_nodes(lbl, root_r, item_r_fn)` |
| `CodeEditor` | `CodeEditor::new(id, src, prof, viewport, line_h)` | `(&event, now)` | `.semantics_node(lbl, r)` |
