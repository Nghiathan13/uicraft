use uicraft::prelude::*;
use uicraft_components::{
    tabs::{tab_panel_semantics, tab_trigger_for_panel_part, tab_trigger_size},
    tokens::GeistTokens,
};

pub const LABELS: [&str; 3] = ["Overview", "Models", "Profiles"];
const CONTENT: [&str; 3] = [
    "Workspace details.",
    "Local models in use.",
    "Saved tuning profiles.",
];

pub fn create_tabs(ids: [NodeId; 3]) -> Tabs {
    Tabs::horizontal(ids, TabsActivationMode::Automatic).with_host_focus_management()
}

pub fn measure_tabs(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> [Size; 3] {
    LABELS.map(|label| tab_trigger_size(label, tokens, engine, scale))
}

// The host puts the selected tab and the active panel in sequential focus order.
pub fn mount_tabs(
    tree: &mut UnstyledTree,
    tabs: &Tabs,
    [list, panel, text]: [NodeId; 3],
    area: Rect,
    sizes: [Size; 3],
    tokens: &GeistTokens,
) {
    let gap = f64::from(tokens.gap);
    let row_width = sizes.iter().map(|size| size.width).sum::<f64>() + 2.0 * gap;
    let row_height = f64::from(tokens.ctrl_height);
    let panel_height = f64::from(tokens.line_height + 2.0 * tokens.pad_y);
    let row = Rect {
        x: area.x + ((area.width - row_width) * 0.5).max(0.0),
        y: area.y + ((area.height - row_height - gap - panel_height) * 0.5).max(0.0),
        width: row_width,
        height: row_height,
    };
    tree.add_overlay(
        PartSpec::new(list).semantics(
            SemanticsNode::new(list, Role::TabList, "Workspace views")
                .with_orientation(tabs.orientation()),
        ),
        row,
    );
    let mut x = row.x;
    for ((id, label), size) in tabs.tab_ids().iter().copied().zip(LABELS).zip(sizes) {
        let tab = tab_trigger_for_panel_part(tabs, id, label, panel, Default::default(), tokens);
        tree.add_overlay_child(
            list,
            tab,
            Rect {
                x,
                width: size.width,
                ..row
            },
        );
        x += size.width + gap;
    }

    let Some(selected) = tabs.selected() else {
        return;
    };
    let Some(index) = tabs.tab_ids().iter().position(|id| *id == selected) else {
        return;
    };
    let panel_bounds = Rect {
        y: row.y + row.height + gap,
        height: panel_height,
        ..row
    };
    let style = tokens.surface_style().when(
        PartStateFlags::FOCUS_VISIBLE,
        BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
    );
    tree.add_overlay(
        PartSpec::new(panel)
            .style(style)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(tab_panel_semantics(panel, selected)),
        panel_bounds,
    );
    let label = CONTENT[index];
    let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .overflow(TextOverflow::Ellipsis);
    let pad = f64::from(tokens.pad_x);
    tree.add_overlay_child(
        panel,
        PartSpec::new(text)
            .semantics(SemanticsNode::new(text, Role::Label, label))
            .static_text(tokens.selectable_text(label, style, TextAlign::Left)),
        Rect {
            x: panel_bounds.x + pad,
            width: (panel_bounds.width - 2.0 * pad).max(0.0),
            ..panel_bounds
        },
    );
}
