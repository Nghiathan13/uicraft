//! Neutral ContextMenu recipe — floating `Role::Menu` popup + nested submenus (`row_h=32 · font=12 · r=8`).
//! Installed via `uicraft add context-menu`. Override `.style(tokens.themed_only("context_menu", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

pub(crate) const POPUP_PADDING: f64 = 4.0;
const SUBMENU_GAP: f64 = 4.0;

#[derive(Clone, Copy)]
enum RowIndicator {
    None,
    Checkmark(bool),
    RadioDot(bool),
}

pub fn context_menu_panel_style(tokens: &GeistTokens) -> Style {
    tokens.themed("context_menu", ThemeRole::Overlay)
}

pub fn context_menu_item_style(tokens: &GeistTokens) -> Style {
    let default = Style::new()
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
            PartStateFlags::OPEN,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new().bg(tokens.surface_hover),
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
        );
    tokens.themed_only("context_menu_item", default)
}

fn item_label_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

fn has_indicator_column(items: &[MenuItem]) -> bool {
    items.iter().any(|item| {
        matches!(
            item.kind,
            MenuItemKind::Checkbox { .. } | MenuItemKind::Radio { .. }
        )
    })
}

fn has_submenu_column(items: &[MenuItem]) -> bool {
    items
        .iter()
        .any(|item| matches!(item.kind, MenuItemKind::Submenu { .. }))
}

/// Measure the natural popup width for `items`, reserving leading check/radio and trailing submenu columns.
pub fn context_menu_width(
    items: &[MenuItem],
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let resolved = context_menu_item_style(tokens).resolve(&PartState::new());
    let base_style = item_label_style(tokens);
    let style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..base_style
    };
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let mut label_width: f64 = 0.0;
    for item in items {
        let width = engine
            .measure_text_aligned(&item.label, style, TextAlign::Left, None, scale)
            .width;
        let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
        label_width = label_width.max(width);
    }

    let icon_size = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let gap = f64::from(tokens.gap);
    let leading = if has_indicator_column(items) {
        icon_size + gap
    } else {
        0.0
    };
    let trailing = if has_submenu_column(items) {
        gap + icon_size
    } else {
        0.0
    };
    (label_width + leading + trailing + 2.0 * (POPUP_PADDING + f64::from(tokens.pad_x))).ceil()
}

pub fn context_menu_item_part(
    item: &MenuItem,
    highlighted: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let semantics = item.semantics_node(Rect::default(), None);
    let part = PartSpec::new(item.id)
        .interactive(true)
        .cursor(if item.disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::HOVER, highlighted)
                .with_flag(PartStateFlags::DISABLED, item.disabled),
        )
        .semantics(semantics);
    let one_item = std::slice::from_ref(item);
    MenuOverlayTheme::new(tokens).row_content(
        part,
        item,
        item.label.clone(),
        has_indicator_column(one_item),
        has_submenu_column(one_item),
    )
}

pub(crate) fn compute_submenu_rect(
    parent_item: Rect,
    popup_size: Size,
    viewport: Size,
    vp_pad: f64,
) -> Rect {
    let right_x = parent_item.x + parent_item.width + SUBMENU_GAP;
    let left_x = parent_item.x - SUBMENU_GAP - popup_size.width;
    let space_right = viewport.width - vp_pad - right_x;
    let space_left = parent_item.x - SUBMENU_GAP - vp_pad;
    let raw_x = if space_right >= popup_size.width || space_right >= space_left {
        right_x
    } else {
        left_x
    };
    let max_x = (viewport.width - vp_pad - popup_size.width).max(vp_pad);
    let max_y = (viewport.height - vp_pad - popup_size.height).max(vp_pad);
    Rect {
        x: raw_x.clamp(vp_pad, max_x),
        y: (parent_item.y - POPUP_PADDING).clamp(vp_pad, max_y),
        width: popup_size.width,
        height: popup_size.height,
    }
}

fn resting_chevron_color(tokens: &GeistTokens, panel_bg: Color) -> Color {
    if meets_wcag(tokens.fg_muted, panel_bg, WcagLevel::UiComponent)
        && meets_wcag(
            tokens.fg_muted,
            tokens.surface_hover,
            WcagLevel::UiComponent,
        )
        && meets_wcag(
            tokens.fg_muted,
            tokens.surface_active,
            WcagLevel::UiComponent,
        )
    {
        tokens.fg_muted
    } else {
        tokens.fg
    }
}

pub(crate) struct MenuOverlayTheme {
    panel_style: Style,
    item_style: Style,
    content_padding: f64,
    icon_size: f64,
    gap: f64,
    fg: Color,
    fg_disabled: Color,
    muted_chevron: Color,
    line_height: f32,
    label_style: TextStyle,
    checkmark_icon: Option<SvgIcon>,
    chevron_icon: Option<SvgIcon>,
}

impl MenuOverlayTheme {
    pub(crate) fn new(tokens: &GeistTokens) -> Self {
        let panel_style = context_menu_panel_style(tokens);
        let resolved_panel = panel_style.resolve(&PartState::new());
        let panel_bg = match resolved_panel.background {
            Some(Background::Solid(color)) => color,
            _ => tokens.surface,
        };
        Self {
            panel_style,
            item_style: context_menu_item_style(tokens),
            content_padding: f64::from(tokens.pad_x),
            icon_size: f64::from(tokens.icon_size),
            gap: f64::from(tokens.gap),
            fg: tokens.fg,
            fg_disabled: tokens.fg_disabled,
            muted_chevron: resting_chevron_color(tokens, panel_bg),
            line_height: tokens.line_height,
            label_style: item_label_style(tokens).overflow(TextOverflow::Ellipsis),
            checkmark_icon: Some(LucideIcon::Check.icon()),
            chevron_icon: Some(LucideIcon::ChevronRight.icon()),
        }
    }

    fn row_content(
        &self,
        part: PartSpec,
        item: &MenuItem,
        label: std::borrow::Cow<'static, str>,
        has_leading: bool,
        has_trailing: bool,
    ) -> PartSpec {
        let content_padding = self.content_padding;
        let icon_size = self.icon_size;
        let gap = self.gap;
        let fg = self.fg;
        let fg_disabled = self.fg_disabled;
        let muted_chevron = self.muted_chevron;
        let line_height = self.line_height;
        let label_style = self.label_style;
        let indicator = match &item.kind {
            MenuItemKind::Checkbox { checked } => RowIndicator::Checkmark(*checked),
            MenuItemKind::Radio { selected, .. } => RowIndicator::RadioDot(*selected),
            MenuItemKind::Action | MenuItemKind::Submenu { .. } => RowIndicator::None,
        };
        let is_submenu = matches!(item.kind, MenuItemKind::Submenu { .. });
        let checkmark = self.checkmark_icon.clone();
        let chevron = self.chevron_icon.clone();
        part.style(self.item_style.clone())
            .render_slot(move |cx, rect, state| {
                let is_disabled = state.is_disabled();
                let color = if is_disabled { fg_disabled } else { fg };
                let mut text_x = rect.x + content_padding;
                let mut avail_w = (rect.width - 2.0 * content_padding).max(0.0);

                if has_leading && avail_w > 0.0 {
                    let slot_sz = icon_size.min(rect.height).min(avail_w);
                    let ind_rect = Rect {
                        x: text_x,
                        y: rect.y + (rect.height - slot_sz) * 0.5,
                        width: slot_sz,
                        height: slot_sz,
                    };
                    match indicator {
                        RowIndicator::Checkmark(true) => {
                            if let Some(icon) = &checkmark {
                                cx.draw_svg(ind_rect, icon.clone(), color);
                            }
                        }
                        RowIndicator::RadioDot(true) => {
                            let dot_sz = (slot_sz * 0.375).clamp(4.0, 6.0).min(slot_sz);
                            let dot_rect = Rect {
                                x: ind_rect.x + (slot_sz - dot_sz) * 0.5,
                                y: ind_rect.y + (slot_sz - dot_sz) * 0.5,
                                width: dot_sz,
                                height: dot_sz,
                            };
                            cx.fill_rounded_rect(dot_rect, (dot_sz * 0.5) as f32, color);
                        }
                        RowIndicator::Checkmark(false)
                        | RowIndicator::RadioDot(false)
                        | RowIndicator::None => {}
                    }
                    let advance = (slot_sz + gap).min(avail_w);
                    text_x += advance;
                    avail_w -= advance;
                }

                if has_trailing && avail_w > 0.0 {
                    let slot_sz = icon_size.min(rect.height).min(avail_w);
                    if is_submenu && let Some(icon) = &chevron {
                        let chevron_color = if is_disabled {
                            fg_disabled
                        } else if state.is_hovered() || state.is_focused() || state.is_open() {
                            fg
                        } else {
                            muted_chevron
                        };
                        let chevron_rect = Rect {
                            x: rect.x + rect.width - content_padding - slot_sz,
                            y: rect.y + (rect.height - slot_sz) * 0.5,
                            width: slot_sz,
                            height: slot_sz,
                        };
                        cx.draw_svg(chevron_rect, icon.clone(), chevron_color);
                    }
                    let reserve = (slot_sz + gap).min(avail_w);
                    avail_w -= reserve;
                }

                let label_h = f64::from(line_height).min(rect.height);
                if avail_w > 0.0 && label_h > 0.0 && !label.is_empty() {
                    let label_rect = Rect {
                        x: text_x,
                        y: rect.y + (rect.height - label_h) * 0.5,
                        width: avail_w,
                        height: label_h,
                    };
                    let mut text_style = label_style;
                    text_style.rgb = GeistTokens::rgb(color);
                    cx.draw_text_aligned(label_rect, label.clone(), text_style, TextAlign::Left);
                }
            })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mount_level(
        &self,
        tree: &mut UnstyledTree,
        menu_sem: SemanticsNode,
        items: &[MenuItem],
        item_sems: Vec<SemanticsNode>,
        popup: Rect,
        z: i32,
        active_focus_id: Option<NodeId>,
        open_child_parent_id: Option<NodeId>,
        row_h: f64,
        scroll_offset: f64,
        pressed_id: Option<NodeId>,
    ) {
        let level_menu_id = menu_sem.id;
        tree.add_overlay(
            PartSpec::new(level_menu_id)
                .z_index(z)
                .interactive(true)
                .cursor(CursorIcon::Default)
                .semantics(menu_sem)
                .style(self.panel_style.clone()),
            popup,
        );

        let has_leading = has_indicator_column(items);
        let has_trailing = has_submenu_column(items);
        let rows = menu_rows_rect(popup);
        tree.with_rounded_overlay_clip(rows, 0.0, |tree| {
            for (index, (item, item_sem)) in items.iter().zip(item_sems).enumerate() {
                let id = item.id;
                let disabled = item.disabled;
                let focused = active_focus_id == Some(id);
                let open_sub = !disabled && open_child_parent_id == Some(id);
                let label = item_sem.label.clone();
                let part = PartSpec::new(id)
                    .z_index(z)
                    .interactive(true)
                    .cursor(if disabled {
                        CursorIcon::NotAllowed
                    } else {
                        CursorIcon::Pointer
                    })
                    .state(
                        PartState::new()
                            .with_flag(PartStateFlags::DISABLED, disabled)
                            .with_flag(PartStateFlags::FOCUSED, focused)
                            .with_flag(PartStateFlags::PRESSED, pressed_id == Some(id))
                            .with_flag(PartStateFlags::OPEN, open_sub),
                    )
                    .semantics(item_sem);
                tree.add_overlay_child(
                    level_menu_id,
                    self.row_content(part, item, label, has_leading, has_trailing),
                    Rect {
                        x: rows.x,
                        y: rows.y + index as f64 * row_h - scroll_offset,
                        width: rows.width,
                        height: row_h,
                    },
                );
                tree.keep_focus_visible_on_press(id);
            }
        });
    }
}

pub(crate) fn compute_menu_popup_rect(
    anchor: Rect,
    size: Size,
    viewport: Size,
    row_h: f64,
) -> Rect {
    let options = PopupOptions::default();
    let pad = options.viewport_padding;
    let available = (viewport.height - 2.0 * pad).max(0.0);
    let room = match compute_popup_position(anchor, size, viewport, options).side {
        PopupSide::Top => anchor.y - options.offset - pad,
        PopupSide::Bottom => viewport.height - anchor.y - anchor.height - options.offset - pad,
    };
    let min_height = (row_h + 2.0 * POPUP_PADDING).min(available);
    let height = size.height.min(room.clamp(min_height, available));
    compute_popup_position(anchor, Size { height, ..size }, viewport, options).rect
}

pub(crate) fn menu_rows_rect(popup: Rect) -> Rect {
    let pad_y = POPUP_PADDING.min(popup.height * 0.25);
    let pad_x = POPUP_PADDING.min(popup.width * 0.25);
    Rect {
        x: popup.x + pad_x,
        y: popup.y + pad_y,
        width: popup.width - 2.0 * pad_x,
        height: popup.height - 2.0 * pad_y,
    }
}

/// Route input with the current menu viewports for wheel and focus scrolling.
pub fn handle_context_menu_event(
    tree: &UnstyledTree,
    menu: &mut ContextMenu,
    event: &InputEvent,
    trigger_region: Rect,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    for depth in 0..menu.open_depth() {
        if let Some(popup) = menu.level_menu_id(depth).and_then(|id| tree.bounds_of(id)) {
            menu.set_level_viewport(
                depth,
                f64::from(tokens.ctrl_height),
                menu_rows_rect(popup).height,
            );
        }
    }
    menu.handle_event(event, trigger_region)
}

/// Mount the open `ContextMenu` root panel and any open nested submenus (`Role::Menu` / `Role::MenuItem`).
pub fn mount_context_menu(
    tree: &mut UnstyledTree,
    menu: &ContextMenu,
    width_for: impl Fn(NodeId) -> f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !menu.is_open() {
        return;
    }

    let row_h = f64::from(tokens.ctrl_height);
    let padding = POPUP_PADDING;
    let vp_pad = PopupOptions::default().viewport_padding;
    let available_w = (viewport.width - 2.0 * vp_pad).max(0.0);
    let max_h = (viewport.height - 2.0 * vp_pad).max(0.0);
    let theme = MenuOverlayTheme::new(tokens);
    let active_focus_id = menu.focused_item();

    let mut sem_nodes = menu.semantics_nodes(|_| Rect::default()).into_iter();

    for depth in 0..menu.open_depth() {
        let Some(menu_sem) = sem_nodes.next() else {
            break;
        };
        let Some(items) = menu.level_items(depth) else {
            break;
        };
        let level_menu_id = menu_sem.id;
        let popup_w = width_for(level_menu_id).max(0.0).min(available_w);
        let popup_h = (row_h * items.len() as f64 + padding * 2.0).min(max_h);
        let popup_size = Size {
            width: popup_w,
            height: popup_h,
        };
        let popup = if depth == 0 {
            let point = menu.anchor_point();
            let anchor = tree.overlay_local_rect(Rect {
                x: point.x,
                y: point.y,
                width: 1.0,
                height: 1.0,
            });
            compute_menu_popup_rect(anchor, popup_size, viewport, row_h)
        } else {
            let parent_rect = menu
                .level_parent_item_id(depth)
                .and_then(|pid| tree.visible_bounds_of(pid))
                .unwrap_or_default();
            compute_submenu_rect(parent_rect, popup_size, viewport, vp_pad)
        };

        let item_sems: Vec<SemanticsNode> = sem_nodes.by_ref().take(items.len()).collect();
        theme.mount_level(
            tree,
            menu_sem,
            items,
            item_sems,
            popup,
            28 + depth as i32,
            active_focus_id,
            menu.level_parent_item_id(depth + 1),
            row_h,
            menu.level_scroll_offset(depth, row_h, menu_rows_rect(popup).height),
            menu.pressed_item(),
        );
    }
}
