//! Neutral MenuBar recipe — horizontal desktop menu bar (`h=32 · font=12 · r=8`) + floating menus.
//! Installed via `uicraft add menubar`. Override `.style(tokens.themed_only("menubar", ...))` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::context_menu::{
    MenuOverlayTheme, POPUP_PADDING, compute_menu_popup_rect, compute_submenu_rect, menu_rows_rect,
};
use super::tokens::GeistTokens;

const BAR_PADDING: f64 = 4.0;
const BAR_GAP: f64 = 4.0;

pub fn menubar_container_style(tokens: &GeistTokens) -> Style {
    let bg = tokens.surface_elevated;

    tokens.themed_only(
        "menubar_container",
        Style::new().base(
            BoxStyle::new()
                .bg(bg)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl),
        ),
    )
}

pub fn menubar_trigger_style(tokens: &GeistTokens) -> Style {
    tokens.themed_only(
        "menubar",
        Style::new()
            .base(
                BoxStyle::new()
                    .bg(Color::TRANSPARENT)
                    .radius(tokens.radius_ctrl)
                    .text_align(TextAlign::Center)
                    .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
            )
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new().bg(tokens.surface_hover),
            )
            .when(
                PartStateFlags::OPEN,
                BoxStyle::new().bg(tokens.surface_active),
            )
            .when(
                PartStateFlags::PRESSED,
                BoxStyle::new().bg(tokens.surface_pressed),
            )
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
            )
            .when(
                PartStateFlags::DISABLED,
                BoxStyle::new()
                    .bg(Color::TRANSPARENT)
                    .border(0.0, Color::TRANSPARENT)
                    .text(
                        tokens.font_size,
                        false,
                        GeistTokens::rgb(tokens.fg_disabled),
                    ),
            ),
    )
}

pub fn menubar_trigger_part(
    entry: &MenuBarEntry,
    is_open: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    menubar_trigger_with_press(entry, is_open, false, layout, tokens)
}

fn menubar_trigger_with_press(
    entry: &MenuBarEntry,
    is_open: bool,
    pressed: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let active_open = is_open && !entry.disabled;
    let mut semantics = SemanticsNode::new(entry.trigger_id, Role::MenuItem, entry.label.clone())
        .with_has_popup(PopupKind::Menu)
        .with_expanded(active_open)
        .with_disabled(entry.disabled)
        .with_focusable_when_disabled(entry.disabled);
    if active_open {
        semantics = semantics.with_controls([entry.menu_id]);
    }
    PartSpec::new(entry.trigger_id)
        .layout(layout)
        .interactive(true)
        .cursor(if entry.disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, active_open)
                .with_flag(PartStateFlags::PRESSED, pressed)
                .with_flag(PartStateFlags::DISABLED, entry.disabled),
        )
        .text(entry.label.clone())
        .semantics(semantics)
        .style(menubar_trigger_style(tokens))
}

/// Measure the natural width of each top-level `MenuBar` trigger across interactive states without clipping.
pub fn menubar_trigger_widths(
    bar: &MenuBar,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Vec<f64> {
    let style = menubar_trigger_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let states = [
        PartStateFlags::NONE,
        PartStateFlags::HOVER,
        PartStateFlags::PRESSED,
        PartStateFlags::OPEN,
        PartStateFlags::DISABLED,
    ];
    bar.entries()
        .iter()
        .map(|entry| {
            let max_text = states
                .into_iter()
                .map(|flags| {
                    let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                    let text = TextStyle {
                        size: resolved.font_size.unwrap_or(tokens.font_size),
                        bold: resolved.font_bold.unwrap_or(false),
                        family: resolved.font_family.unwrap_or_default(),
                        weight: resolved.font_weight,
                        italic: resolved.font_italic.unwrap_or(false),
                        ..TextStyle::default()
                    };
                    let metrics = engine.measure_text_aligned(
                        &entry.label,
                        text,
                        resolved.text_align.unwrap_or(TextAlign::Center),
                        None,
                        scale,
                    );
                    (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
                })
                .fold(0.0, f64::max);
            (max_text + 2.0 * f64::from(tokens.pad_x)).ceil()
        })
        .collect()
}

/// Mount the horizontal `Role::MenuBar` container and its top-level `Role::MenuItem` triggers.
pub fn mount_menubar(
    tree: &mut UnstyledTree,
    bar: &MenuBar,
    bar_label: impl Into<Cow<'static, str>>,
    origin: Point,
    trigger_widths: &[f64],
    tokens: &GeistTokens,
) -> Rect {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let entries = bar.entries();
    let widths: Vec<f64> = (0..entries.len())
        .map(|idx| trigger_widths.get(idx).copied().unwrap_or(64.0).max(0.0))
        .collect();
    let gaps = entries.len().saturating_sub(1) as f64 * BAR_GAP;
    let bar_rect = Rect {
        x: origin.x,
        y: origin.y,
        width: BAR_PADDING * 2.0 + widths.iter().sum::<f64>() + gaps,
        height: ctrl_h + BAR_PADDING * 2.0,
    };

    let mut sem_nodes = bar
        .semantics_nodes(bar_label, bar_rect, |_| Rect::default())
        .into_iter();
    let Some(bar_sem) = sem_nodes.next() else {
        return bar_rect;
    };

    tree.add_overlay(
        PartSpec::new(bar.id())
            .z_index(1)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(bar_sem)
            .style(menubar_container_style(tokens)),
        bar_rect,
    );

    let mut cur_x = bar_rect.x + BAR_PADDING;
    for (idx, ((entry, width), entry_sem)) in entries
        .iter()
        .zip(widths)
        .zip(sem_nodes.by_ref().take(entries.len()))
        .enumerate()
    {
        let is_open = bar.active_entry_index() == Some(idx) && bar.is_open() && !entry.disabled;
        let item_rect = Rect {
            x: cur_x,
            y: bar_rect.y + BAR_PADDING,
            width,
            height: ctrl_h,
        };
        let part = menubar_trigger_with_press(
            entry,
            is_open,
            bar.pressed_item() == Some(entry.trigger_id),
            tokens.control_layout(width as f32),
            tokens,
        )
        .z_index(1)
        .semantics(entry_sem);
        tree.add_overlay_child(bar.id(), part, item_rect);
        cur_x += width + BAR_GAP;
    }

    bar_rect
}

/// Route input with the current dropdown and submenu viewports.
pub fn handle_menubar_event(
    tree: &UnstyledTree,
    bar: &mut MenuBar,
    event: &InputEvent,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    for depth in 0..bar.open_depth() {
        if let Some(popup) = bar.level_menu_id(depth).and_then(|id| tree.bounds_of(id)) {
            bar.set_level_viewport(
                depth,
                f64::from(tokens.ctrl_height),
                menu_rows_rect(popup).height,
            );
        }
    }
    bar.handle_event(event)
}

/// Mount the active `MenuBar` dropdown `Role::Menu` and any open nested submenus (`Role::Menu` / `Role::MenuItem`).
pub fn mount_menubar_menus(
    tree: &mut UnstyledTree,
    bar: &MenuBar,
    width_for: impl Fn(NodeId) -> f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !bar.is_open() {
        return;
    }
    let Some(trigger_id) = bar.active_trigger_id() else {
        return;
    };
    let trigger_rect = tree.bounds_of(trigger_id).unwrap_or_default();

    let row_h = f64::from(tokens.ctrl_height);
    let vp_pad = PopupOptions::default().viewport_padding;
    let available_w = (viewport.width - 2.0 * vp_pad).max(0.0);
    let max_h = (viewport.height - 2.0 * vp_pad).max(0.0);
    let theme = MenuOverlayTheme::new(tokens);
    let active_focus_id = bar.focused_item_id();

    let mut sem_nodes = bar
        .semantics_nodes("", Rect::default(), |_| Rect::default())
        .into_iter();
    let skip_bar = 1 + bar.entries().len();
    for _ in 0..skip_bar {
        if sem_nodes.next().is_none() {
            return;
        }
    }

    for depth in 0..bar.open_depth() {
        let Some(menu_sem) = sem_nodes.next() else {
            break;
        };
        let Some(items) = bar.level_items(depth) else {
            break;
        };
        let level_menu_id = menu_sem.id;
        let popup_w = width_for(level_menu_id).max(0.0).min(available_w);
        let popup_h = (row_h * items.len() as f64 + POPUP_PADDING * 2.0).min(max_h);
        let popup_size = Size {
            width: popup_w,
            height: popup_h,
        };
        let popup = if depth == 0 {
            compute_menu_popup_rect(trigger_rect, popup_size, viewport, row_h)
        } else {
            let parent_rect = bar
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
            bar.level_parent_item_id(depth + 1),
            row_h,
            bar.level_scroll_offset(depth, row_h, menu_rows_rect(popup).height),
            bar.pressed_item(),
        );
    }
}
