//! Shared Lucide icons for component recipes and application controls.

use std::{borrow::Cow, sync::OnceLock};

use uicraft::prelude::*;

use super::tokens::GeistTokens;

macro_rules! lucide_icons {
    ($($name:ident => $body:literal),+ $(,)?) => {
        /// Lucide icons used by the UICraft component recipes.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum LucideIcon {
            $($name),+
        }

        impl LucideIcon {
            /// The canonical SVG with a 24×24 view box and a tintable stroke.
            pub const fn svg(self) -> &'static str {
                match self {
                    $(Self::$name => concat!(
                        r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                        $body,
                        "</svg>"
                    )),+
                }
            }

            /// Return a handle to the shared parsed icon.
            pub fn icon(self) -> SvgIcon {
                match self {
                    $(Self::$name => {
                        static ICON: OnceLock<SvgIcon> = OnceLock::new();
                        ICON.get_or_init(|| SvgIcon::parse(Self::$name.svg()).expect("valid Lucide SVG")).clone()
                    }),+
                }
            }
        }
    };
}

// Source: https://github.com/lucide-icons/lucide/tree/2f44fd7ca3943a86f73de4416ab316c8261eb232/icons
lucide_icons! {
    ArrowDown => r#"<path d="M12 5v14" /><path d="m19 12-7 7-7-7" />"#,
    ArrowLeft => r#"<path d="m12 19-7-7 7-7" /><path d="M19 12H5" />"#,
    ArrowRight => r#"<path d="M5 12h14" /><path d="m12 5 7 7-7 7" />"#,
    ArrowUp => r#"<path d="m5 12 7-7 7 7" /><path d="M12 19V5" />"#,
    Calendar => r#"<path d="M8 2v3" /><path d="M16 2v3" /><rect x="3" y="3" width="18" height="18" rx="2" /><path d="M3 9h18" />"#,
    Check => r#"<path d="M20 6 9 17l-5-5" />"#,
    ChevronDown => r#"<path d="m6 9 6 6 6-6" />"#,
    ChevronLeft => r#"<path d="m15 18-6-6 6-6" />"#,
    ChevronRight => r#"<path d="m9 18 6-6-6-6" />"#,
    ChevronUp => r#"<path d="m18 15-6-6-6 6" />"#,
    ChevronsUpDown => r#"<path d="m7 15 5 5 5-5" /><path d="m7 9 5-5 5 5" />"#,
    Copy => r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2" /><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />"#,
    Cpu => r#"<path d="M12 20v2" /><path d="M12 2v2" /><path d="M17 20v2" /><path d="M17 2v2" /><path d="M2 12h2" /><path d="M2 17h2" /><path d="M2 7h2" /><path d="M20 12h2" /><path d="M20 17h2" /><path d="M20 7h2" /><path d="M7 20v2" /><path d="M7 2v2" /><rect x="4" y="4" width="16" height="16" rx="2" /><rect x="8" y="8" width="8" height="8" rx="1" />"#,
    Eye => r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0" /><circle cx="12" cy="12" r="3" />"#,
    EyeOff => r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49" /><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242" /><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143" /><path d="m2 2 20 20" />"#,
    Gpu => r#"<path d="M2 17h18a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2H2" /><path d="M2 21V3" /><path d="M7 17v3a1 1 0 0 0 1 1h5a1 1 0 0 0 1-1v-3" /><circle cx="16" cy="11" r="2" /><circle cx="8" cy="11" r="2" />"#,
    GripVertical => r#"<circle cx="9" cy="12" r="1" /><circle cx="9" cy="5" r="1" /><circle cx="9" cy="19" r="1" /><circle cx="15" cy="12" r="1" /><circle cx="15" cy="5" r="1" /><circle cx="15" cy="19" r="1" />"#,
    Minus => r#"<path d="M5 12h14" />"#,
    Monitor => r#"<rect width="20" height="14" x="2" y="3" rx="2" /><line x1="8" x2="16" y1="21" y2="21" /><line x1="12" x2="12" y1="17" y2="21" />"#,
    Moon => r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401" />"#,
    PanelLeftClose => r#"<rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" /><path d="m16 15-3-3 3-3" />"#,
    PanelLeftOpen => r#"<rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" /><path d="m14 9 3 3-3 3" />"#,
    Pause => r#"<rect x="14" y="3" width="5" height="18" rx="1" /><rect x="5" y="3" width="5" height="18" rx="1" />"#,
    Play => r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" />"#,
    Plus => r#"<path d="M5 12h14" /><path d="M12 5v14" />"#,
    Search => r#"<path d="m21 21-4.34-4.34" /><circle cx="11" cy="11" r="8" />"#,
    Square => r#"<rect width="18" height="18" x="3" y="3" rx="2" />"#,
    Sun => r#"<circle cx="12" cy="12" r="4" /><path d="M12 2v2" /><path d="M12 20v2" /><path d="m4.93 4.93 1.41 1.41" /><path d="m17.66 17.66 1.41 1.41" /><path d="M2 12h2" /><path d="M20 12h2" /><path d="m6.34 17.66-1.41 1.41" /><path d="m19.07 4.93-1.41 1.41" />"#,
    WandSparkles => r#"<path d="m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72" /><path d="m14 7 3 3" /><path d="M5 6v4" /><path d="M19 14v4" /><path d="M10 2v2" /><path d="M7 8H3" /><path d="M21 16h-4" /><path d="M11 3H9" />"#,
    X => r#"<path d="M18 6 6 18" /><path d="m6 6 12 12" />"#,
}

pub(crate) fn disclosure_icon(open: bool) -> LucideIcon {
    if open {
        LucideIcon::ChevronUp
    } else {
        LucideIcon::ChevronDown
    }
}

fn control_text(style: &BoxStyle, fallback: TextStyle, line_height: f32) -> TextStyle {
    let size = style.font_size.unwrap_or(fallback.size);
    TextStyle {
        size,
        bold: style.font_bold.unwrap_or(false),
        rgb: style.text_color.unwrap_or(fallback.rgb),
        family: style.font_family.unwrap_or_default(),
        weight: style.font_weight,
        italic: style.font_italic.unwrap_or(false),
        underline: style.text_underline.unwrap_or(false),
        strikethrough: style.text_strikethrough.unwrap_or(false),
        subpixel: style.subpixel.unwrap_or_default(),
        ..TextStyle::default()
    }
    .line_height(line_height / size.max(1.0))
}

pub(crate) fn label_with_icon_size(
    label: &str,
    style: &BoxStyle,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let scale = scale.max(0.01);
    let fallback = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg));
    let text = control_text(style, fallback, tokens.line_height);
    let align = style.text_align.unwrap_or(TextAlign::Left);
    let width = engine
        .measure_text_aligned(label, text, align, None, scale)
        .width;
    let pixel_scale = f64::from(scale);
    let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
    let gap = if label.is_empty() { 0.0 } else { tokens.gap };
    let insets = 2.0 * tokens.pad_x + gap + tokens.icon_size.min(tokens.ctrl_height);
    Size {
        width: (width + f64::from(insets)).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

pub(crate) fn with_trailing_icon(
    part: PartSpec,
    label: Cow<'static, str>,
    icon: LucideIcon,
    style: Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let icon = icon.icon();
    let size = f64::from(tokens.icon_size);
    let padding = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let line_height = tokens.line_height;
    let fallback = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg));
    part.style(style.clone())
        .render_slot(move |cx, rect, state| {
            let padding = padding.min(rect.width * 0.5);
            let size = size.min(rect.width - 2.0 * padding).min(rect.height);
            let resolved = style.resolve(state);
            let text = control_text(&resolved, fallback, line_height);
            let (r, g, b) = text.rgb;
            let icon_x = rect.x + rect.width - padding - size;
            if size > 0.0 {
                cx.draw_svg(
                    Rect {
                        x: icon_x,
                        y: rect.y + (rect.height - size) * 0.5,
                        width: size,
                        height: size,
                    },
                    icon.clone(),
                    Color::from_rgb8(r, g, b),
                );
            }
            if !label.is_empty() {
                cx.draw_text_line(
                    Rect {
                        x: rect.x + padding,
                        width: icon_x - gap - rect.x - padding,
                        ..rect
                    },
                    label.clone(),
                    text.overflow(resolved.text_overflow.unwrap_or(TextOverflow::Ellipsis)),
                    resolved.text_align.unwrap_or(TextAlign::Left),
                );
            }
        })
}

pub(crate) fn with_centered_icon(
    part: PartSpec,
    icon: SvgIcon,
    style: Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let size = f64::from(tokens.icon_size);
    let fg = GeistTokens::rgb(tokens.fg);
    part.style(style.clone())
        .render_slot(move |cx, rect, state| {
            let size = size.min(rect.width).min(rect.height);
            if size > 0.0 {
                let (r, g, b) = style.resolve(state).text_color.unwrap_or(fg);
                cx.draw_svg(
                    Rect {
                        x: rect.x + (rect.width - size) * 0.5,
                        y: rect.y + (rect.height - size) * 0.5,
                        width: size,
                        height: size,
                    },
                    icon.clone(),
                    Color::from_rgb8(r, g, b),
                );
            }
        })
}

/*
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/
