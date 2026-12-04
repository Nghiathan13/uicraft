//! Neutral Breadcrumb recipe — hierarchical path links (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add breadcrumb`. Override `.style(tokens.themed_only("breadcrumb", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::icons::{LucideIcon, with_centered_icon};
use super::tokens::GeistTokens;

fn item_style(is_current: bool, tokens: &GeistTokens) -> Style {
    let fg = if is_current {
        tokens.fg
    } else {
        tokens.fg_muted
    };
    let style = Style::new().base(
        BoxStyle::new()
            .bg(Color::TRANSPARENT)
            .radius(tokens.radius_ctrl)
            .text(tokens.font_size, is_current, GeistTokens::rgb(fg)),
    );
    if is_current {
        return tokens.themed_only("breadcrumb.current", style);
    }
    tokens.themed_only(
        "breadcrumb",
        style
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new()
                    .bg(tokens.surface_hover)
                    .text_color(GeistTokens::rgb(tokens.fg)),
            )
            .when(
                PartStateFlags::PRESSED,
                BoxStyle::new().bg(tokens.surface_pressed),
            )
            .when(
                PartStateFlags::DISABLED,
                BoxStyle::new()
                    .bg(Color::TRANSPARENT)
                    .text_color(GeistTokens::rgb(tokens.fg_disabled)),
            )
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
            ),
    )
}

pub fn breadcrumb_navigation_part(trail: &Breadcrumb, label: &'static str) -> PartSpec {
    PartSpec::new(trail.id()).semantics(trail.navigation_semantics(label, Rect::default()))
}

pub fn breadcrumb_item_width(
    item: &BreadcrumbItem,
    is_current: bool,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let resolved = item_style(is_current, tokens).resolve(&PartState::new());
    let text = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(is_current),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..tokens.control_text(tokens.fg)
    };
    let width = engine.measure_text(&item.label, text, None, scale).width;
    f64::from(width + 2.0 * tokens.pad_x).ceil()
}

pub fn breadcrumb_item_part(
    item: &BreadcrumbItem,
    is_current: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = !is_current && item.disabled;
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(!is_current)
        .cursor(if is_current {
            CursorIcon::Default
        } else if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
        .text(item.label.clone())
        .semantics(item.semantics_node(is_current, Rect::default()))
        .style(item_style(is_current, tokens))
}

pub fn breadcrumb_trail_item_part(
    trail: &Breadcrumb,
    item: &BreadcrumbItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let current = trail.current_item().is_some_and(|page| page.id == item.id);
    let mut part = breadcrumb_item_part(item, current, layout, tokens);
    part.state = part
        .state
        .with_flag(PartStateFlags::PRESSED, trail.pressed() == Some(item.id));
    part
}

pub fn breadcrumb_separator_part(id: NodeId, tokens: &GeistTokens) -> PartSpec {
    let style = Style::new().base(BoxStyle::new().text(
        tokens.font_size,
        false,
        GeistTokens::rgb(tokens.fg_muted),
    ));
    with_centered_icon(
        PartSpec::new(id),
        LucideIcon::ChevronRight.icon(),
        style,
        tokens,
    )
}
