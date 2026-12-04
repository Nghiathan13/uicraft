use uicraft::prelude::*;
use uicraft_components::{
    context_menu::context_menu_width,
    menubar::{handle_menubar_event, menubar_trigger_widths, mount_menubar, mount_menubar_menus},
    tokens::GeistTokens,
};

pub const BAR_LABEL: &str = "Workspace menu bar";
pub const ENTRY_LABELS: [&str; 3] = ["File", "Edit", "View"];
pub const FILE_LABELS: [&str; 3] = ["New file", "Save", "Revert"];
pub const EDIT_LABELS: [&str; 3] = ["Undo", "Redo", "Word wrap"];
pub const VIEW_LABELS: [&str; 2] = ["Zoom", "Reset layout"];
pub const ZOOM_LABELS: [&str; 3] = ["90%", "100%", "125%"];

#[derive(Clone, Copy)]
pub struct MenubarMetrics {
    pub triggers: [f64; 3],
    pub file_menu: f64,
    pub edit_menu: f64,
    pub view_menu: f64,
    pub zoom_submenu: f64,
}

pub fn status_text(
    bar: &MenuBar,
    wrap_id: NodeId,
    zoom_items: [NodeId; 3],
    last_action: Option<&'static str>,
) -> String {
    let action = last_action.unwrap_or("Ready");
    let wrap = if bar.item_checked(wrap_id) == Some(true) {
        "On"
    } else {
        "Off"
    };
    let zoom = if bar.item_checked(zoom_items[0]) == Some(true) {
        ZOOM_LABELS[0]
    } else if bar.item_checked(zoom_items[2]) == Some(true) {
        ZOOM_LABELS[2]
    } else {
        ZOOM_LABELS[1]
    };
    format!("Action: {action} · Wrap: {wrap} · Zoom: {zoom}")
}

#[allow(clippy::too_many_arguments)]
pub fn create_menubar(
    bar_id: NodeId,
    triggers: [NodeId; 3],
    menus: [NodeId; 3],
    zoom_submenu_id: NodeId,
    file_items: [NodeId; 3],
    edit_items: [NodeId; 3],
    view_items: [NodeId; 2],
    zoom_items: [NodeId; 3],
) -> MenuBar {
    MenuBar::new(
        bar_id,
        [
            MenuBarEntry {
                trigger_id: triggers[0],
                menu_id: menus[0],
                label: ENTRY_LABELS[0].into(),
                disabled: false,
                items: vec![
                    MenuItem::action(file_items[0], FILE_LABELS[0]),
                    MenuItem::action(file_items[1], FILE_LABELS[1]),
                    MenuItem::action(file_items[2], FILE_LABELS[2]).with_disabled(true),
                ],
            },
            MenuBarEntry {
                trigger_id: triggers[1],
                menu_id: menus[1],
                label: ENTRY_LABELS[1].into(),
                disabled: false,
                items: vec![
                    MenuItem::action(edit_items[0], EDIT_LABELS[0]),
                    MenuItem::action(edit_items[1], EDIT_LABELS[1]),
                    MenuItem::checkbox(edit_items[2], EDIT_LABELS[2], true),
                ],
            },
            MenuBarEntry {
                trigger_id: triggers[2],
                menu_id: menus[2],
                label: ENTRY_LABELS[2].into(),
                disabled: false,
                items: vec![
                    MenuItem::submenu(
                        view_items[0],
                        zoom_submenu_id,
                        VIEW_LABELS[0],
                        [
                            MenuItem::radio(zoom_items[0], ZOOM_LABELS[0], 1, false),
                            MenuItem::radio(zoom_items[1], ZOOM_LABELS[1], 1, true),
                            MenuItem::radio(zoom_items[2], ZOOM_LABELS[2], 1, false),
                        ],
                    ),
                    MenuItem::action(view_items[1], VIEW_LABELS[1]),
                ],
            },
        ],
    )
}

pub fn measure_menubar(
    bar: &MenuBar,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> MenubarMetrics {
    let trig = menubar_trigger_widths(bar, tokens, engine, scale);
    let entries = bar.entries();
    let file_menu = context_menu_width(&entries[0].items, tokens, engine, scale);
    let edit_menu = context_menu_width(&entries[1].items, tokens, engine, scale);
    let view_menu = context_menu_width(&entries[2].items, tokens, engine, scale);
    let zoom_submenu = entries[2]
        .items
        .iter()
        .find_map(|item| match &item.kind {
            MenuItemKind::Submenu { items, .. } => {
                Some(context_menu_width(items, tokens, engine, scale))
            }
            _ => None,
        })
        .unwrap_or(view_menu);
    MenubarMetrics {
        triggers: [
            trig.first().copied().unwrap_or(64.0),
            trig.get(1).copied().unwrap_or(64.0),
            trig.get(2).copied().unwrap_or(64.0),
        ],
        file_menu,
        edit_menu,
        view_menu,
        zoom_submenu,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_bar(
    tree: &mut UnstyledTree,
    bar: &MenuBar,
    status_id: NodeId,
    wrap_id: NodeId,
    zoom_items: [NodeId; 3],
    last_action: Option<&'static str>,
    area: Rect,
    metrics: MenubarMetrics,
    tokens: &GeistTokens,
) {
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let pad_x = f64::from(tokens.pad_x);
    let bar_h = f64::from(tokens.ctrl_height) + 8.0;
    let total_h = bar_h + gap + line;
    let bar_w = metrics.triggers.iter().sum::<f64>() + 16.0;
    let origin = Point {
        x: area.x + ((area.width - bar_w) * 0.5).max(0.0),
        y: area.y + ((area.height - total_h) * 0.5).max(0.0),
    };
    let bar_rect = mount_menubar(tree, bar, BAR_LABEL, origin, &metrics.triggers, tokens);

    let status_w = (area.width - 2.0 * pad_x).clamp(0.0, 360.0);
    let status_bounds = Rect {
        x: area.x + (area.width - status_w).max(0.0) * 0.5,
        y: bar_rect.y + bar_rect.height + gap,
        width: status_w,
        height: line,
    };
    let status = status_text(bar, wrap_id, zoom_items, last_action);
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

pub fn mount_menus(
    tree: &mut UnstyledTree,
    bar: &MenuBar,
    menus: [NodeId; 3],
    zoom_submenu_id: NodeId,
    metrics: MenubarMetrics,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_menubar_menus(
        tree,
        bar,
        |id| {
            if id == menus[0] {
                metrics.file_menu
            } else if id == menus[1] {
                metrics.edit_menu
            } else if id == menus[2] {
                metrics.view_menu
            } else if id == zoom_submenu_id {
                metrics.zoom_submenu
            } else {
                metrics.file_menu
            }
        },
        viewport,
        tokens,
    );
}

pub fn handle_event(
    tree: &UnstyledTree,
    tokens: &GeistTokens,
    bar: &mut MenuBar,
    action_items: &[(NodeId, &'static str)],
    last_action: &mut Option<&'static str>,
    event: &InputEvent,
) -> Vec<Effect> {
    let effects = handle_menubar_event(tree, bar, event, tokens);
    for effect in &effects {
        if let Effect::Activated(id) = *effect
            && let Some(&(_, label)) = action_items.iter().find(|&&(item_id, _)| item_id == id)
        {
            *last_action = Some(label);
        }
    }
    effects
}
