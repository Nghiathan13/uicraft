//! Geist design tokens resolved from a live `StyleSheet` (`styles/theme.toml`).
//! You own this file — customize colors, radii, or token names freely!

use uicraft::prelude::*;

#[derive(Debug, Clone, Copy)]
pub struct GeistTokens {
    pub canvas: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub border_strong: Color,
    pub fg: Color,
    pub fg_muted: Color,
    pub primary_bg: Color,
    pub primary_fg: Color,
    pub primary_hover: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub ring: Color,
    pub radius_card: f32,
    pub radius_ctrl: f32,
}

impl Default for GeistTokens {
    fn default() -> Self {
        Self::geist_dark()
    }
}

impl GeistTokens {
    pub const fn geist_dark() -> Self {
        Self {
            canvas: Color::from_rgb8(9, 9, 11),
            surface: Color::from_rgb8(17, 17, 20),
            surface_elevated: Color::from_rgb8(24, 24, 27),
            surface_hover: Color::from_rgb8(39, 39, 42),
            border: Color::from_rgb8(39, 39, 42),
            border_strong: Color::from_rgb8(63, 63, 70),
            fg: Color::from_rgb8(250, 250, 250),
            fg_muted: Color::from_rgb8(161, 161, 170),
            primary_bg: Color::from_rgb8(250, 250, 250),
            primary_fg: Color::from_rgb8(9, 9, 11),
            primary_hover: Color::from_rgb8(228, 228, 231),
            accent: Color::from_rgb8(59, 130, 246),
            success: Color::from_rgb8(34, 197, 94),
            warning: Color::from_rgb8(245, 158, 11),
            danger: Color::from_rgb8(239, 68, 68),
            ring: Color::from_rgb8(56, 189, 248),
            radius_card: 10.0,
            radius_ctrl: 8.0,
        }
    }

    pub fn from_sheet(sheet: &StyleSheet) -> Self {
        let d = Self::geist_dark();
        Self {
            canvas: sheet.color("canvas").unwrap_or(d.canvas),
            surface: sheet.color("surface").unwrap_or(d.surface),
            surface_elevated: sheet.color("surface_elevated").unwrap_or(d.surface_elevated),
            surface_hover: sheet.color("surface_hover").unwrap_or(d.surface_hover),
            border: sheet.color("border").unwrap_or(d.border),
            border_strong: sheet.color("border_strong").unwrap_or(d.border_strong),
            fg: sheet.color("fg").unwrap_or(d.fg),
            fg_muted: sheet.color("fg_muted").unwrap_or(d.fg_muted),
            primary_bg: sheet.color("primary_bg").unwrap_or(d.primary_bg),
            primary_fg: sheet.color("primary_fg").unwrap_or(d.primary_fg),
            primary_hover: sheet.color("primary_hover").unwrap_or(d.primary_hover),
            accent: sheet.color("accent").unwrap_or(d.accent),
            success: sheet.color("success").unwrap_or(d.success),
            warning: sheet.color("warning").unwrap_or(d.warning),
            danger: sheet.color("danger").unwrap_or(d.danger),
            ring: sheet.color("ring").unwrap_or(d.ring),
            radius_card: sheet.number("radius_card").unwrap_or(d.radius_card),
            radius_ctrl: sheet.number("radius_ctrl").unwrap_or(d.radius_ctrl),
        }
    }

    #[inline]
    pub const fn rgb(c: Color) -> (u8, u8, u8) {
        (c.r, c.g, c.b)
    }
}
