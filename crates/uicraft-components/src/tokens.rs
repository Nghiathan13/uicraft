// Design tokens + theme roles resolved from a live `StyleSheet` (`styles/theme.toml`).
//
// Default control standard (4px spatial grid, `border-box`, neutral monochrome):
// - `ctrl_height = 32`, `font_size = 12`, `line_height = 16`
// - `pad_y = 8`, `pad_x = 8`, `radius_ctrl = 8`, `icon_size = 16`, `gap = 8`
// - Neutral controls keep their resting border. Their fills use `surface_hover`,
//   `surface_pressed` and `surface_active` (selected, checked or open).
//
// ## Theme roles (every registry component is driven by the theme)
//
// Each component resolves its part style in this order:
//
// 1. `[parts.<component>]` — a per-component override in the theme file.
// 2. `[parts.<role>]` — the shared semantic role (`button`, `input`, `switch`, `card`, `dialog`).
// 3. A neutral fallback built from the `[tokens]` colors/dimensions below.
//
// So editing `[parts.button]` restyles every interactive control, and
// `[parts.input]` restyles every text control, without touching Rust code.
//
// You own this file — customize colors, radii, or dimensions freely!

use std::collections::HashMap;

use uicraft::prelude::*;

use super::icons::LucideIcon;

/// Pointer target size shared by the default splitter and textarea resize grips.
pub(crate) const RESIZE_POINTER_TARGET_SIZE: f64 = 24.0;

/// Semantic role shared by every registry component.
///
/// The role key is the `[parts.<key>]` section used in `styles/theme.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeRole {
    /// Interactive control surface (buttons, tabs, menu items, chips…).
    Control,
    /// Text entry control (input, textarea, code editor, search field…).
    Input,
    /// Toggle / switch / checkbox track.
    Switch,
    /// Raised container surface (card, panel, list background…).
    Surface,
    /// Floating overlay (dialog, popover, dropdown, tooltip, toast…).
    Overlay,
}

impl ThemeRole {
    /// All roles in display order.
    pub const ALL: [Self; 5] = [
        Self::Control,
        Self::Input,
        Self::Switch,
        Self::Surface,
        Self::Overlay,
    ];

    /// `[parts.<key>]` section name in the theme file.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Control => "button",
            Self::Input => "input",
            Self::Switch => "switch",
            Self::Surface => "card",
            Self::Overlay => "dialog",
        }
    }

    /// Neutral fallback used when the theme does not define the component nor the role.
    pub fn fallback(self, tokens: &GeistTokens) -> Style {
        match self {
            Self::Control => control_fallback(tokens),
            Self::Input => input_fallback(tokens),
            Self::Switch => switch_fallback(tokens),
            Self::Surface => surface_fallback(tokens),
            Self::Overlay => overlay_fallback(tokens),
        }
    }
}

/// How the app resolves the active registry theme.
///
/// `System` is the default: it follows the OS color scheme and resolves to the
/// `geist-dark` / `geist-light` registry presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    /// Follow the OS color scheme (default; resolves through the registry presets).
    #[default]
    System,
    /// Always use the light registry preset.
    Light,
    /// Always use the dark registry preset.
    Dark,
}

impl ThemeMode {
    /// Cycle order for a single toggle button: `System -> Light -> Dark -> System`.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// Lucide icon (`currentColor` stroke) rendered by the theme toggle button.
    pub const fn icon(self) -> &'static str {
        self.lucide_icon().svg()
    }

    /// Icon for this theme mode.
    pub const fn lucide_icon(self) -> LucideIcon {
        match self {
            Self::System => LucideIcon::Monitor,
            Self::Light => LucideIcon::Sun,
            Self::Dark => LucideIcon::Moon,
        }
    }

    /// Next mode in the toggle cycle.
    pub const fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    /// Registry preset name (`geist-dark` / `geist-light`) for this mode.
    ///
    /// `System` follows the OS color scheme, falling back to the registry default (`geist-dark`).
    pub const fn preset_name(self, scheme: ColorScheme) -> &'static str {
        match self {
            Self::Light => "geist-light",
            Self::Dark => "geist-dark",
            Self::System => match scheme {
                ColorScheme::Light => "geist-light",
                _ => "geist-dark",
            },
        }
    }

    /// Registry preset file name (`geist_dark.toml` / `geist_light.toml`).
    pub const fn file_name(self, scheme: ColorScheme) -> &'static str {
        match self {
            Self::Light => "geist_light.toml",
            Self::Dark => "geist_dark.toml",
            Self::System => match scheme {
                ColorScheme::Light => "geist_light.toml",
                _ => "geist_dark.toml",
            },
        }
    }
}

/// Lucide `monitor` — used for [`ThemeMode::System`].
pub const LUCIDE_MONITOR_SVG: &str = LucideIcon::Monitor.svg();

/// Lucide `sun` — used for [`ThemeMode::Light`].
pub const LUCIDE_SUN_SVG: &str = LucideIcon::Sun.svg();

/// Lucide `moon` — used for [`ThemeMode::Dark`].
pub const LUCIDE_MOON_SVG: &str = LucideIcon::Moon.svg();

#[derive(Debug, Clone)]
pub struct GeistTokens {
    pub canvas: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_hover: Color,
    pub surface_pressed: Color,
    pub surface_active: Color,
    pub surface_disabled: Color,
    /// Optional background override for an open Select trigger.
    pub select_trigger_active: Option<Color>,
    pub border: Color,
    /// Outline for fields whose editable boundary needs extra contrast.
    pub border_input: Color,
    pub border_hover: Color,
    pub border_active: Color,
    pub border_strong: Color,
    pub border_disabled: Color,
    pub fg: Color,
    pub fg_muted: Color,
    pub fg_disabled: Color,
    pub primary_bg: Color,
    pub primary_fg: Color,
    pub primary_hover: Color,
    pub primary_pressed: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub ring: Color,
    pub ctrl_height: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub pad_y: f32,
    pub pad_x: f32,
    pub icon_size: f32,
    pub gap: f32,
    pub radius_card: f32,
    pub radius_ctrl: f32,
    /// Raw `[parts.*]` sections from the live theme (per-component + per-role).
    parts: HashMap<String, Style>,
}

impl Default for GeistTokens {
    fn default() -> Self {
        Self::geist_dark()
    }
}

impl GeistTokens {
    pub fn geist_dark() -> Self {
        Self {
            canvas: Color::from_rgb8(9, 9, 11),
            surface: Color::from_rgb8(15, 15, 18),
            surface_elevated: Color::from_rgb8(24, 24, 27),
            surface_hover: Color::from_rgb8(39, 39, 42),
            surface_pressed: Color::from_rgb8(55, 55, 61),
            surface_active: Color::from_rgb8(50, 50, 56),
            surface_disabled: Color::from_rgb8(18, 18, 21),
            select_trigger_active: None,
            border: Color::from_rgb8(48, 48, 54),
            border_input: Color::from_rgb8(125, 125, 134),
            border_hover: Color::from_rgb8(82, 82, 91),
            border_active: Color::from_rgb8(99, 99, 110),
            border_strong: Color::from_rgb8(63, 63, 70),
            border_disabled: Color::from_rgb8(34, 34, 38),
            fg: Color::from_rgb8(250, 250, 250),
            fg_muted: Color::from_rgb8(161, 161, 170),
            fg_disabled: Color::from_rgb8(113, 113, 122),
            primary_bg: Color::from_rgb8(250, 250, 250),
            primary_fg: Color::from_rgb8(9, 9, 11),
            primary_hover: Color::from_rgb8(228, 228, 231),
            primary_pressed: Color::from_rgb8(212, 212, 216),
            accent: Color::from_rgb8(59, 130, 246),
            success: Color::from_rgb8(34, 197, 94),
            warning: Color::from_rgb8(245, 158, 11),
            danger: Color::from_rgb8(239, 68, 68),
            ring: Color::from_rgb8(56, 189, 248),
            ctrl_height: 32.0,
            font_size: 12.0,
            line_height: 16.0,
            pad_y: 8.0,
            pad_x: 8.0,
            icon_size: 16.0,
            gap: 8.0,
            radius_card: 12.0,
            radius_ctrl: 8.0,
            parts: HashMap::new(),
        }
    }

    pub fn from_sheet(sheet: &StyleSheet) -> Self {
        let d = Self::geist_dark();
        Self {
            canvas: sheet.color("canvas").unwrap_or(d.canvas),
            surface: sheet.color("surface").unwrap_or(d.surface),
            surface_elevated: sheet
                .color("surface_elevated")
                .unwrap_or(d.surface_elevated),
            surface_hover: sheet.color("surface_hover").unwrap_or(d.surface_hover),
            surface_pressed: sheet
                .color("surface_pressed")
                .or_else(|| sheet.color("surface_active"))
                .unwrap_or(d.surface_pressed),
            surface_active: sheet.color("surface_active").unwrap_or(d.surface_active),
            surface_disabled: sheet
                .color("surface_disabled")
                .unwrap_or(d.surface_disabled),
            select_trigger_active: sheet.color("select_trigger_active"),
            border: sheet.color("border").unwrap_or(d.border),
            border_input: sheet.color("border_input").unwrap_or(d.border_input),
            border_hover: sheet.color("border_hover").unwrap_or(d.border_hover),
            border_active: sheet.color("border_active").unwrap_or(d.border_active),
            border_strong: sheet.color("border_strong").unwrap_or(d.border_strong),
            border_disabled: sheet.color("border_disabled").unwrap_or(d.border_disabled),
            fg: sheet.color("fg").unwrap_or(d.fg),
            fg_muted: sheet.color("fg_muted").unwrap_or(d.fg_muted),
            fg_disabled: sheet.color("fg_disabled").unwrap_or(d.fg_disabled),
            primary_bg: sheet.color("primary_bg").unwrap_or(d.primary_bg),
            primary_fg: sheet.color("primary_fg").unwrap_or(d.primary_fg),
            primary_hover: sheet.color("primary_hover").unwrap_or(d.primary_hover),
            primary_pressed: sheet
                .color("primary_pressed")
                .or_else(|| sheet.color("primary_hover"))
                .unwrap_or(d.primary_pressed),
            accent: sheet.color("accent").unwrap_or(d.accent),
            success: sheet.color("success").unwrap_or(d.success),
            warning: sheet.color("warning").unwrap_or(d.warning),
            danger: sheet.color("danger").unwrap_or(d.danger),
            ring: sheet.color("ring").unwrap_or(d.ring),
            ctrl_height: sheet.number("ctrl_height").unwrap_or(d.ctrl_height),
            font_size: sheet.number("font_size").unwrap_or(d.font_size),
            line_height: sheet.number("line_height").unwrap_or(d.line_height),
            pad_y: sheet.number("pad_y").unwrap_or(d.pad_y),
            pad_x: sheet.number("pad_x").unwrap_or(d.pad_x),
            icon_size: sheet.number("icon_size").unwrap_or(d.icon_size),
            gap: sheet.number("gap").unwrap_or(d.gap),
            radius_card: sheet.number("radius_card").unwrap_or(d.radius_card),
            radius_ctrl: sheet.number("radius_ctrl").unwrap_or(d.radius_ctrl),
            parts: sheet
                .part_names()
                .map(|name| (name.to_owned(), sheet.style(name)))
                .collect(),
        }
    }

    #[inline]
    pub const fn rgb(c: Color) -> (u8, u8, u8) {
        (c.r, c.g, c.b)
    }

    /// Raw `[parts.<name>]` section of the live theme, if the user defined it.
    pub fn part(&self, name: &str) -> Option<Style> {
        self.parts.get(name).cloned()
    }

    /// Every `[parts.<name>]` key defined by the live theme.
    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    /// Style for a shared [`ThemeRole`]: `[parts.<role>]` else neutral fallback.
    pub fn role_style(&self, role: ThemeRole) -> Style {
        self.part(role.key()).unwrap_or_else(|| role.fallback(self))
    }

    /// Style for a component: `[parts.<component>]` -> `[parts.<role>]` -> neutral fallback.
    pub fn themed(&self, component: &str, role: ThemeRole) -> Style {
        self.part(component)
            .unwrap_or_else(|| self.role_style(role))
    }

    /// Per-component escape hatch for recipes that paint a bespoke surface:
    /// `[parts.<component>]` if the theme defines it, otherwise keep `style` unchanged.
    ///
    /// This is how every registry component (including custom-painted ones such as
    /// `CodeEditor`, `Badge`, or `DataGrid`) stays theme-overridable without losing its
    /// own visual identity.
    pub fn themed_only(&self, component: &str, style: Style) -> Style {
        self.part(component).unwrap_or(style)
    }

    /// Shared neutral interactive control `Style` (`[parts.button]`):
    /// `Default` -> `Hover` -> `Pressed` -> `Focus` -> `Disabled`.
    pub fn interactive_style(&self) -> Style {
        self.role_style(ThemeRole::Control)
    }

    /// Shared text-entry control `Style` (`[parts.input]`).
    pub fn input_style(&self) -> Style {
        self.role_style(ThemeRole::Input)
    }

    /// Shared toggle/switch `Style` (`[parts.switch]`), including the `CHECKED` ramp.
    pub fn switch_style(&self) -> Style {
        self.role_style(ThemeRole::Switch)
    }

    /// Shared surface container style (`[parts.card]`) for cards, panels, and lists.
    pub fn surface_style(&self) -> Style {
        self.role_style(ThemeRole::Surface)
    }

    /// Shared floating overlay surface style (`[parts.dialog]`) with soft drop shadow.
    pub fn overlay_style(&self) -> Style {
        self.role_style(ThemeRole::Overlay)
    }

    /// Choose a fixed outline when a control depends on a contrasting boundary.
    pub(crate) fn contrasting_border(&self, preferred: Option<Color>, fills: &[Color]) -> Color {
        preferred
            .into_iter()
            .chain([
                self.border_input,
                self.border_strong,
                self.border_active,
                self.fg_muted,
                self.fg,
            ])
            .find(|&color| {
                [self.canvas, self.surface]
                    .into_iter()
                    .chain(fills.iter().copied())
                    .all(|bg| meets_wcag(color, bg, WcagLevel::UiComponent))
            })
            .unwrap_or(self.fg)
    }

    pub(crate) fn primary_action_colors(&self) -> (Color, Color, Color) {
        let bg = self.primary_bg;
        let fg = if contrast_ratio(self.primary_fg, bg) >= contrast_ratio(self.fg, bg) {
            self.primary_fg
        } else {
            self.fg
        };
        let shade = |color: Color| {
            let blend = |a: u8, b: u8| (f32::from(a) * 0.86 + f32::from(b) * 0.14).round() as u8;
            let shade = Color::from_rgba8(
                blend(color.r, fg.r),
                blend(color.g, fg.g),
                blend(color.b, fg.b),
                blend(color.a, fg.a),
            );
            if meets_wcag(fg, shade, WcagLevel::AaNormal) {
                shade
            } else {
                color
            }
        };
        let hover = if self.primary_hover != bg
            && meets_wcag(fg, self.primary_hover, WcagLevel::AaNormal)
        {
            self.primary_hover
        } else {
            shade(bg)
        };
        let pressed = if self.primary_pressed != hover
            && self.primary_pressed != bg
            && meets_wcag(fg, self.primary_pressed, WcagLevel::AaNormal)
        {
            self.primary_pressed
        } else {
            shade(hover)
        };
        (fg, hover, pressed)
    }

    /// Default background for text selections in Geist controls and documents.
    pub fn text_selection_color(&self) -> Color {
        Color::from_rgba8(self.accent.r, self.accent.g, self.accent.b, 92)
    }

    /// Static text with the theme's selection color and the supplied layout style.
    pub fn selectable_text(
        &self,
        text: impl Into<std::borrow::Cow<'static, str>>,
        style: TextStyle,
        align: TextAlign,
    ) -> TextPart {
        TextPart::selectable(text, style, align, self.text_selection_color())
    }

    /// Standard `TextStyle` for control labels (`font_size = 12`, `line_height = 16`).
    pub fn control_text(&self, color: Color) -> TextStyle {
        TextStyle::new(self.font_size, Self::rgb(color))
            .weight(500)
            .line_height(self.line_height / self.font_size.max(1.0))
    }

    /// Standard control `taffy::Style` (`height = 32px`, `padding = 8×8px`, `gap = 8px`).
    pub fn control_layout(&self, width: f32) -> taffy::Style {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(self.ctrl_height),
            },
            padding: taffy::Rect {
                left: taffy::LengthPercentage::length(self.pad_x),
                right: taffy::LengthPercentage::length(self.pad_x),
                top: taffy::LengthPercentage::length(self.pad_y),
                bottom: taffy::LengthPercentage::length(self.pad_y),
            },
            gap: taffy::Size {
                width: taffy::LengthPercentage::length(self.gap),
                height: taffy::LengthPercentage::length(self.gap),
            },
            ..Default::default()
        }
    }

    /// Square icon-only control layout (`32×32px`).
    pub fn icon_control_layout(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(self.ctrl_height),
                height: taffy::Dimension::length(self.ctrl_height),
            },
            ..Default::default()
        }
    }
}

fn control_fallback(t: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(t.surface_elevated)
                .border(1.0, t.border)
                .radius(t.radius_ctrl)
                .text(t.font_size, false, GeistTokens::rgb(t.fg)),
        )
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(t.surface_hover))
        .when(PartStateFlags::OPEN, BoxStyle::new().bg(t.surface_active))
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(t.surface_active),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(t.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, t.ring),
        )
        .when(
            PartStateFlags::INVALID,
            BoxStyle::new().border(1.0, t.danger),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(t.surface_disabled)
                .border(1.0, t.border_disabled)
                .text(t.font_size, false, GeistTokens::rgb(t.fg_disabled)),
        )
}

fn input_fallback(t: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(t.surface)
                .border(1.0, t.border)
                .radius(t.radius_ctrl)
                .text(t.font_size, false, GeistTokens::rgb(t.fg)),
        )
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(t.surface_hover))
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, t.ring),
        )
        .when(
            PartStateFlags::INVALID,
            BoxStyle::new().border(1.0, t.danger),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(t.surface_disabled)
                .border(1.0, t.border_disabled)
                .text(t.font_size, false, GeistTokens::rgb(t.fg_disabled)),
        )
}

fn switch_fallback(t: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(t.surface_elevated)
                .border(1.0, t.border)
                .radius(t.radius_ctrl)
                .text(t.font_size, false, GeistTokens::rgb(t.fg)),
        )
        .when(PartStateFlags::HOVER, BoxStyle::new().bg(t.surface_hover))
        .when(
            PartStateFlags::CHECKED,
            BoxStyle::new()
                .bg(t.surface_active)
                .text_color(GeistTokens::rgb(t.fg)),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(t.surface_active)
                .text_color(GeistTokens::rgb(t.fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(t.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, t.ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(t.surface_disabled)
                .border(1.0, t.border_disabled)
                .text(t.font_size, false, GeistTokens::rgb(t.fg_disabled)),
        )
}

fn surface_fallback(t: &GeistTokens) -> Style {
    Style::new().base(
        BoxStyle::new()
            .bg(t.surface)
            .border(1.0, t.border)
            .radius(t.radius_card),
    )
}

fn overlay_fallback(t: &GeistTokens) -> Style {
    Style::new().base(
        BoxStyle::new()
            .bg(t.surface)
            .border(1.0, t.border_strong)
            .radius(t.radius_card)
            .shadow(24.0, 0.0, 8.0, Color::from_rgba8(0, 0, 0, 140))
            .text(t.font_size, false, GeistTokens::rgb(t.fg)),
    )
}
