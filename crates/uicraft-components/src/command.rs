//! Neutral Command Palette recipe — `Cmd+K` spotlight search (`row_h=32 · font=12 · lh=16 · pad=8x8 · r=8`).
//! Installed via `uicraft add command`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

const MAX_VISIBLE_COMMANDS: usize = 6;
const ROW_GAP: f64 = 2.0;
const SCROLLBAR_WIDTH: f64 = 6.0;
const SCROLLBAR_MIN_THUMB: f64 = 24.0;

pub fn command_surface_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("command", ThemeRole::Overlay);
    let resolved = base.resolve(&PartState::new());
    if resolved.text_color.is_some() {
        base
    } else {
        base.base(resolved.text(
            resolved.font_size.unwrap_or(tokens.font_size),
            resolved.font_bold.unwrap_or(false),
            GeistTokens::rgb(tokens.fg),
        ))
    }
}

pub fn command_input_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn command_item_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::HIGHLIGHTED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, tokens.ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new().bg(Color::TRANSPARENT).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(tokens.fg_disabled),
            ),
        )
}

struct CommandLayout {
    panel: Rect,
    input: Rect,
    close: Rect,
    listbox: Rect,
    row_height: f64,
    max_rows: usize,
}

fn command_layout(
    palette: &CommandPalette,
    count: usize,
    viewport: Size,
    tokens: &GeistTokens,
) -> CommandLayout {
    let pad = f64::from(tokens.pad_x);
    let margin = 2.0 * pad;
    let row_height = f64::from(tokens.ctrl_height);
    let chrome_height = 3.0 * pad + row_height;
    let available = (viewport.height - 2.0 * margin - chrome_height).max(row_height);
    let max_rows = (((available + ROW_GAP) / (row_height + ROW_GAP)).floor() as usize)
        .clamp(1, MAX_VISIBLE_COMMANDS);
    let rows = count.max(1).min(max_rows);
    let list_height = rows as f64 * row_height + (rows - 1) as f64 * ROW_GAP;
    let width = (viewport.width - 2.0 * margin).clamp(0.0, 480.0);
    let height = (chrome_height + list_height).min((viewport.height - 2.0 * margin).max(0.0));
    let max_y = (viewport.height - margin - height).max(margin.min(viewport.height));
    let panel = Rect {
        x: (viewport.width - width) * 0.5,
        y: (viewport.height * 0.18).max(margin).min(max_y),
        width,
        height,
    };
    let input_h = row_height.min((panel.height - 2.0 * pad).max(0.0));
    let mut input = Rect {
        x: panel.x + pad,
        y: panel.y + pad,
        width: (panel.width - 2.0 * pad).max(0.0),
        height: input_h,
    };
    let close_width = input_h.min(input.width);
    let close = Rect {
        x: input.x + input.width - close_width,
        width: close_width,
        ..input
    };
    if palette.close_button().is_some() {
        input.width = (close.x - input.x - pad).max(0.0);
    }
    let list_top = input.height + 2.0 * pad;
    let listbox = Rect {
        x: panel.x + pad,
        y: panel.y + list_top,
        width: (panel.width - 2.0 * pad).max(0.0),
        height: (panel.height - list_top - pad).max(0.0),
    };
    CommandLayout {
        panel,
        input,
        close,
        listbox,
        row_height,
        max_rows,
    }
}

fn scrollbar_track(listbox: Rect) -> Rect {
    Rect {
        x: listbox.x + (listbox.width - SCROLLBAR_WIDTH).max(0.0),
        width: SCROLLBAR_WIDTH.min(listbox.width),
        ..listbox
    }
}

/// Route pointer selection and dragging through the painted geometry, then forward keys to the primitive.
pub fn handle_command_palette_event(
    tree: &UnstyledTree,
    palette: &mut CommandPalette,
    event: &InputEvent,
    now: Timestamp,
    focused: Option<NodeId>,
) -> Vec<Effect> {
    if palette.is_open() {
        let input_id = palette.input_id();
        let input_pointer = matches!(event, InputEvent::PointerDown { target: Some(id), button: PointerButton::Primary, .. } if *id == input_id)
            || palette.input().is_dragging()
                && matches!(
                    event,
                    InputEvent::PointerMoved { .. }
                        | InputEvent::PointerUp {
                            button: PointerButton::Primary,
                            ..
                        }
                );
        if input_pointer {
            return palette.edit_input(|input| handle_text_input(input, tree, event, now));
        }
        if let Some(listbox) = palette.listbox_id().and_then(|id| tree.bounds_of(id)) {
            let thumb = palette.scrollbar_id().and_then(|id| tree.bounds_of(id));
            if let Some(effects) = palette.handle_scrollbar_event(
                event,
                thumb,
                scrollbar_track(listbox),
                SCROLLBAR_MIN_THUMB,
            ) {
                return effects;
            }
        }
    }
    let mut effects = palette.handle_event(event, now, focused);
    if palette.is_open()
        && palette.input().is_focused()
        && matches!(
            event,
            InputEvent::ImePreedit { .. } | InputEvent::ImeCommit(_)
        )
        && let Some(rect) = tree.text_ime_rect(palette.input_id())
    {
        effects.push(Effect::SetImeCursorArea(rect));
    }
    effects
}

/// Mount the command palette and synchronize its scroll viewport with the rendered list.
/// Use `CommandPalette::with_controls` to provide the close, status and scrollbar IDs.
#[allow(clippy::too_many_arguments)]
pub fn mount_interactive_command_palette(
    tree: &mut UnstyledTree,
    palette: &mut CommandPalette,
    listbox_id: NodeId,
    dialog_label: &'static str,
    input_label: &'static str,
    placeholder: &'static str,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !palette.is_open() {
        return;
    }
    let layout = command_layout(palette, palette.filtered_commands().len(), viewport, tokens);
    palette.configure_results(
        Size {
            width: layout.listbox.width,
            height: layout.listbox.height,
        },
        layout.row_height,
        layout.row_height + ROW_GAP,
    );
    mount_command_palette(
        tree,
        palette,
        listbox_id,
        dialog_label,
        input_label,
        placeholder,
        viewport,
        tokens,
    );
}

fn palette_text_style(tokens: &GeistTokens, color: Color) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .overflow(TextOverflow::Ellipsis)
}

/// Mounts a modal command palette overlay with backdrop, combobox search input, and windowed listbox.
///
/// Configure `palette` with `.with_input_id(input_id)` and `.with_listbox_id(listbox_id)` so
/// focus management and WAI-ARIA `Role::Dialog` -> `Role::ComboBox` -> `Role::Listbox` stay aligned.
#[allow(clippy::too_many_arguments)]
pub fn mount_command_palette(
    tree: &mut UnstyledTree,
    palette: &CommandPalette,
    listbox_id: NodeId,
    dialog_label: &'static str,
    input_label: &'static str,
    placeholder: &'static str,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !palette.is_open() {
        return;
    }

    let input_id = palette.input_id();
    let listbox_id = palette.listbox_id().unwrap_or(listbox_id);

    tree.add_overlay(
        PartSpec::new(palette.backdrop_id())
            .z_index(20)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, 145)))),
        Rect {
            x: 0.0,
            y: 0.0,
            width: viewport.width,
            height: viewport.height,
        },
    );

    let pad = f64::from(tokens.pad_x);
    let filtered = palette.filtered_commands();
    let layout = command_layout(palette, filtered.len(), viewport, tokens);
    let panel_rect = layout.panel;
    let input_rect = layout.input;
    let listbox_rect = layout.listbox;
    let row_h = layout.row_height;
    let stride = row_h + ROW_GAP;
    let divider_y = input_rect.y + input_rect.height + pad * 0.5;
    let scroll = palette.results_scroll();
    let offset = if scroll.viewport().height > 0.0 {
        scroll.offset_y()
    } else {
        let first = palette
            .highlighted()
            .and_then(|id| filtered.iter().position(|item| item.id == id))
            .map_or(0, |index| (index + 1).saturating_sub(layout.max_rows));
        first as f64 * stride
    };
    let mut first = (offset / stride).floor() as usize;
    if first as f64 * stride + row_h <= offset {
        first += 1;
    }
    first = first.min(filtered.len());
    let end = if listbox_rect.height > 0.0 {
        ((offset + listbox_rect.height) / stride).ceil() as usize
    } else {
        first
    };
    let visible = &filtered[first..end.clamp(first, filtered.len())];
    let track = scrollbar_track(listbox_rect);
    let thumb = palette.scrollbar_id().and_then(|id| {
        scroll
            .vertical_thumb(track.height, SCROLLBAR_MIN_THUMB)
            .map(|(y, height)| {
                (
                    id,
                    Rect {
                        y: track.y + y,
                        height,
                        ..track
                    },
                )
            })
    });

    let mut sem_nodes = palette
        .semantics_nodes_with_combobox(
            input_id,
            listbox_id,
            dialog_label,
            input_label,
            placeholder,
            visible,
            |_| Rect::default(),
        )
        .into_iter();
    let (Some(mut dialog_sem), Some(input_sem), Some(listbox_sem)) =
        (sem_nodes.next(), sem_nodes.next(), sem_nodes.next())
    else {
        return;
    };

    if let Some((id, _)) = thumb {
        dialog_sem.children.push(id);
    }
    let divider_color = tokens.border;
    tree.add_overlay(
        PartSpec::new(palette.palette_id())
            .z_index(25)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(dialog_sem)
            .style(command_surface_style(tokens))
            .render_slot(move |cx, rect, _| {
                if rect.width > 2.0 && divider_y + 1.0 < rect.y + rect.height {
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x + 1.0,
                            y: divider_y,
                            width: rect.width - 2.0,
                            height: 1.0,
                        },
                        0.0,
                        divider_color,
                    );
                }
            }),
        panel_rect,
    );

    let line_height = f64::from(tokens.line_height);
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let text = editor_text_part(
        palette.input(),
        placeholder,
        palette_text_style(tokens, tokens.fg_muted),
        TextEditPaintStyle::new(palette_text_style(tokens, tokens.fg), selection, tokens.fg),
    )
    .with_insets(0.0, pad, 0.0, pad);
    tree.add_overlay_child(
        palette.palette_id(),
        PartSpec::new(input_id)
            .z_index(26)
            .interactive(true)
            .text_input(true)
            .cursor(CursorIcon::Text)
            .semantics(input_sem)
            .style(command_input_style(tokens))
            .text_part(text),
        input_rect,
    );

    let empty_style = palette_text_style(tokens, tokens.fg_muted);
    let is_empty = filtered.is_empty();
    let paint_empty_in_list = is_empty && palette.status_id().is_none();
    tree.add_overlay_child(
        palette.palette_id(),
        PartSpec::new(listbox_id)
            .z_index(26)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(listbox_sem)
            .render_slot(move |cx, rect, _| {
                if !paint_empty_in_list {
                    return;
                }
                let lh = line_height.min(rect.height);
                let text_rect = Rect {
                    x: rect.x + pad,
                    y: rect.y + (rect.height - lh) * 0.5,
                    width: (rect.width - 2.0 * pad).max(0.0),
                    height: lh,
                };
                if text_rect.width > 0.0 {
                    cx.draw_text_left_cow(text_rect, "No commands found", empty_style);
                }
            }),
        listbox_rect,
    );

    let item_style = command_item_style(tokens);
    let gap = f64::from(tokens.gap);
    let scrollbar_inset = thumb.map_or(0.0, |(_, rect)| rect.width + 2.0);
    let fg = tokens.fg;
    let fg_muted = tokens.fg_muted;
    let fg_disabled = tokens.fg_disabled;
    let base_label_style = palette_text_style(tokens, fg);
    let base_group_style = palette_text_style(tokens, fg_muted);
    let active_option = palette.active_option();

    tree.with_rounded_overlay_clip(listbox_rect, 0.0, |tree| {
        for (idx, (item, item_sem)) in visible
            .iter()
            .zip(sem_nodes.by_ref().take(visible.len()))
            .enumerate()
        {
            let row_rect = Rect {
                x: listbox_rect.x,
                y: listbox_rect.y + (first + idx) as f64 * stride - offset,
                width: listbox_rect.width,
                height: row_h,
            };
            let highlighted = !item.disabled && palette.highlighted() == Some(item.id);
            let pressed = !item.disabled && palette.is_pressed(item.id);
            let label = item.label.clone();
            let group = item.group.clone();
            let mut label_style = base_label_style;
            label_style.rgb = GeistTokens::rgb(if item.disabled { fg_disabled } else { fg });
            let mut group_style = base_group_style;
            group_style.rgb = GeistTokens::rgb(if item.disabled { fg_disabled } else { fg_muted });

            tree.add_overlay_child(
                listbox_id,
                PartSpec::new(item.id)
                    .z_index(27)
                    .interactive(!item.disabled)
                    .cursor(if item.disabled {
                        CursorIcon::NotAllowed
                    } else {
                        CursorIcon::Pointer
                    })
                    .state(
                        PartState::new()
                            .with_flag(PartStateFlags::HIGHLIGHTED, highlighted)
                            .with_flag(PartStateFlags::FOCUSED, active_option == Some(item.id))
                            .with_flag(PartStateFlags::PRESSED, pressed)
                            .with_flag(PartStateFlags::DISABLED, item.disabled),
                    )
                    .semantics(item_sem)
                    .style(item_style.clone())
                    .render_slot(move |cx, rect, _| {
                        let lh = line_height.min(rect.height);
                        let y = rect.y + (rect.height - lh) * 0.5;
                        let inner_w = (rect.width - 2.0 * pad - scrollbar_inset).max(0.0);
                        if inner_w <= 0.0 || lh <= 0.0 {
                            return;
                        }
                        let mut label_w = inner_w;
                        if let Some(group) = &group
                            && !group.is_empty()
                            && inner_w > 96.0
                        {
                            let group_w = (inner_w * 0.28).clamp(48.0, 96.0);
                            label_w = (inner_w - group_w - gap).max(0.0);
                            cx.draw_text_aligned(
                                Rect {
                                    x: rect.x + pad + inner_w - group_w,
                                    y,
                                    width: group_w,
                                    height: lh,
                                },
                                group.clone(),
                                group_style,
                                TextAlign::Right,
                            );
                        }
                        if label_w > 0.0 {
                            cx.draw_text_aligned(
                                Rect {
                                    x: rect.x + pad,
                                    y,
                                    width: label_w,
                                    height: lh,
                                },
                                label.clone(),
                                label_style,
                                TextAlign::Left,
                            );
                        }
                    }),
                row_rect,
            );
        }
    });
    if let Some(button) = palette.close_button()
        && let Some(close_sem) = sem_nodes.next()
    {
        let icon = Some(LucideIcon::X.icon());
        let fg = tokens.fg;
        let size = f64::from(tokens.icon_size);
        tree.add_overlay_child(
            palette.palette_id(),
            PartSpec::new(button.id())
                .z_index(26)
                .interactive(true)
                .cursor(CursorIcon::Pointer)
                .state(PartState::new().with_flag(PartStateFlags::PRESSED, button.is_pressed()))
                .style(tokens.interactive_style())
                .semantics(close_sem)
                .render_slot(move |cx, rect, _| {
                    let size = size.min(rect.width).min(rect.height);
                    if size > 0.0
                        && let Some(icon) = &icon
                    {
                        cx.draw_svg(
                            Rect {
                                x: rect.x + (rect.width - size) * 0.5,
                                y: rect.y + (rect.height - size) * 0.5,
                                width: size,
                                height: size,
                            },
                            icon.clone(),
                            fg,
                        );
                    }
                }),
            layout.close,
        );
    }
    if let Some(status) = sem_nodes.next() {
        let id = status.id;
        tree.add_overlay_child(
            palette.palette_id(),
            PartSpec::new(id)
                .z_index(26)
                .semantics(status)
                .render_slot(move |cx, rect, _| {
                    if is_empty && rect.width > 2.0 * pad {
                        let lh = line_height.min(rect.height);
                        cx.draw_text_left_cow(
                            Rect {
                                x: rect.x + pad,
                                y: rect.y + (rect.height - lh) * 0.5,
                                width: rect.width - 2.0 * pad,
                                height: lh,
                            },
                            "No commands found",
                            empty_style,
                        );
                    }
                }),
            listbox_rect,
        );
    }
    if let Some((id, rect)) = thumb {
        let fg_muted = tokens.fg_muted;
        let active = tokens.fg;
        let show = palette.results_hovered() || palette.is_scrollbar_dragging();
        tree.add_overlay_child(
            palette.palette_id(),
            PartSpec::new(id)
                .z_index(28)
                .interactive(true)
                .cursor(CursorIcon::Grab)
                .state(
                    PartState::new()
                        .with_flag(PartStateFlags::PRESSED, palette.is_scrollbar_dragging()),
                )
                .semantics(
                    SemanticsNode::new(id, Role::ScrollBar, "Scroll commands")
                        .with_controls([listbox_id])
                        .with_orientation(Orientation::Vertical)
                        .with_numeric(scroll.offset_y(), 0.0, scroll.max_scroll_y(), stride),
                )
                .render_slot(move |cx, rect, state| {
                    if show || state.is_hovered() {
                        cx.fill_rounded_rect(
                            rect,
                            (rect.width * 0.5) as f32,
                            if state.is_pressed() { active } else { fg_muted },
                        );
                    }
                }),
            rect,
        );
    }
}
