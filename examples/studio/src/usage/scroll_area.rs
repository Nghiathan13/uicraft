use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    scroll_area::{
        ScrollAreaRenderConfig, mount_interactive_scroll_area, with_scroll_area_content,
    },
    tokens::GeistTokens,
};

pub const LABEL: &str = "Release changelog";
pub const JUMP_BOTTOM_LABEL: &str = "Jump to bottom";
pub const BACK_TOP_LABEL: &str = "Back to top";

const CONTENT_PAD: f64 = 10.0;
const ENTRY_HEIGHT: f64 = 64.0;
const ENTRY_GAP: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangelogEntry {
    pub version: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
}

pub const CHANGELOG_ENTRIES: [ChangelogEntry; 16] = [
    ChangelogEntry {
        version: "v0.52.0",
        title: "Accessible ScrollArea & Role::ScrollBar",
        summary: "Adds keyboard Arrow/Page/Space/Home/End scrolling and WCAG-verified thumb.",
    },
    ChangelogEntry {
        version: "v0.51.0",
        title: "Hierarchical Tree with tri-state checkboxes",
        summary: "Supports roving focus, typeahead search, and indeterminate parent sync.",
    },
    ChangelogEntry {
        version: "v0.50.0",
        title: "Variable-height Fenwick VirtualList",
        summary: "Virtualizes 10,000+ rows in O(log N) with live row height updates.",
    },
    ChangelogEntry {
        version: "v0.49.0",
        title: "DataGrid column sorting & resize handles",
        summary: "Adds 2D cell navigation, column dragging, and synced vertical scrollbar.",
    },
    ChangelogEntry {
        version: "v0.48.0",
        title: "ColorPicker 2D HSV area & alpha ramp",
        summary: "Provides checkerboard alpha preview and keyboard hue/saturation stepping.",
    },
    ChangelogEntry {
        version: "v0.47.0",
        title: "DateRangePicker with preset intervals",
        summary: "Synchronizes two-step range hover previews across calendar months.",
    },
    ChangelogEntry {
        version: "v0.46.0",
        title: "DatePicker popup calendar dialog",
        summary: "Auto-flips floating calendar grid with Escape focus restoration.",
    },
    ChangelogEntry {
        version: "v0.45.0",
        title: "Calendar WAI-ARIA 1.2 date grid",
        summary: "Implements 7-column keyboard navigation and locale-safe month paging.",
    },
    ChangelogEntry {
        version: "v0.44.0",
        title: "Combobox filterable multi-select tags",
        summary: "Combines live option filtering with removable token chips and Backspace.",
    },
    ChangelogEntry {
        version: "v0.43.0",
        title: "Listbox typeahead & multi-selection",
        summary: "Supports Shift range selection, Ctrl+A, and 500ms typeahead matching.",
    },
    ChangelogEntry {
        version: "v0.42.0",
        title: "Toast polite & assertive live queue",
        summary: "Pauses auto-dismiss timers on hover or focus inside the toast stack.",
    },
    ChangelogEntry {
        version: "v0.41.0",
        title: "Stepper linear & non-linear workflows",
        summary: "Tracks active step completion and aria-current step semantics.",
    },
    ChangelogEntry {
        version: "v0.40.0",
        title: "Pagination smart ellipsis collapsing",
        summary: "Keeps boundary pages visible while adapting cleanly to container width.",
    },
    ChangelogEntry {
        version: "v0.39.0",
        title: "Breadcrumb navigation landmark",
        summary: "Renders semantic separators and aria-current page status.",
    },
    ChangelogEntry {
        version: "v0.38.0",
        title: "Toolbar roving focus & toggle group",
        summary: "Coordinates horizontal button actions with single Tab stop ergonomics.",
    },
    ChangelogEntry {
        version: "v0.37.0",
        title: "Exact-damage CPU/GPU runtime pipeline",
        summary: "Computes pixel-accurate dirty rects for 120fps desktop compositing.",
    },
];

pub fn total_content_height() -> f64 {
    let count = CHANGELOG_ENTRIES.len();
    CONTENT_PAD * 2.0 + count as f64 * ENTRY_HEIGHT + count.saturating_sub(1) as f64 * ENTRY_GAP
}

pub fn create_scroll_area(
    area_id: NodeId,
    v_thumb_id: NodeId,
    v_track_id: NodeId,
    action_btn_id: NodeId,
) -> (ScrollArea, Button) {
    let area = ScrollArea::new(
        area_id,
        v_thumb_id,
        Size {
            width: 496.0,
            height: 262.0,
        },
        Size {
            width: 496.0,
            height: total_content_height(),
        },
    )
    .with_vertical_track(v_track_id)
    .with_vertical_track_drag(true);
    (area, Button::new(action_btn_id))
}

pub fn owns_node(area: &ScrollArea, action_btn_id: NodeId, id: NodeId) -> bool {
    id == action_btn_id || area.contains(id)
}

pub fn tab_order(
    area_id: NodeId,
    action_btn_id: NodeId,
    v_thumb_id: Option<NodeId>,
) -> Vec<NodeId> {
    let mut order = Vec::with_capacity(3);
    order.push(action_btn_id);
    order.push(area_id);
    if let Some(thumb) = v_thumb_id {
        order.push(thumb);
    }
    order
}

pub fn action_button_label(area: &ScrollArea) -> &'static str {
    if area.scroll_progress_y() >= 0.5 {
        BACK_TOP_LABEL
    } else {
        JUMP_BOTTOM_LABEL
    }
}

pub fn toggle_scroll_edge(area: &mut ScrollArea) -> Vec<Effect> {
    if area.scroll_progress_y() >= 0.5 {
        area.scroll_to(0.0, 0.0)
    } else {
        area.scroll_to(0.0, area.max_scroll_y())
    }
}

pub fn measure_action_button_width(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let resolved = button_style(tokens).resolve(&PartState::new());
    let style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..TextStyle::default()
    };
    let align = resolved.text_align.unwrap_or(TextAlign::Center);
    let pixel_scale = f64::from(scale.max(0.01));
    let max_text_w = [JUMP_BOTTOM_LABEL, BACK_TOP_LABEL]
        .into_iter()
        .map(|label| {
            let width = engine
                .measure_text_aligned(label, style, align, None, scale)
                .width;
            (f64::from(width) * pixel_scale).ceil() / pixel_scale
        })
        .fold(0.0, f64::max);
    (max_text_w + 2.0 * f64::from(tokens.pad_x)).ceil()
}

pub fn status_text(area: &ScrollArea, focused_node: Option<NodeId>) -> String {
    let pct = (area.scroll_progress_y() * 100.0).round() as u32;
    let state = if area.is_dragging() {
        "Dragging"
    } else if focused_node == Some(area.v_thumb_id()) {
        "Scrollbar"
    } else if focused_node == Some(area.area_id()) {
        "Region"
    } else {
        "Idle"
    };
    format!(
        "Offset: {:.0}/{:.0} px · {pct}% · Focus: {state}",
        area.offset_y(),
        area.max_scroll_y(),
    )
}

pub fn scroll_bounds(area: Rect, tokens: &GeistTokens) -> Rect {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_w = 508.0_f64.min(area.width).max(260.0_f64.min(area.width));
    let avail_h = (area.height - ctrl_h - line_h - 2.0 * gap).max(96.0);
    let scroll_h = 264.0_f64.min(avail_h);
    let total_h = ctrl_h + gap + scroll_h + gap + line_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    Rect {
        x,
        y: top_y + ctrl_h + gap,
        width: box_w,
        height: scroll_h,
    }
}

fn verified_fg(preferred: Color, bg: Color, fallback: Color) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else {
        fallback
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_scroll_area_preview(
    tree: &mut UnstyledTree,
    area_state: &mut ScrollArea,
    action_btn: &Button,
    [label_id, status_id]: [NodeId; 2],
    focused_node: Option<NodeId>,
    action_btn_width: f64,
    bounds_area: Rect,
    pointer: Option<Point>,
    tokens: &GeistTokens,
) {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_rect = scroll_bounds(bounds_area, tokens);
    let header_y = box_rect.y - gap - ctrl_h;
    let btn_w = action_btn_width.min((box_rect.width * 0.55).max(96.0));

    let label_rect = Rect {
        x: box_rect.x,
        y: header_y + (ctrl_h - line_h) * 0.5,
        width: (box_rect.width - btn_w - gap).max(0.0),
        height: line_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let btn_rect = Rect {
        x: box_rect.x + box_rect.width - btn_w,
        y: header_y,
        width: btn_w,
        height: ctrl_h,
    };
    tree.add_overlay(
        button_part(
            action_btn,
            action_button_label(area_state),
            tokens.control_layout(btn_w as f32),
            tokens,
        )
        .z_index(1),
        btn_rect,
    );

    let config = ScrollAreaRenderConfig::new(LABEL).with_labelled_by(Some(label_id));
    let metrics = mount_interactive_scroll_area(
        tree,
        area_state,
        box_rect,
        &config,
        tokens,
        pointer,
        |_, _| {},
    );
    with_scroll_area_content(tree, metrics, tokens, |tree, content| {
        mount_entries(
            tree,
            area_state.area_id(),
            content,
            metrics.viewport_rect,
            tokens,
        );
    });

    let status = status_text(area_state, focused_node);
    let max_status_w = (bounds_area.width - 2.0 * f64::from(tokens.pad_x)).max(box_rect.width);
    let status_w = box_rect.width.max(460.0).min(max_status_w);
    let status_rect = Rect {
        x: bounds_area.x + ((bounds_area.width - status_w) * 0.5).max(0.0),
        y: box_rect.y + box_rect.height + gap,
        width: status_w,
        height: line_h,
    };
    let status_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .static_text(tokens.selectable_text(status, status_style, TextAlign::Center)),
        status_rect,
    );
}

fn mount_entries(
    tree: &mut UnstyledTree,
    parent: NodeId,
    content: Rect,
    viewport: Rect,
    tokens: &GeistTokens,
) {
    let card_bg = tokens.surface_elevated;
    let pill_bg = tokens.surface_active;
    let title_fg = verified_fg(tokens.fg, card_bg, tokens.fg);
    let summary_fg = verified_fg(tokens.fg_muted, card_bg, title_fg);
    let pill_fg = verified_fg(tokens.fg, pill_bg, tokens.fg);
    let line_height = f64::from(tokens.line_height);
    let title_style = tokens
        .control_text(title_fg)
        .weight(600)
        .overflow(TextOverflow::Ellipsis);
    let summary_style = tokens
        .control_text(summary_fg)
        .overflow(TextOverflow::Ellipsis);
    let pill_font = (tokens.font_size - 1.0).max(10.0);
    let pill_style = TextStyle::new(pill_font, GeistTokens::rgb(pill_fg)).weight(600);
    let card_style = Style::new().base(
        BoxStyle::new()
            .bg(card_bg)
            .border(1.0, tokens.border)
            .radius(tokens.radius_ctrl),
    );
    let pill_surface = Style::new().base(
        BoxStyle::new()
            .bg(pill_bg)
            .border(1.0, tokens.border)
            .radius(999.0),
    );

    for (index, entry) in CHANGELOG_ENTRIES.iter().enumerate() {
        let base = 47_000 + index as u64 * 4;
        let card = Rect {
            x: content.x + CONTENT_PAD,
            y: content.y + CONTENT_PAD + index as f64 * (ENTRY_HEIGHT + ENTRY_GAP),
            width: (content.width - CONTENT_PAD * 2.0).max(0.0),
            height: ENTRY_HEIGHT,
        };
        let visible = card.y + card.height > viewport.y && card.y < viewport.y + viewport.height;
        if visible {
            tree.add_overlay_child(
                parent,
                PartSpec::new(NodeId(base)).style(card_style.clone()),
                card,
            );
        }
        let inner_x = card.x + 10.0;
        let inner_width = (card.width - 20.0).max(0.0);
        let top = card.y + 10.0;
        let pill_width = 56.0_f64.min(inner_width * 0.35);
        let pill_height = (line_height + 2.0).min(ENTRY_HEIGHT * 0.45);
        let pill = Rect {
            x: inner_x,
            y: top + (line_height - pill_height) * 0.5,
            width: pill_width,
            height: pill_height,
        };
        let title_x = inner_x + pill_width + f64::from(tokens.gap);
        let title = Rect {
            x: title_x,
            y: top,
            width: (inner_x + inner_width - title_x).max(0.0),
            height: line_height,
        };
        let summary = Rect {
            x: inner_x,
            y: top + line_height + 6.0,
            width: inner_width,
            height: line_height,
        };
        for (offset, text, rect, style, align, separator) in [
            (1, entry.version, pill, pill_style, TextAlign::Center, " "),
            (2, entry.title, title, title_style, TextAlign::Left, "\n"),
            (
                3,
                entry.summary,
                summary,
                summary_style,
                TextAlign::Left,
                "\n",
            ),
        ] {
            let id = NodeId(base + offset);
            let mut part = PartSpec::new(id)
                .semantics(SemanticsNode::new(id, Role::Label, text))
                .static_text(
                    tokens
                        .selectable_text(text, style, align)
                        .with_selection_separator(separator),
                );
            if offset == 1 && visible {
                part = part.style(pill_surface.clone());
            }
            tree.add_overlay_child(parent, part, rect);
        }
    }
}
