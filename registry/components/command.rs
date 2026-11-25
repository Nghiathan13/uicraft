//! Geist Command Palette recipe — `Cmd+K` spotlight search surface & row styles.
//! Installed via `uicraft add command`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn command_surface_style(tokens: &GeistTokens) -> Style {
    Style::new().base(
        BoxStyle::new()
            .bg(tokens.surface)
            .border(1.0, tokens.border_strong)
            .radius(12.0)
            .shadow(28.0, 0.0, 10.0, Color::from_rgba8(0, 0, 0, 150)),
    )
}

pub fn command_item_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(6.0)
                .text(13.5, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HIGHLIGHTED,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .text(13.5, true, GeistTokens::rgb(tokens.fg)),
        )
}

pub fn mount_command_palette(
    tree: &mut UnstyledTree,
    palette: &CommandPalette,
    surface_id: NodeId,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !palette.is_open() {
        return;
    }

    let w = 480.0_f64.min((viewport.width - 40.0).max(280.0));
    let items = palette.filtered_commands();
    let row_h = 34.0;
    let h = 52.0 + (items.len().min(6) as f64) * row_h + 12.0;
    let rect = Rect {
        x: (viewport.width - w) * 0.5,
        y: (viewport.height * 0.18).max(32.0),
        width: w,
        height: h,
    };

    let header = if palette.query().is_empty() {
        "Type a command or search...".to_string()
    } else {
        format!("> {}", palette.query())
    };

    tree.add_overlay(
        PartSpec::new(surface_id)
            .z_index(30)
            .interactive(true)
            .text(header)
            .style(command_surface_style(tokens)),
        rect,
    );

    for (idx, item) in items.into_iter().take(6).enumerate() {
        let row_rect = Rect {
            x: rect.x + 8.0,
            y: rect.y + 48.0 + (idx as f64) * row_h,
            width: rect.width - 16.0,
            height: row_h - 2.0,
        };
        let highlighted = palette.highlighted() == Some(item.id);
        tree.add_overlay_child(
            surface_id,
            PartSpec::new(item.id)
                .interactive(true)
                .state(PartState::new().with_flag(PartStateFlags::HIGHLIGHTED, highlighted))
                .text(item.label.clone())
                .style(command_item_style(tokens)),
            row_rect,
        );
    }
}
