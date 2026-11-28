//! Neutral DataGrid recipe — header & row styles (`row_h=32 · font=12 · r=8`).
//! Installed via `uicraft add data-grid`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn data_grid_header_style(tokens: &GeistTokens) -> Style {
    tokens.interactive_style()
}

pub fn data_grid_cell_style(tokens: &GeistTokens, selected: bool) -> Style {
    let bg = if selected {
        tokens.surface_active
    } else {
        Color::TRANSPARENT
    };
    Style::new()
        .base(
            BoxStyle::new()
                .bg(bg)
                .border(1.0, tokens.border_disabled)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
}

pub fn data_grid_column_header_part(
    grid: &DataGrid,
    col_idx: usize,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    let col = grid.columns().get(col_idx)?;
    let arrow = match grid.sort_state() {
        Some(s) if s.column_index == col_idx && s.direction == SortDirection::Ascending => " ↑",
        Some(s) if s.column_index == col_idx && s.direction == SortDirection::Descending => " ↓",
        _ => "",
    };
    Some(
        PartSpec::new(col.id)
            .layout(layout)
            .interactive(true)
            .text(format!("{}{arrow}", col.label))
            .semantics(SemanticsNode::new(
                col.id,
                Role::ColumnHeader,
                col.label.clone(),
            ))
            .style(data_grid_header_style(tokens)),
    )
}
