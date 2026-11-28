//! Desktop-native Frameless Titlebar recipe (`h=36 · font=12 · icon=16 · gap=8`).
//! Pairs with `WindowConfig::new(...).with_decorations(false)`, `cx.drag_window()`,
//! `cx.set_minimized()`, `cx.set_maximized()`, `cx.request_close()`, and Wave 9 `BackdropBlur`.
//! Installed via `uicraft add titlebar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn titlebar_bar_style(tokens: &GeistTokens, glass: bool) -> Style {
    let mut base = BoxStyle::new()
        .bg(if glass {
            Color::from_rgba8(tokens.surface.r, tokens.surface.g, tokens.surface.b, 200)
        } else {
            tokens.surface
        })
        .border(1.0, tokens.border)
        .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg));
    if glass {
        base = base.backdrop_blur(14.0, Color::from_rgba8(255, 255, 255, 10));
    }
    Style::new().base(base)
}

pub fn titlebar_drag_part(
    drag_id: NodeId,
    title: impl Into<String>,
    width: f32,
    glass: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let title_str = title.into();
    PartSpec::new(drag_id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(tokens.ctrl_height + 4.0),
            },
            ..Default::default()
        })
        .interactive(true)
        .text(title_str.clone())
        .semantics(SemanticsNode::new(drag_id, Role::Toolbar, title_str))
        .style(titlebar_bar_style(tokens, glass))
}

pub fn titlebar_window_btn(
    id: NodeId,
    symbol: &'static str,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .text(symbol)
        .semantics(SemanticsNode::new(id, Role::Button, aria_label))
        .style(tokens.interactive_style())
}
