use uicraft::prelude::*;
use uicraft_components::{
    breadcrumb::{
        breadcrumb_item_width, breadcrumb_navigation_part, breadcrumb_separator_part,
        breadcrumb_trail_item_part,
    },
    tokens::GeistTokens,
};

pub const LABEL: &str = "Breadcrumb";
const PAGES: [(&str, &str); 3] = [
    ("Workspace", "Overview of the workspace and its projects."),
    ("Models", "Browse the models in this workspace."),
    ("Settings", "Configure the current model."),
];

pub fn create_breadcrumb(nav: NodeId, ids: [NodeId; 3]) -> Breadcrumb {
    Breadcrumb::new(
        nav,
        ids.into_iter()
            .zip(PAGES)
            .map(|(id, (title, _))| BreadcrumbItem {
                id,
                label: title.into(),
                disabled: false,
            }),
    )
}

// On navigation the old child pages leave the trail. Move focus to the destination heading.
pub fn follow_link(trail: &mut Breadcrumb, effects: &[Effect]) -> bool {
    let Some(index) = effects.iter().find_map(|effect| match effect {
        Effect::Activated(id) => trail.items().iter().position(|item| item.id == *id),
        _ => None,
    }) else {
        return false;
    };
    *trail = Breadcrumb::new(trail.id(), trail.items()[..=index].iter().cloned());
    true
}

pub fn measure_items(tokens: &GeistTokens, text: &mut TextEngine, scale: f32) -> [f64; 3] {
    PAGES.map(|(title, _)| {
        let item = BreadcrumbItem {
            id: NodeId(0),
            label: title.into(),
            disabled: false,
        };
        breadcrumb_item_width(&item, false, tokens, text, scale)
            .max(breadcrumb_item_width(&item, true, tokens, text, scale))
    })
}

pub fn mount_breadcrumb(
    tree: &mut UnstyledTree,
    trail: &Breadcrumb,
    [heading, body]: [NodeId; 2],
    separators: [NodeId; 2],
    area: Rect,
    widths: [f64; 3],
    tokens: &GeistTokens,
) {
    let items = trail.items();
    let Some(&(title, description)) = items.len().checked_sub(1).and_then(|page| PAGES.get(page))
    else {
        return;
    };
    let height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let line = f64::from(tokens.line_height);
    let separator = f64::from(tokens.icon_size);
    let width = area.width.min(300.0);
    let fit = ((width - 2.0 * separator) / widths.iter().sum::<f64>()).clamp(0.0, 1.0);
    let widths = widths.map(|width| width * fit);
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height - 2.0 * line - 3.0 * gap) * 0.5).max(0.0),
        width: widths[..items.len()].iter().sum::<f64>() + (items.len() - 1) as f64 * separator,
        height,
    };
    let nav = trail.id();
    tree.add_overlay(breadcrumb_navigation_part(trail, LABEL).z_index(1), bounds);
    let mut x = bounds.x;
    for (index, (item, width)) in items.iter().zip(widths).enumerate() {
        if index > 0 {
            let id = separators[index - 1];
            tree.add_overlay_child(
                nav,
                breadcrumb_separator_part(id, tokens),
                Rect {
                    x,
                    width: separator,
                    ..bounds
                },
            );
            x += separator;
        }
        tree.add_overlay_child(
            nav,
            breadcrumb_trail_item_part(trail, item, tokens.control_layout(width as f32), tokens),
            Rect { x, width, ..bounds },
        );
        x += width;
    }

    let page = Rect {
        y: bounds.y + height + 2.0 * gap,
        width,
        height: line,
        ..bounds
    };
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
        PartSpec::new(heading)
            .z_index(1)
            .text(title)
            .style(heading_style)
            .semantics(SemanticsNode::new(heading, Role::Heading, title).with_level(2)),
        page,
    );
    tree.add_overlay(
        PartSpec::new(body)
            .z_index(1)
            .semantics(SemanticsNode::new(body, Role::Label, description))
            .render_slot({
                let text = tokens.control_text(tokens.fg_muted);
                move |cx, rect, _| cx.draw_text_left_cow(rect, description, text)
            }),
        Rect {
            y: page.y + line + gap,
            ..page
        },
    );
}
