//! Desktop-native Frameless Titlebar recipe (`h=36 · font=12 · icon=16 · gap=8`).
//! Pairs with `WindowConfig::new(...).with_decorations(false)`, `cx.drag_window()`,
//! `cx.set_minimized()`, `cx.set_maximized()`, `cx.request_close()`, and Wave 9 `BackdropBlur`.
//! Installed via `uicraft add titlebar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::icons::{LucideIcon, with_centered_icon};
use super::tokens::{GeistTokens, ThemeRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitlebarWindowAction {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl TitlebarWindowAction {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Minimize => "Minimize window",
            Self::Maximize => "Maximize window",
            Self::Restore => "Restore window",
            Self::Close => "Close window",
        }
    }

    const fn icon(self) -> LucideIcon {
        match self {
            Self::Minimize => LucideIcon::Minus,
            Self::Maximize => LucideIcon::Square,
            Self::Restore => LucideIcon::Copy,
            Self::Close => LucideIcon::X,
        }
    }

    /// Apply an activated control to the window that owns this runtime context.
    pub fn apply(self, cx: &mut RuntimeCx) {
        match self {
            Self::Minimize => cx.set_minimized(true),
            Self::Maximize => cx.set_maximized(true),
            Self::Restore => cx.set_maximized(false),
            Self::Close => cx.request_close(),
        }
    }
}

/// Use this only on the drag surface. Winit needs the primary press to still be held.
pub fn titlebar_drag_requested(drag_id: NodeId, event: &InputEvent) -> bool {
    matches!(event, InputEvent::PointerDown {
        button: PointerButton::Primary,
        target: Some(target),
        ..
    } if *target == drag_id)
}

pub fn titlebar_height(tokens: &GeistTokens) -> f32 {
    tokens.ctrl_height + 4.0
}

pub fn titlebar_bar_style(tokens: &GeistTokens, glass: bool) -> Style {
    let mut base = BoxStyle::new()
        .bg(if glass {
            Color::from_rgba8(tokens.surface.r, tokens.surface.g, tokens.surface.b, 200)
        } else {
            tokens.surface
        })
        .border(1.0, tokens.border)
        .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg))
        .text_overflow(TextOverflow::Ellipsis);
    if glass {
        base = base.backdrop_blur(14.0, Color::from_rgba8(255, 255, 255, 10));
    }
    tokens.themed_only("titlebar_drag", Style::new().base(base))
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
                height: taffy::Dimension::length(titlebar_height(tokens)),
            },
            ..Default::default()
        })
        .interactive(true)
        .cursor(CursorIcon::Grab)
        .text(title_str.clone())
        .semantics(SemanticsNode::new(drag_id, Role::Label, title_str))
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
        .cursor(CursorIcon::Pointer)
        .text(symbol)
        .semantics(SemanticsNode::new(id, Role::Button, aria_label).with_focusable(true))
        .style(tokens.themed("titlebar", ThemeRole::Control))
}

/// A named window control using the shared Button interaction state.
pub fn titlebar_window_control_part(
    button: &Button,
    action: TitlebarWindowAction,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = button.is_disabled();
    let part = PartSpec::new(button.id())
        .layout(tokens.icon_control_layout())
        .interactive(true);
    with_centered_icon(
        part,
        action.icon().icon(),
        tokens.themed("titlebar", ThemeRole::Control),
        tokens,
    )
    .cursor(if disabled {
        CursorIcon::NotAllowed
    } else {
        CursorIcon::Pointer
    })
    .state(
        PartState::new()
            .with_flag(PartStateFlags::PRESSED, button.is_pressed())
            .with_flag(PartStateFlags::DISABLED, disabled),
    )
    .semantics(
        button
            .semantics_node(action.label(), Rect::default())
            .with_focusable(!disabled),
    )
}
