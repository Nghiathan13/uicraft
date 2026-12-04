use uicraft::prelude::*;
use uicraft_components::{
    context_menu::{context_menu_width, handle_context_menu_event, mount_context_menu},
    tokens::GeistTokens,
};

pub const AREA_LABEL: &str = "Document canvas";
pub const AREA_HINT: &str = "Right-click here or press Shift+F10";
pub const ROOT_ITEMS: [&str; 4] = ["Copy", "Paste", "Word wrap", "Density"];
pub const SUBMENU_ITEMS: [&str; 2] = ["Compact", "Comfortable"];

#[derive(Clone, Copy)]
pub struct ContextMenuWidths {
    pub root: f64,
    pub submenu: f64,
}

pub fn status_text(
    menu: &ContextMenu,
    wrap_id: NodeId,
    comfortable_id: NodeId,
    last_action: Option<&'static str>,
) -> String {
    let action = last_action.unwrap_or("None");
    let wrap = if menu.item_checked(wrap_id) == Some(true) {
        "On"
    } else {
        "Off"
    };
    let density = if menu.item_checked(comfortable_id) == Some(true) {
        "Comfortable"
    } else {
        "Compact"
    };
    format!("Action: {action} · Wrap: {wrap} · Density: {density}")
}

pub fn create_context_menu(
    area_id: NodeId,
    menu_id: NodeId,
    submenu_id: NodeId,
    root_items: [NodeId; 4],
    submenu_items: [NodeId; 2],
) -> ContextMenu {
    ContextMenu::new(
        menu_id,
        [
            MenuItem::action(root_items[0], ROOT_ITEMS[0]),
            MenuItem::action(root_items[1], ROOT_ITEMS[1]).with_disabled(true),
            MenuItem::checkbox(root_items[2], ROOT_ITEMS[2], true),
            MenuItem::submenu(
                root_items[3],
                submenu_id,
                ROOT_ITEMS[3],
                [
                    MenuItem::radio(submenu_items[0], SUBMENU_ITEMS[0], 1, true),
                    MenuItem::radio(submenu_items[1], SUBMENU_ITEMS[1], 1, false),
                ],
            ),
        ],
    )
    .with_trigger(area_id)
}

pub fn measure_context_menu(
    menu: &ContextMenu,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> ContextMenuWidths {
    let root = context_menu_width(menu.items(), tokens, engine, scale);
    let submenu = menu
        .items()
        .iter()
        .find_map(|item| match &item.kind {
            MenuItemKind::Submenu { items, .. } => {
                Some(context_menu_width(items, tokens, engine, scale))
            }
            _ => None,
        })
        .unwrap_or(root);
    ContextMenuWidths { root, submenu }
}

pub fn target_area_style(tokens: &GeistTokens) -> Style {
    let border = [
        tokens.border,
        tokens.border_strong,
        tokens.border_active,
        tokens.fg_muted,
    ]
    .into_iter()
    .find(|&candidate| {
        meets_wcag(candidate, tokens.canvas, WcagLevel::UiComponent)
            && meets_wcag(candidate, tokens.surface, WcagLevel::UiComponent)
    })
    .unwrap_or(tokens.fg_muted);

    Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface)
                .border(1.0, border)
                .radius(tokens.radius_card),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .border(1.0, tokens.border_hover),
        )
        .when(
            PartStateFlags::OPEN,
            BoxStyle::new().border(1.0, tokens.border_active),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

#[allow(clippy::too_many_arguments)]
pub fn mount_target(
    tree: &mut UnstyledTree,
    menu: &ContextMenu,
    area_id: NodeId,
    status_id: NodeId,
    wrap_id: NodeId,
    comfortable_id: NodeId,
    last_action: Option<&'static str>,
    area: Rect,
    tokens: &GeistTokens,
) {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let pad_x = f64::from(tokens.pad_x);
    let pad_y = f64::from(tokens.pad_y);
    let card_w = (area.width - 2.0 * pad_x).clamp(0.0, 320.0);
    let card_h = (area.height - line - gap - 2.0 * pad_y).clamp(64.0, 136.0);
    let total_h = card_h + gap + line;
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    let card_bounds = Rect {
        x: area.x + (area.width - card_w).max(0.0) * 0.5,
        y: top_y,
        width: card_w,
        height: card_h,
    };

    let title_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .bold(true)
        .weight(600)
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .overflow(TextOverflow::Ellipsis);
    let hint_fg = if meets_wcag(tokens.fg_muted, tokens.surface_hover, WcagLevel::AaNormal) {
        tokens.fg_muted
    } else {
        tokens.fg
    };
    let hint_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(hint_fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .overflow(TextOverflow::Ellipsis);

    tree.add_overlay(
        PartSpec::new(area_id)
            .z_index(1)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .state(PartState::new().with_flag(PartStateFlags::OPEN, menu.is_open()))
            .semantics(SemanticsNode::new(area_id, Role::Region, AREA_LABEL))
            .style(target_area_style(tokens))
            .render_slot(move |cx, rect, _| {
                let text_w = (rect.width - 2.0 * pad_x).max(0.0);
                let block_h = line * 2.0 + gap * 0.5;
                let start_y = rect.y + ((rect.height - block_h) * 0.5).max(0.0);
                if text_w > 0.0 && rect.height >= line {
                    cx.draw_text_centered(
                        Rect {
                            x: rect.x + pad_x,
                            y: start_y,
                            width: text_w,
                            height: line,
                        },
                        AREA_LABEL,
                        title_style,
                    );
                    cx.draw_text_centered(
                        Rect {
                            x: rect.x + pad_x,
                            y: start_y + line + gap * 0.5,
                            width: text_w,
                            height: line,
                        },
                        AREA_HINT,
                        hint_style,
                    );
                }
            }),
        card_bounds,
    );

    let status_w = (area.width - 2.0 * pad_x).clamp(0.0, 360.0);
    let status_bounds = Rect {
        x: area.x + (area.width - status_w).max(0.0) * 0.5,
        y: card_bounds.y + card_bounds.height + gap,
        width: status_w,
        height: line,
    };
    let status = status_text(menu, wrap_id, comfortable_id, last_action);
    let status_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0));
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered(rect, &status, status_style);
            }),
        status_bounds,
    );
}

pub fn mount_menu(
    tree: &mut UnstyledTree,
    menu: &ContextMenu,
    submenu_id: NodeId,
    widths: ContextMenuWidths,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_context_menu(
        tree,
        menu,
        |id| {
            if id == submenu_id {
                widths.submenu
            } else {
                widths.root
            }
        },
        viewport,
        tokens,
    );
}

pub fn handle_event(
    tree: &UnstyledTree,
    tokens: &GeistTokens,
    menu: &mut ContextMenu,
    root_items: [NodeId; 4],
    last_action: &mut Option<&'static str>,
    trigger_region: Rect,
    event: &InputEvent,
) -> Vec<Effect> {
    let effects = handle_context_menu_event(tree, menu, event, trigger_region, tokens);
    for effect in &effects {
        if let Effect::Activated(id) = *effect
            && let Some(idx) = root_items.iter().position(|item_id| *item_id == id)
        {
            *last_action = Some(ROOT_ITEMS[idx]);
        }
    }
    effects
}
