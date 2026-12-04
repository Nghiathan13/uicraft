use uicraft::prelude::*;
use uicraft_components::{
    navigation_menu::{nav_content_part, nav_link_part, nav_trigger_part, nav_trigger_size},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Studio guide";
pub const PAGES: [(NodeId, &str, &str); 4] = [
    (
        NodeId(4080),
        "Overview",
        "Explore the Studio component gallery.",
    ),
    (
        NodeId(4081),
        "Keyboard shortcuts",
        "Use Tab to navigate and Enter to follow links.",
    ),
    (
        NodeId(4082),
        "Theme tokens",
        "Geist tokens set color, type, and spacing.",
    ),
    (
        NodeId(4083),
        "Accessibility",
        "Each example exposes labels, roles, and states.",
    ),
];

pub fn create_menu(
    nav: NodeId,
    viewport: NodeId,
    timer: TimerId,
    [guide, reference]: [(NodeId, NodeId); 2],
) -> NavigationMenu {
    NavigationMenu::new(
        nav,
        viewport,
        timer,
        vec![
            NavMenuItem::new(guide.0, guide.1, "Guide"),
            NavMenuItem::new(reference.0, reference.1, "Reference"),
        ],
    )
    .with_disclosure()
    .with_links(
        guide.0,
        PAGES[..2]
            .iter()
            .map(|&(id, name, _)| NavMenuLink::new(id, name)),
    )
    .with_links(
        reference.0,
        PAGES[2..]
            .iter()
            .map(|&(id, name, _)| NavMenuLink::new(id, name)),
    )
}

pub fn measure_triggers(
    menu: &NavigationMenu,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> [f64; 2] {
    std::array::from_fn(|index| nav_trigger_size(&menu.items()[index], tokens, engine, scale).width)
}

// Use menu.tab_order() in the host. Activated(link) navigates and focuses the page heading.
pub fn mount_navigation_menu(
    tree: &mut UnstyledTree,
    menu: &NavigationMenu,
    current_page: NodeId,
    [heading_id, body_id]: [NodeId; 2],
    area: Rect,
    widths: [f64; 2],
    tokens: &GeistTokens,
) {
    let height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let line = f64::from(tokens.line_height);
    let width = area.width.min(330.0);
    let x = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - height - 2.0 * line - 4.0 * gap) * 0.5).max(0.0);
    let fit = ((width - gap) / (widths[0] + widths[1])).clamp(0.0, 1.0);
    let trigger_widths = widths.map(|width| width * fit);
    let bar = Rect {
        x,
        y,
        width: trigger_widths[0] + gap + trigger_widths[1],
        height,
    };
    let items = menu.items();
    let trigger_bounds = [
        Rect {
            width: trigger_widths[0],
            ..bar
        },
        Rect {
            x: bar.x + trigger_widths[0] + gap,
            width: trigger_widths[1],
            ..bar
        },
    ];
    let panel_gap = gap * 0.5;
    let panel = menu.active_index().map(|index| {
        let panel_width = width.min(208.0);
        Rect {
            x: trigger_bounds[index].x.min(x + width - panel_width),
            y: bar.y + height + panel_gap,
            width: panel_width,
            height: 2.0 * gap
                + (menu.active_links().len() as f64 * (height + panel_gap) - panel_gap).max(0.0),
        }
    });
    let region = panel.map_or(bar, |panel| Rect {
        width: bar.width.max(panel.x + panel.width - bar.x),
        height: panel.y + panel.height - bar.y,
        ..bar
    });
    let nav = menu.nav_id();
    tree.add_overlay(
        PartSpec::new(nav)
            .z_index(1)
            .semantics(menu.navigation_semantics(LABEL, region)),
        region,
    );
    for (index, rect) in trigger_bounds.into_iter().enumerate() {
        let part = nav_trigger_part(
            menu,
            index,
            &items[index],
            tokens.control_layout(rect.width as f32),
            tokens,
        );
        tree.add_overlay_child(nav, part, rect);
    }

    if let Some(panel) = panel
        && let Some(content) = nav_content_part(menu, tokens)
    {
        let links = menu.active_links();
        let id = content.id;
        tree.add_overlay_child(nav, content.z_index(2), panel);
        for (index, link) in links.iter().enumerate() {
            let row = Rect {
                x: panel.x + gap,
                y: panel.y + gap + index as f64 * (height + panel_gap),
                width: panel.width - 2.0 * gap,
                height,
            };
            tree.add_overlay_child(
                id,
                nav_link_part(
                    menu,
                    link,
                    link.id == current_page,
                    tokens.control_layout(row.width as f32),
                    tokens,
                ),
                row,
            );
        }
    }

    let page_bounds = Rect {
        x,
        y: y + height + 3.0 * gap,
        width,
        height: line,
    };
    let (_, title, text) = PAGES
        .iter()
        .find(|(id, _, _)| *id == current_page)
        .copied()
        .unwrap_or(PAGES[0]);
    let heading_style = Style::new()
        .base(
            BoxStyle::new()
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg))
                .text_align(TextAlign::Left),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        );
    tree.add_overlay(
        PartSpec::new(heading_id)
            .z_index(1)
            .text(title)
            .style(heading_style)
            .semantics(SemanticsNode::new(heading_id, Role::Heading, title).with_level(2)),
        page_bounds,
    );
    let body_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay(
        PartSpec::new(body_id)
            .z_index(1)
            .semantics(SemanticsNode::new(body_id, Role::Label, text))
            .static_text(tokens.selectable_text(text, body_style, TextAlign::Left)),
        Rect {
            y: page_bounds.y + line + gap,
            ..page_bounds
        },
    );
}
