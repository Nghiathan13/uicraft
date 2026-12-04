//! Geist disclosure navigation with ordinary links and 32px triggers.
//! Install with `uicraft add navigation-menu`.

use uicraft::prelude::*;

use super::icons::{disclosure_icon, label_with_icon_size, with_trailing_icon};
use super::tokens::{GeistTokens, ThemeRole};

fn trigger_style(tokens: &GeistTokens) -> Style {
    tokens
        .themed("navigation_menu", ThemeRole::Control)
        .when(
            PartStateFlags::OPEN,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::OPEN | PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
}

pub fn nav_trigger_size(
    item: &NavMenuItem,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let style = trigger_style(tokens).resolve(&PartState::new());
    label_with_icon_size(&item.label, &style, tokens, engine, scale)
}

pub fn nav_trigger_part(
    menu: &NavigationMenu,
    index: usize,
    item: &NavMenuItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let open = menu.active_index() == Some(index);
    let semantics = menu
        .trigger_semantics(index, Rect::default())
        .filter(|node| node.id == item.trigger_id)
        .unwrap_or_else(|| {
            SemanticsNode::new(item.trigger_id, Role::Button, item.label.clone())
                .with_expanded(open)
                .with_disabled(item.disabled)
        });
    let part = PartSpec::new(item.trigger_id)
        .layout(layout)
        .interactive(true)
        .cursor(if item.disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, open)
                .with_flag(
                    PartStateFlags::PRESSED,
                    menu.pressed() == Some(item.trigger_id),
                )
                .with_flag(PartStateFlags::DISABLED, item.disabled),
        )
        .semantics(semantics);
    with_trailing_icon(
        part,
        item.label.clone().into(),
        disclosure_icon(open),
        trigger_style(tokens),
        tokens,
    )
}

pub fn nav_content_part(menu: &NavigationMenu, tokens: &GeistTokens) -> Option<PartSpec> {
    let node = menu.content_semantics(Rect::default())?;
    Some(
        PartSpec::new(node.id)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(node)
            .style(tokens.themed("navigation_menu.viewport", ThemeRole::Overlay)),
    )
}

pub fn nav_link_part(
    menu: &NavigationMenu,
    link: &NavMenuLink,
    is_current: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut node = link.semantics_node(Rect::default());
    if is_current {
        node.label = format!("{} (current page)", link.label).into();
    }
    let style = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg))
                .text_underline(true)
                .text_overflow(TextOverflow::Ellipsis),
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
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        );
    PartSpec::new(link.id)
        .layout(layout)
        .interactive(true)
        .cursor(CursorIcon::Pointer)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, is_current)
                .with_flag(PartStateFlags::PRESSED, menu.pressed() == Some(link.id)),
        )
        .text(node.label.clone())
        .semantics(node)
        .style(tokens.themed_only("navigation_menu.link", style))
}
