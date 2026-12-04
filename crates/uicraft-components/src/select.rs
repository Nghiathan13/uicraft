//! Neutral Select recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add select`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::icons::{disclosure_icon, label_with_icon_size, with_centered_icon, with_trailing_icon};
use super::tokens::{GeistTokens, ThemeRole};

const POPUP_PADDING: f64 = 4.0;

pub fn select_trigger_style(tokens: &GeistTokens) -> Style {
    let pointer_states = PartStateFlags::HOVER | PartStateFlags::PRESSED;
    tokens
        .role_style(ThemeRole::Control)
        .map_variants(|flags, mut overlay| {
            if !(flags & pointer_states).is_empty() {
                return BoxStyle {
                    background: overlay.background,
                    ..BoxStyle::new()
                };
            }
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                overlay.border_color = None;
                overlay.border_width = None;
            }
            overlay
        })
        .when(
            PartStateFlags::OPEN,
            BoxStyle::new().bg(tokens
                .select_trigger_active
                .unwrap_or(tokens.surface_active)),
        )
        .when(
            PartStateFlags::OPEN | PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
}

pub fn select_option_style(tokens: &GeistTokens) -> Style {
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
            PartStateFlags::SELECTED,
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
            BoxStyle::new().text(
                tokens.font_size,
                false,
                GeistTokens::rgb(tokens.fg_disabled),
            ),
        )
}

fn option_label_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

/// Measure the natural listbox width, including option icons and inner padding.
pub fn select_popup_content_width(
    select: &Select,
    tokens: &GeistTokens,
    text_engine: &mut TextEngine,
    scale: f32,
    mut has_icon: impl FnMut(NodeId) -> bool,
) -> f64 {
    let style = option_label_style(tokens);
    let pixel_scale = f64::from(scale.max(0.01));
    let icon_width = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let icon_gap = f64::from(tokens.gap);
    let mut content_width: f64 = 0.0;
    for option in select.options() {
        let label = option.label.as_ref();
        let label_width = text_engine.measure_text(label, style, None, scale).width;
        // The renderer snaps both edges of the label independently.
        let label_width = (f64::from(label_width) * pixel_scale).ceil() / pixel_scale;
        let leading = if has_icon(option.id) {
            icon_width + if label.is_empty() { 0.0 } else { icon_gap }
        } else {
            0.0
        };
        content_width = content_width.max(leading + label_width);
    }
    (content_width + 2.0 * (POPUP_PADDING + f64::from(tokens.pad_x))).ceil()
}

/// Measure the selected value (or placeholder) and disclosure icon at the current scale.
pub fn select_trigger_size(
    select: &Select,
    placeholder: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let label = select
        .selected_option()
        .map_or(placeholder, |option| option.label.as_ref());
    select_trigger_label_size(label, tokens, engine, scale)
}

/// Measure an individual label to cache the natural width for that value.
pub fn select_trigger_label_size(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let style = select_trigger_style(tokens).resolve(&PartState::new());
    label_with_icon_size(label, &style, tokens, engine, scale)
}

pub fn select_trigger_part(
    select: &Select,
    trigger_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = select.selected_option().map_or_else(
        || placeholder.to_owned().into(),
        |option| option.label.clone(),
    );
    let (part, style) = select_trigger_base(select, trigger_id, placeholder, layout, tokens);
    with_trailing_icon(
        part,
        label,
        disclosure_icon(select.is_open()),
        style,
        tokens,
    )
}

/// Render an icon-only trigger with the same keyboard behavior and accessible name.
pub fn select_icon_trigger_part(
    select: &Select,
    trigger_id: NodeId,
    label: &str,
    icon: SvgIcon,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (part, style) = select_trigger_base(select, trigger_id, label, layout, tokens);
    with_centered_icon(part, icon, style, tokens)
}

fn select_trigger_base(
    select: &Select,
    trigger_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> (PartSpec, Style) {
    let mut semantics = select.trigger_semantics(placeholder.to_owned(), Rect::default());
    semantics.id = trigger_id;
    let mut style = select_trigger_style(tokens);
    if select.is_trigger_focused() && select.highlighted_id().is_some() {
        // While open, the active option draws the indicator for the focused trigger.
        style = style.when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(0.0, 0.0, tokens.ring),
        );
    }

    let part = PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(!select.is_disabled())
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, select.is_open())
                .with_flag(PartStateFlags::PRESSED, select.is_trigger_pressed())
                .with_flag(PartStateFlags::DISABLED, select.is_disabled()),
        )
        .semantics(semantics);
    (part, style)
}

/// Mount the open listbox and its options using the same Select state as the trigger.
pub fn mount_select_popup(
    tree: &mut UnstyledTree,
    select: &Select,
    trigger: Rect,
    width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_select_popup_with_icons(tree, select, trigger, width, viewport, tokens, |_| None);
}

/// Mount the listbox with an optional leading icon for each option ID.
pub fn mount_select_popup_with_icons(
    tree: &mut UnstyledTree,
    select: &Select,
    trigger: Rect,
    width: f64,
    viewport: Size,
    tokens: &GeistTokens,
    mut icon_for: impl FnMut(NodeId) -> Option<SvgIcon>,
) {
    if !select.is_open() {
        return;
    }
    let height = f64::from(tokens.ctrl_height);
    let padding = POPUP_PADDING;
    let popup = select
        .compute_popup_rect(
            trigger,
            Size {
                width,
                height: height * select.options().len() as f64 + padding * 2.0,
            },
            viewport,
        )
        .rect;
    let mut nodes = select
        .popup_semantics(popup, |_| Rect::default())
        .into_iter();
    let Some(listbox) = nodes.next() else { return };
    tree.add_overlay(
        PartSpec::new(listbox.id)
            .interactive(true)
            .semantics(listbox)
            .style(tokens.overlay_style()),
        popup,
    );
    let option_style = select_option_style(tokens);
    let content_padding = f64::from(tokens.pad_x);
    let icon_size = f64::from(tokens.icon_size);
    let icon_gap = f64::from(tokens.gap);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;
    let line_height = tokens.line_height;
    let label_style = option_label_style(tokens).overflow(TextOverflow::Ellipsis);
    for (index, option) in nodes.enumerate() {
        let id = option.id;
        let highlighted = select.highlighted_id() == Some(id);
        let label = option.label.clone();
        let icon = icon_for(id);
        tree.add_overlay_child(
            select.listbox_id(),
            PartSpec::new(id)
                .interactive(!option.disabled)
                .cursor(CursorIcon::Pointer)
                .state(
                    PartState::new()
                        .with_flag(PartStateFlags::DISABLED, option.disabled)
                        .with_flag(PartStateFlags::SELECTED, option.selected == Some(true))
                        .with_flag(
                            PartStateFlags::FOCUSED,
                            highlighted && select.is_trigger_focused(),
                        )
                        .with_flag(PartStateFlags::PRESSED, select.is_option_pressed(id)),
                )
                .semantics(option)
                .style(option_style.clone())
                .render_slot(move |cx, rect, state| {
                    let disabled = state.is_disabled();
                    let color = if disabled { fg_disabled } else { fg };
                    let mut label_rect = Rect {
                        x: rect.x + content_padding,
                        width: (rect.width - 2.0 * content_padding).max(0.0),
                        ..rect
                    };
                    let size = icon_size.min(label_rect.width).min(rect.height);
                    if let Some(icon) = &icon
                        && size > 0.0
                    {
                        cx.draw_svg(
                            Rect {
                                x: label_rect.x,
                                y: rect.y + (rect.height - size) * 0.5,
                                width: size,
                                height: size,
                            },
                            icon.clone(),
                            color,
                        );
                        let offset = (size + icon_gap).min(label_rect.width);
                        label_rect.x += offset;
                        label_rect.width -= offset;
                    }
                    if label_rect.width > 0.0 && !label.is_empty() {
                        label_rect.height = f64::from(line_height).min(rect.height);
                        label_rect.y = rect.y + (rect.height - label_rect.height) * 0.5;
                        let mut text_style = label_style;
                        text_style.rgb = GeistTokens::rgb(color);
                        cx.draw_text_aligned(
                            label_rect,
                            label.clone(),
                            text_style,
                            TextAlign::Left,
                        );
                    }
                }),
            Rect {
                x: popup.x + padding,
                y: popup.y + padding + index as f64 * height,
                width: (popup.width - padding * 2.0).max(0.0),
                height,
            },
        );
        tree.keep_focus_visible_on_press(id);
    }
}
