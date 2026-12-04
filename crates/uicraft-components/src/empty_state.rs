//! Neutral EmptyState recipe — centered zero-data placeholder (`icon + title + description`).
//! Pair with an ordinary button for the recovery action.
//! Installed via `uicraft add empty-state`.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub struct EmptyStateContent<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub heading_level: usize,
    pub icon_svg: Option<&'static str>,
}

struct ContentBounds {
    icon: Option<Rect>,
    title: Rect,
    description: Option<Rect>,
}

fn content_bounds(
    rect: Rect,
    has_icon: bool,
    has_description: bool,
    tokens: &GeistTokens,
) -> ContentBounds {
    let icon_size = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let title_height = f64::from(tokens.line_height + 4.0);
    let description_height = f64::from(tokens.line_height * 2.0);
    let icon_space = if has_icon { icon_size + gap } else { 0.0 };
    let description_space = if has_description {
        gap * 0.5 + description_height
    } else {
        0.0
    };
    let total = icon_space + title_height + description_space;
    let y = rect.y + ((rect.height - total) * 0.5).max(f64::from(tokens.pad_y));
    let pad = f64::from(tokens.pad_x);
    let title = Rect {
        x: rect.x + pad,
        y: y + icon_space,
        width: (rect.width - pad * 2.0).max(0.0),
        height: title_height,
    };
    ContentBounds {
        icon: has_icon.then_some(Rect {
            x: rect.x + ((rect.width - icon_size) * 0.5).round(),
            y,
            width: icon_size,
            height: icon_size,
        }),
        title,
        description: has_description.then_some(Rect {
            y: title.y + title.height + gap * 0.5,
            height: description_height,
            ..title
        }),
    }
}

pub fn empty_state_part(
    id: NodeId,
    title: impl Into<String>,
    description: impl Into<String>,
    icon_svg: Option<&'static str>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let title = title.into();
    let description = description.into();
    let label = match (title.is_empty(), description.is_empty()) {
        (_, true) => title.clone(),
        (true, false) => description.clone(),
        (false, false) => format!("{title}. {description}"),
    };
    let icon = icon_svg.and_then(|src| SvgIcon::parse(src).ok());
    surface_part(id, title, description, icon, true, tokens)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Region, label))
}

/// Mount the visible title and description as native structure. The icon stays decorative.
pub fn mount_empty_state(
    tree: &mut UnstyledTree,
    [id, title, detail]: [NodeId; 3],
    content: EmptyStateContent<'_>,
    bounds: Rect,
    tokens: &GeistTokens,
) {
    let icon = content.icon_svg.and_then(|src| SvgIcon::parse(src).ok());
    let geometry = content_bounds(
        bounds,
        icon.is_some(),
        !content.description.is_empty(),
        tokens,
    );
    tree.add_overlay(
        surface_part(
            id,
            content.title.into(),
            content.description.into(),
            icon,
            false,
            tokens,
        )
        .z_index(1)
        .semantics(SemanticsNode::new(id, Role::Region, "").with_labelled_by([title])),
        bounds,
    );
    let accent = tokens.accent;
    let selection = Color::from_rgba8(accent.r, accent.g, accent.b, 92);
    tree.add_overlay_child(
        id,
        PartSpec::new(title)
            .semantics(
                SemanticsNode::new(title, Role::Heading, content.title.to_owned())
                    .with_level(content.heading_level.max(1)),
            )
            .text_part(TextPart::selectable(
                content.title.to_owned(),
                title_style(tokens),
                TextAlign::Center,
                selection,
            )),
        geometry.title,
    );
    if let Some(bounds) = geometry.description {
        tree.add_overlay_child(
            id,
            PartSpec::new(detail)
                .semantics(SemanticsNode::new(
                    detail,
                    Role::Label,
                    content.description.to_owned(),
                ))
                .text_part(TextPart::selectable(
                    content.description.to_owned(),
                    description_style(tokens),
                    TextAlign::Center,
                    selection,
                )),
            bounds,
        );
    }
}

fn surface_part(
    id: NodeId,
    title: String,
    description: String,
    icon: Option<SvgIcon>,
    paint_text: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = tokens.clone();

    PartSpec::new(id)
        .style(tokens.themed("empty_state", ThemeRole::Surface))
        .render_slot(move |cx, rect, _| {
            let geometry = content_bounds(rect, icon.is_some(), !description.is_empty(), &t);
            if let (Some(svg), Some(badge_rect)) = (&icon, geometry.icon) {
                cx.fill_rounded_rect(badge_rect, t.radius_ctrl, t.surface_elevated);
                cx.stroke_rounded_rect(badge_rect, t.radius_ctrl, 1.0, t.border);
                let icon_sz = f64::from(t.icon_size);
                cx.draw_svg(
                    Rect {
                        x: badge_rect.x + ((badge_rect.width - icon_sz) * 0.5).round(),
                        y: badge_rect.y + ((badge_rect.height - icon_sz) * 0.5).round(),
                        width: icon_sz,
                        height: icon_sz,
                    },
                    svg.clone(),
                    t.fg_muted,
                );
            }
            if paint_text {
                cx.draw_text_centered(geometry.title, &title, title_style(&t));
                if let Some(bounds) = geometry.description {
                    cx.draw_text_centered(bounds, &description, description_style(&t));
                }
            }
        })
}

fn title_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size + 2.0, GeistTokens::rgb(tokens.fg))
        .weight(600)
        .overflow(TextOverflow::Ellipsis)
}

fn description_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .overflow(TextOverflow::Ellipsis)
}
