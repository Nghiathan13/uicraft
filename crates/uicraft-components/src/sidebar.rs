//! Neutral Desktop Sidebar / Navigation Rail recipe (`expanded = 220px`, `collapsed = 48px`).
//! Spec: `item h=32 · font=12 · lh=16 · sidebar pad=8 · item gap=4 · r=8 · icon=16`.
//! Installed via `uicraft add sidebar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

pub const SIDEBAR_EXPANDED_WIDTH: f32 = 220.0;
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 48.0;
pub const SIDEBAR_HANDLE_HIT_WIDTH: f32 = 6.0;

pub fn sidebar_container_part(
    id: NodeId,
    height: f32,
    collapsed: bool,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    sidebar_container_part_with_width(
        id,
        SIDEBAR_EXPANDED_WIDTH,
        height,
        collapsed,
        aria_label,
        tokens,
    )
}

/// Sidebar container accepting a dynamic `width` (e.g. `resizable.primary_size() as f32`).
/// Automatically collapses to `SIDEBAR_COLLAPSED_WIDTH` (`48px`) when `collapsed == true`.
pub fn sidebar_container_part_with_width(
    id: NodeId,
    width: f32,
    height: f32,
    collapsed: bool,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let effective_width = if collapsed {
        SIDEBAR_COLLAPSED_WIDTH
    } else {
        width.max(SIDEBAR_COLLAPSED_WIDTH)
    };
    let mut layout = flex_col(tokens.gap * 0.5);
    layout.size = taffy::Size {
        width: taffy::Dimension::length(effective_width),
        height: taffy::Dimension::length(height),
    };
    layout.padding = taffy::Rect::length(tokens.pad_x);

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Navigation, aria_label))
        .style(Style::new().base(BoxStyle::new().bg(tokens.surface)))
}

/// Vertical drag-resize separator between `Sidebar` and main content (6px hit zone,
/// 2px line on hover or drag).
pub fn sidebar_resize_handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    height: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = tokens.clone();
    let dragging = resizable.is_dragging();

    PartSpec::new(handle_id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(SIDEBAR_HANDLE_HIT_WIDTH),
                height: taffy::Dimension::length(height),
            },
            ..Default::default()
        })
        .interactive(true)
        .cursor(CursorIcon::ColResize)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, dragging))
        .semantics(resizable.semantics_node("Resize sidebar", Rect::default()))
        .style(Style::new().when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 1.0, tokens.ring),
        ))
        .render_slot(move |cx, rect, state| {
            let active = dragging || state.flags.contains(PartStateFlags::PRESSED);
            let hovered = state.flags.contains(PartStateFlags::HOVER);
            let color = if active {
                t.ring
            } else if hovered {
                t.border_hover
            } else {
                return;
            };
            let thickness = 2.0;
            cx.fill_rounded_rect(
                Rect {
                    x: rect.x + ((rect.width - thickness) * 0.5).floor(),
                    y: rect.y,
                    width: thickness,
                    height: rect.height,
                },
                0.0,
                color,
            );
        })
}

/// Zero-footprint (`0px` layout gap) overlay drag separator straddling the exact right edge of the
/// sidebar (`x = sidebar_width - 3px`, `width = 6px`, `z_index = 10`), matching VS Code / Zed.
pub fn sidebar_resize_overlay_part(
    resizable: &Resizable,
    handle_id: NodeId,
    sidebar_width: f32,
    height: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let half = SIDEBAR_HANDLE_HIT_WIDTH * 0.5;
    let layout = taffy::Style {
        position: taffy::Position::Absolute,
        inset: taffy::Rect {
            left: taffy::LengthPercentageAuto::length((sidebar_width - half).max(0.0)),
            top: taffy::LengthPercentageAuto::length(0.0),
            right: taffy::LengthPercentageAuto::auto(),
            bottom: taffy::LengthPercentageAuto::auto(),
        },
        size: taffy::Size {
            width: taffy::Dimension::length(SIDEBAR_HANDLE_HIT_WIDTH),
            height: taffy::Dimension::length(height),
        },
        ..Default::default()
    };
    sidebar_resize_handle_part(resizable, handle_id, height, tokens)
        .layout(layout)
        .z_index(10)
}

pub fn sidebar_section_header_part(
    id: NodeId,
    title: impl Into<String>,
    collapsed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = if collapsed {
        String::new()
    } else {
        title.into()
    };
    let padding = f64::from(tokens.pad_x);
    let text_style =
        TextStyle::new(tokens.font_size - 1.0, GeistTokens::rgb(tokens.fg_muted)).weight(600);
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::length(if collapsed { 8.0 } else { 24.0 }),
            },
            ..Default::default()
        })
        .static_text(
            tokens
                .selectable_text(text, text_style, TextAlign::Left)
                .with_insets(
                    4.0,
                    padding,
                    (20.0 - f64::from(tokens.line_height)).max(0.0),
                    padding,
                ),
        )
}

pub fn sidebar_item_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new()
                .bg(tokens.surface_pressed)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new().text_color(GeistTokens::rgb(tokens.fg_disabled)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

/// Sidebar navigation item wired to a headless [`Button`] so `PRESSED`, `DISABLED`, `HOVER`,
/// `SELECTED`, and `FOCUS_VISIBLE` all stay 100% synchronized with `Button::handle_event`.
pub fn sidebar_item_button_part(
    button: &Button,
    label: &'static str,
    icon_svg: Option<&'static str>,
    active: bool,
    collapsed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    sidebar_item_part_inner(
        button.id(),
        label,
        icon_svg,
        active,
        button.is_pressed(),
        collapsed,
        button.is_disabled(),
        false,
        tokens,
    )
}

pub fn sidebar_item_part(
    id: NodeId,
    label: &'static str,
    icon_svg: Option<&'static str>,
    active: bool,
    collapsed: bool,
    disabled: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    sidebar_item_part_inner(
        id, label, icon_svg, active, false, collapsed, disabled, false, tokens,
    )
}

/// Link to an in-app destination. Route primary pointer presses, Enter and
/// semantic focus/click to the backing button while handling Tab in the host.
pub fn sidebar_link_part(
    button: &Button,
    label: &'static str,
    icon_svg: Option<&'static str>,
    current: bool,
    collapsed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = button.is_disabled();
    sidebar_item_part_inner(
        button.id(),
        label,
        icon_svg,
        current,
        button.is_pressed(),
        collapsed,
        disabled,
        current,
        tokens,
    )
    .semantics(
        SemanticsNode::new(button.id(), Role::Link, label)
            .with_current_page(current)
            .with_focusable(!disabled)
            .with_disabled(disabled),
    )
}

#[allow(clippy::too_many_arguments)]
fn sidebar_item_part_inner(
    id: NodeId,
    label: &'static str,
    icon_svg: Option<&'static str>,
    active: bool,
    pressed: bool,
    collapsed: bool,
    disabled: bool,
    current_marker: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = tokens.clone();
    let icon = icon_svg.and_then(|src| SvgIcon::parse(src).ok());
    let layout = if collapsed {
        tokens.icon_control_layout()
    } else {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::length(tokens.ctrl_height),
            },
            ..Default::default()
        }
    };

    PartSpec::new(id)
        .layout(layout)
        .interactive(!disabled)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, active)
                .with_flag(PartStateFlags::PRESSED, pressed)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(
            SemanticsNode::new(id, Role::Button, label)
                .with_pressed(if active {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                })
                .with_disabled(disabled),
        )
        .style(sidebar_item_style(tokens))
        .render_slot(move |cx, rect, state| {
            if current_marker {
                let height = (rect.height * 0.5).min(12.0);
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + 2.0,
                        y: rect.y + (rect.height - height) * 0.5,
                        width: 2.0,
                        height,
                    },
                    1.0,
                    t.fg,
                );
            }
            let fg = if disabled || state.flags.contains(PartStateFlags::DISABLED) {
                t.fg_disabled
            } else if active
                || pressed
                || state.flags.contains(PartStateFlags::HOVER)
                || state.flags.contains(PartStateFlags::PRESSED)
            {
                t.fg
            } else {
                t.fg_muted
            };
            let icon_sz = t.icon_size as f64;
            if collapsed {
                if let Some(svg) = &icon {
                    cx.draw_svg(
                        Rect {
                            x: rect.x + ((rect.width - icon_sz) * 0.5).round(),
                            y: rect.y + ((rect.height - icon_sz) * 0.5).round(),
                            width: icon_sz,
                            height: icon_sz,
                        },
                        svg.clone(),
                        fg,
                    );
                } else if let Some(ch) = label.chars().next() {
                    cx.draw_text_line(rect, ch.to_string(), t.control_text(fg), TextAlign::Center);
                }
            } else {
                let mut x = rect.x + t.pad_x as f64;
                if let Some(svg) = &icon {
                    cx.draw_svg(
                        Rect {
                            x,
                            y: rect.y + ((rect.height - icon_sz) * 0.5).round(),
                            width: icon_sz,
                            height: icon_sz,
                        },
                        svg.clone(),
                        fg,
                    );
                    x += icon_sz + t.gap as f64;
                }
                let lh = t.line_height as f64;
                cx.draw_text_left(
                    Rect {
                        x,
                        y: rect.y + ((rect.height - lh) * 0.5).round(),
                        width: (rect.x + rect.width - x - t.pad_x as f64).max(0.0),
                        height: lh,
                    },
                    label,
                    t.control_text(fg),
                );
            }
        })
}

/// WAI-ARIA APG Vertical `TabList` container for sidebar navigation views (`↑`/`↓`/`Home`/`End`).
pub fn sidebar_nav_tablist_part(
    id: NodeId,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_col(tokens.gap * 0.5);
    layout.size.width = taffy::Dimension::percent(1.0);

    PartSpec::new(id).layout(layout).semantics(
        SemanticsNode::new(id, Role::TabList, aria_label).with_orientation(Orientation::Vertical),
    )
}

/// WAI-ARIA APG Vertical `Tab` item wired to `Tabs::vertical(...)`:
/// emits `Role::Tab` with `aria-selected`, `aria-controls(panel_id)`, `aria-posinset`/`setsize`,
/// plus full `SELECTED` / `HOVER` / `PRESSED` / `DISABLED` / `FOCUS_VISIBLE` states.
#[allow(clippy::too_many_arguments)]
pub fn sidebar_tab_item_part(
    tabs: &Tabs,
    id: NodeId,
    label: &'static str,
    icon_svg: Option<&'static str>,
    panel_id: NodeId,
    collapsed: bool,
    disabled: bool,
    pos_in_set: usize,
    set_size: usize,
    tokens: &GeistTokens,
) -> PartSpec {
    let active = tabs.is_selected(id);
    let pressed = tabs.is_pressed(id);
    sidebar_item_part_inner(
        id, label, icon_svg, active, pressed, collapsed, disabled, false, tokens,
    )
    .semantics(
        SemanticsNode::new(id, Role::Tab, label)
            .with_selected(active)
            .with_controls([panel_id])
            .with_pos_in_set(pos_in_set)
            .with_set_size(set_size)
            .with_disabled(disabled),
    )
}

fn sidebar_toggle_style(tokens: &GeistTokens) -> Style {
    tokens.themed("sidebar", ThemeRole::Control).when(
        PartStateFlags::NONE,
        BoxStyle::new().border(0.0, Color::TRANSPARENT),
    )
}

/// Sidebar collapse/expand toggle wired to a headless [`Button`] with full `PRESSED`/`DISABLED`
/// states, `aria-expanded`, and `aria-controls(sidebar_id)`.
pub fn sidebar_toggle_button_part(
    button: &Button,
    sidebar_id: NodeId,
    collapsed: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    sidebar_toggle_part_inner(
        button.id(),
        Some(sidebar_id),
        collapsed,
        button.is_pressed(),
        button.is_disabled(),
        tokens,
    )
}

pub fn sidebar_toggle_part(id: NodeId, collapsed: bool, tokens: &GeistTokens) -> PartSpec {
    sidebar_toggle_part_inner(id, None, collapsed, false, false, tokens)
}

fn sidebar_toggle_part_inner(
    id: NodeId,
    sidebar: Option<NodeId>,
    collapsed: bool,
    pressed: bool,
    disabled: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = if collapsed {
        "Expand sidebar"
    } else {
        "Collapse sidebar"
    };
    let icon = if collapsed {
        LucideIcon::PanelLeftOpen
    } else {
        LucideIcon::PanelLeftClose
    }
    .icon();
    let color = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let size = f64::from(tokens.icon_size);
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(!disabled)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, pressed)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(
            SemanticsNode::new(id, Role::Button, label)
                .with_expanded(!collapsed)
                .with_controls(sidebar)
                .with_focusable(!disabled)
                .with_disabled(disabled),
        )
        .style(sidebar_toggle_style(tokens))
        .render_slot(move |cx, rect, _| {
            cx.draw_svg(
                Rect {
                    x: rect.x + ((rect.width - size) * 0.5).round(),
                    y: rect.y + ((rect.height - size) * 0.5).round(),
                    width: size,
                    height: size,
                },
                icon.clone(),
                color,
            );
        })
}
