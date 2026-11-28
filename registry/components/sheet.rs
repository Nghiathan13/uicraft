//! Neutral Sheet / Drawer recipe — spring-animated edge panel (`r=12 · font=12`).
//! Installed via `uicraft add sheet`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn sheet_rect(sheet: &Sheet, viewport: Size, thickness: f64) -> Rect {
    let p = sheet.slide_progress().clamp(0.0, 1.0) as f64;
    let offset = (1.0 - p) * thickness + sheet.swipe_offset();
    match sheet.side() {
        SheetSide::Right => Rect {
            x: viewport.width - thickness + offset,
            y: 0.0,
            width: thickness,
            height: viewport.height,
        },
        SheetSide::Left => Rect {
            x: -offset,
            y: 0.0,
            width: thickness,
            height: viewport.height,
        },
        SheetSide::Bottom => Rect {
            x: 0.0,
            y: viewport.height - thickness + offset,
            width: viewport.width,
            height: thickness,
        },
        SheetSide::Top => Rect {
            x: 0.0,
            y: -offset,
            width: viewport.width,
            height: thickness,
        },
    }
}

pub fn mount_sheet_overlay(
    tree: &mut UnstyledTree,
    sheet: &Sheet,
    title: &'static str,
    viewport: Size,
    thickness: f64,
    children: impl IntoIterator<Item = NodeId>,
    tokens: &GeistTokens,
) {
    if !sheet.is_visible() {
        return;
    }
    if let Some(backdrop_id) = sheet.backdrop_id() {
        let alpha = (sheet.slide_progress().clamp(0.0, 1.0) * 140.0) as u8;
        tree.add_overlay(
            PartSpec::new(backdrop_id)
                .z_index(20)
                .interactive(true)
                .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, alpha)))),
            Rect {
                x: 0.0,
                y: 0.0,
                width: viewport.width,
                height: viewport.height,
            },
        );
    }

    let rect = sheet_rect(sheet, viewport, thickness);
    if let Some(sem) = sheet.semantics_node(title, rect, children) {
        tree.add_overlay(
            PartSpec::new(sheet.id())
                .z_index(25)
                .interactive(true)
                .text(title)
                .semantics(sem)
                .style(tokens.overlay_style()),
            rect,
        );
    }
}
