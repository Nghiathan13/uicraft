//! Neutral Tree recipe — expandable hierarchy rows with indent guides, vector chevrons, and
//! optional tri-state checkboxes (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add tree`. Override `[parts.tree]` / `[parts.tree_row]` freely whenever needed.

use std::borrow::Cow;

use uicraft::{behaviors::TreeCollection, prelude::*};

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

/// Horizontal indentation per hierarchy level in logical pixels.
pub const TREE_INDENT_WIDTH: f64 = 16.0;
const TREE_PADDING: f64 = 4.0;
const CHEVRON_TO_CHECKBOX_GAP: f64 = 4.0;

const CHEVRON_RIGHT_SVG: &str = LucideIcon::ChevronRight.svg();
const CHEVRON_DOWN_SVG: &str = LucideIcon::ChevronDown.svg();
const CHECKMARK_SVG: &str = LucideIcon::Check.svg();
const INDETERMINATE_SVG: &str = LucideIcon::Minus.svg();

/// Vector SVG chevron for a tree branch disclosure indicator.
pub const fn tree_chevron_svg(expanded: bool) -> &'static str {
    if expanded {
        CHEVRON_DOWN_SVG
    } else {
        CHEVRON_RIGHT_SVG
    }
}

/// Vector SVG mark inside a tri-state tree checkbox (`None` when unchecked).
pub const fn tree_checkbox_svg(state: CheckedState) -> Option<&'static str> {
    match state {
        CheckedState::Unchecked => None,
        CheckedState::Checked => Some(CHECKMARK_SVG),
        CheckedState::Indeterminate => Some(INDETERMINATE_SVG),
    }
}

/// Configuration for [`mount_tree`].
#[derive(Debug, Clone)]
pub struct TreeRenderConfig {
    pub label: Cow<'static, str>,
    pub labelled_by: Option<NodeId>,
    pub z_index: i32,
    pub focused_node: Option<NodeId>,
    pub hovered_node: Option<NodeId>,
    pub toggle_id_for: Option<fn(NodeId) -> Option<NodeId>>,
    pub checkbox_id_for: Option<fn(NodeId) -> Option<NodeId>>,
}

impl Default for TreeRenderConfig {
    fn default() -> Self {
        Self {
            label: Cow::Borrowed("Tree"),
            labelled_by: None,
            z_index: 1,
            focused_node: None,
            hovered_node: None,
            toggle_id_for: None,
            checkbox_id_for: None,
        }
    }
}

impl TreeRenderConfig {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    pub const fn with_labelled_by(mut self, labelled_by: Option<NodeId>) -> Self {
        self.labelled_by = labelled_by;
        self
    }

    pub const fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    pub const fn with_focused_node(mut self, focused_node: Option<NodeId>) -> Self {
        self.focused_node = focused_node;
        self
    }

    pub const fn with_hovered_node(mut self, hovered_node: Option<NodeId>) -> Self {
        self.hovered_node = hovered_node;
        self
    }

    pub const fn with_toggle_id_for(mut self, f: fn(NodeId) -> Option<NodeId>) -> Self {
        self.toggle_id_for = Some(f);
        self
    }

    pub const fn with_checkbox_id_for(mut self, f: fn(NodeId) -> Option<NodeId>) -> Self {
        self.checkbox_id_for = Some(f);
        self
    }
}

fn contrast_border_on(tokens: &GeistTokens, preferred: Color, bg: Color) -> Color {
    [preferred, tokens.border_active, tokens.fg_muted, tokens.fg]
        .into_iter()
        .find(|&candidate| meets_wcag(candidate, bg, WcagLevel::UiComponent))
        .unwrap_or(tokens.fg)
}

fn verified_fg(preferred: Color, bg: Color, tokens: &GeistTokens) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else if meets_wcag(tokens.fg, bg, WcagLevel::AaNormal) {
        tokens.fg
    } else if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
        tokens.primary_fg
    } else {
        tokens.fg
    }
}

fn contrast_ring(tokens: &GeistTokens, bg: Color) -> Color {
    if meets_wcag(tokens.ring, tokens.canvas, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, tokens.surface, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, bg, WcagLevel::UiComponent)
    {
        tokens.ring
    } else {
        tokens.fg
    }
}

fn row_label_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

fn node_depth(collection: &TreeCollection, id: NodeId) -> usize {
    let max_steps = collection.nodes().len();
    let mut depth = 0;
    let mut cur = id;
    while let Some(pid) = collection.parent_of(cur) {
        depth += 1;
        if depth >= max_steps {
            break;
        }
        cur = pid;
    }
    depth
}

fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (left < right && top < bottom).then_some(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

pub fn tree_container_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("tree", ThemeRole::Surface);
    if tokens.part("tree").is_some() {
        return base;
    }
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    resolved = resolved.bg(bg).radius(tokens.radius_ctrl);
    base.base(resolved)
}

pub fn tree_row_style(tokens: &GeistTokens) -> Style {
    let rest_fg = verified_fg(tokens.fg, tokens.surface, tokens);
    let hover_fg = verified_fg(tokens.fg, tokens.surface_hover, tokens);
    let active_fg = verified_fg(tokens.fg, tokens.surface_active, tokens);
    let ring = contrast_ring(tokens, tokens.surface_active);

    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(rest_fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(hover_fg),
            ),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(active_fg),
            ),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .text_color(GeistTokens::rgb(active_fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_disabled),
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        );
    tokens.themed_only("tree_row", default)
}

pub fn tree_container_part(
    tree: &Tree,
    tree_id: NodeId,
    label: impl Into<Cow<'static, str>>,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(tree_id)
        .semantics(tree.tree_semantics(tree_id, label, Rect::default()))
        .style(tree_container_style(tokens))
}

/// Natural height for all currently visible rows inside `tree`.
pub fn tree_height(tree: &Tree, tokens: &GeistTokens) -> f64 {
    let row_h = f64::from(tokens.ctrl_height);
    let rows = tree.visible_rows().len().max(1) as f64;
    rows * row_h + 2.0 * TREE_PADDING
}

/// Measure the natural width across all nodes in `tree` (expanded or collapsed) so expanding
/// branches never clips labels or jitters the container width.
pub fn measure_tree_width(
    tree: &Tree,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = tree_row_style(tokens);
    let base_style = row_label_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let icon_sz = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let gap = f64::from(tokens.gap);
    let pad_x = f64::from(tokens.pad_x);
    let checkable = tree.is_checkable();
    let mut max_row_w: f64 = 0.0;

    for node in tree.collection().nodes() {
        let states: &[PartStateFlags] = if node.disabled {
            &[PartStateFlags::DISABLED]
        } else {
            &[PartStateFlags::NONE, PartStateFlags::SELECTED]
        };
        let max_label_w = states
            .iter()
            .map(|&flags| {
                let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                let text_style = TextStyle {
                    size: resolved.font_size.unwrap_or(base_style.size),
                    bold: resolved.font_bold.unwrap_or(false),
                    family: resolved.font_family.unwrap_or(base_style.family),
                    weight: resolved.font_weight.or(base_style.weight),
                    italic: resolved.font_italic.unwrap_or(base_style.italic),
                    ..base_style
                };
                let metrics = engine.measure_text_aligned(
                    &node.label,
                    text_style,
                    TextAlign::Left,
                    None,
                    scale,
                );
                (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
            })
            .fold(0.0, f64::max);

        let depth = node_depth(tree.collection(), node.id);
        let indent = depth as f64 * TREE_INDENT_WIDTH;
        let leading = indent
            + icon_sz
            + if checkable {
                CHEVRON_TO_CHECKBOX_GAP + icon_sz + gap
            } else {
                gap
            };
        max_row_w = max_row_w.max(leading + max_label_w + 2.0 * pad_x);
    }

    (max_row_w + 2.0 * TREE_PADDING).ceil()
}

struct TreeRowGeometry {
    chevron_rect: Option<Rect>,
    checkbox_rect: Option<Rect>,
    label_rect: Rect,
}

fn row_geometry(
    rect: Rect,
    depth: usize,
    checkable: bool,
    tokens: &GeistTokens,
) -> TreeRowGeometry {
    let pad_x = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let icon_sz = f64::from(tokens.icon_size).min(rect.height);
    let line_h = f64::from(tokens.line_height).min(rect.height);
    let base_x = rect.x + pad_x;
    let right_limit = (rect.x + rect.width - pad_x).max(base_x);
    let indent = depth as f64 * TREE_INDENT_WIDTH;
    let chevron_x = base_x + indent;
    let icon_y = rect.y + (rect.height - icon_sz) * 0.5;

    let chevron_rect = if icon_sz > 0.0 && chevron_x + icon_sz <= right_limit {
        Some(Rect {
            x: chevron_x,
            y: icon_y,
            width: icon_sz,
            height: icon_sz,
        })
    } else {
        None
    };

    let (checkbox_rect, text_x) = if checkable {
        let cb_x = chevron_x + icon_sz + CHEVRON_TO_CHECKBOX_GAP;
        let cb = if icon_sz > 0.0 && cb_x + icon_sz <= right_limit {
            Some(Rect {
                x: cb_x,
                y: icon_y,
                width: icon_sz,
                height: icon_sz,
            })
        } else {
            None
        };
        (cb, cb_x + icon_sz + gap)
    } else {
        (None, chevron_x + icon_sz + gap)
    };

    let label_rect = Rect {
        x: text_x,
        y: rect.y + (rect.height - line_h) * 0.5,
        width: (right_limit - text_x).max(0.0),
        height: line_h,
    };

    TreeRowGeometry {
        chevron_rect,
        checkbox_rect,
        label_rect,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_tree_row_content(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    state: &PartState,
    resolved: &BoxStyle,
    container_bg: Color,
    label: Cow<'static, str>,
    depth: usize,
    has_children: bool,
    expanded: bool,
    checkable: bool,
    checked: CheckedState,
    disabled: bool,
    tokens: &GeistTokens,
    base_label_style: TextStyle,
) {
    let is_disabled = disabled || state.is_disabled();
    let row_bg = match resolved.background {
        Some(Background::Solid(c)) if c.a > 0 => c,
        _ => container_bg,
    };
    let text_color = if is_disabled {
        tokens.fg_disabled
    } else {
        resolved
            .text_color
            .map_or(tokens.fg, |(r, g, b)| Color::from_rgb8(r, g, b))
    };

    let pad_x = f64::from(tokens.pad_x);
    let icon_sz = f64::from(tokens.icon_size).min(rect.height);
    let base_x = rect.x + pad_x;
    let right_limit = (rect.x + rect.width - pad_x).max(base_x);
    for level in 0..depth {
        let guide_x = base_x + level as f64 * TREE_INDENT_WIDTH + icon_sz * 0.5;
        if guide_x + 1.0 <= right_limit && rect.height > 0.0 {
            cx.fill_rounded_rect(
                Rect {
                    x: guide_x,
                    y: rect.y,
                    width: 1.0,
                    height: rect.height,
                },
                0.0,
                tokens.border,
            );
        }
    }

    let geom = row_geometry(rect, depth, checkable, tokens);
    if has_children
        && let Some(chevron_rect) = geom.chevron_rect
        && let Ok(icon) = SvgIcon::parse(tree_chevron_svg(expanded))
    {
        let chevron_color = if is_disabled {
            tokens.fg_disabled
        } else {
            contrast_border_on(tokens, tokens.fg_muted, row_bg)
        };
        cx.draw_svg(chevron_rect, icon, chevron_color);
    }

    if checkable && let Some(cb_rect) = geom.checkbox_rect {
        let box_radius = 4.0_f32.min((cb_rect.width * 0.5) as f32);
        if let Some(svg_src) = tree_checkbox_svg(checked) {
            let fill = if is_disabled {
                tokens.border_disabled
            } else if meets_wcag(tokens.primary_bg, row_bg, WcagLevel::UiComponent) {
                tokens.primary_bg
            } else {
                verified_fg(tokens.fg, row_bg, tokens)
            };
            let mark = if is_disabled {
                tokens.fg_disabled
            } else {
                verified_fg(tokens.primary_fg, fill, tokens)
            };
            cx.fill_rounded_rect(cb_rect, box_radius, fill);
            if let Ok(icon) = SvgIcon::parse(svg_src) {
                cx.draw_svg(cb_rect, icon, mark);
            }
        } else {
            if !is_disabled {
                cx.fill_rounded_rect(cb_rect, box_radius, tokens.surface);
            }
            let border = if is_disabled {
                tokens.border_disabled
            } else {
                contrast_border_on(tokens, tokens.fg_muted, row_bg)
            };
            cx.stroke_rounded_rect(cb_rect, box_radius, 1.5, border);
        }
    }

    if geom.label_rect.width > 0.0 && geom.label_rect.height > 0.0 && !label.is_empty() {
        let text_style = TextStyle {
            size: resolved.font_size.unwrap_or(base_label_style.size),
            bold: resolved.font_bold.unwrap_or(base_label_style.bold),
            family: resolved.font_family.unwrap_or(base_label_style.family),
            weight: resolved.font_weight.or(base_label_style.weight),
            italic: resolved.font_italic.unwrap_or(base_label_style.italic),
            rgb: GeistTokens::rgb(text_color),
            overflow: TextOverflow::Ellipsis,
            ..base_label_style
        };
        cx.draw_text_aligned(geom.label_rect, label, text_style, TextAlign::Left);
    }
}

pub fn tree_row_part(
    tree: &Tree,
    id: NodeId,
    label: &str,
    depth: usize,
    has_children: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let expanded = tree.is_expanded(id);
    let selected = tree.is_selected(id);
    let focused = tree.focused() == Some(id);
    let disabled = tree.collection().find(id).is_some_and(|n| n.disabled);
    let checkable = tree.is_checkable();
    let checked = tree.checked_state(id);

    let mut semantics = SemanticsNode::new(id, Role::TreeItem, label.to_string())
        .with_disabled(disabled)
        .with_selected(selected)
        .with_level(depth + 1);
    if let Some((pos, size)) = tree.sibling_position(id) {
        semantics = semantics.with_pos_in_set(pos).with_set_size(size);
    }
    if has_children {
        semantics = semantics.with_expanded(expanded);
    }
    if checkable {
        semantics = semantics.with_checked(checked);
    }

    let style = tree_row_style(tokens);
    let style_for_paint = style.clone();
    let label_cow: Cow<'static, str> = Cow::Owned(label.to_owned());
    let base_label_style = row_label_style(tokens);
    let container_bg = tokens.surface;
    let t = tokens.clone();

    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::OPEN, has_children && expanded)
                .with_flag(PartStateFlags::FOCUSED, focused)
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(
                    PartStateFlags::CHECKED,
                    checkable && checked != CheckedState::Unchecked,
                )
                .with_flag(
                    PartStateFlags::INDETERMINATE,
                    checkable && checked == CheckedState::Indeterminate,
                ),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let resolved = style_for_paint.resolve(state);
            paint_tree_row_content(
                cx,
                rect,
                state,
                &resolved,
                container_bg,
                label_cow.clone(),
                depth,
                has_children,
                expanded,
                checkable,
                checked,
                disabled,
                &t,
                base_label_style,
            );
        })
}

/// Mount a complete WAI-ARIA APG `Role::Tree` container and all visible `Role::TreeItem` rows
/// with pixel indentation, indent guides, vector chevrons, optional tri-state checkboxes, and
/// optional dedicated non-semantic toggle/checkbox hit areas.
pub fn mount_tree(
    ui_tree: &mut UnstyledTree,
    tree: &Tree,
    tree_id: NodeId,
    bounds: Rect,
    config: &TreeRenderConfig,
    tokens: &GeistTokens,
) {
    let z = config.z_index.max(1);
    let container_style = tree_container_style(tokens);
    let container_resolved = container_style.resolve(&PartState::new());
    let container_bg = match container_resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let container_radius = container_resolved.radius.unwrap_or(tokens.radius_ctrl);
    let inner_radius = (container_radius - 1.0).max(0.0);
    let inner_clip_rect = Rect {
        x: bounds.x + 1.0,
        y: bounds.y + 1.0,
        width: (bounds.width - 2.0).max(0.0),
        height: (bounds.height - 2.0).max(0.0),
    };

    let mut container_sem = tree.tree_semantics(tree_id, config.label.clone(), Rect::default());
    if let Some(label_id) = config.labelled_by {
        container_sem = container_sem.with_labelled_by([label_id]);
    }
    ui_tree.add_overlay(
        PartSpec::new(tree_id)
            .z_index(z)
            .semantics(container_sem)
            .style(container_style),
        bounds,
    );

    let row_style = tree_row_style(tokens);
    let base_label_style = row_label_style(tokens);
    let row_h = f64::from(tokens.ctrl_height);
    let inner_w = (bounds.width - 2.0 * TREE_PADDING).max(0.0);
    let checkable = tree.is_checkable();
    let rows = tree.visible_rows();

    for (index, row) in rows.into_iter().enumerate() {
        let row_rect = Rect {
            x: bounds.x + TREE_PADDING,
            y: bounds.y + TREE_PADDING + index as f64 * row_h,
            width: inner_w,
            height: row_h,
        };
        let row_sem = tree.item_semantics(&row, Cow::Owned(row.label.clone()), Rect::default());
        let selected = tree.is_selected(row.id);
        let checked = tree.checked_state(row.id);
        let row_focused = config
            .focused_node
            .map_or_else(|| tree.focused() == Some(row.id), |f| f == row.id);
        let toggle_id = if row.has_children {
            config.toggle_id_for.and_then(|f| f(row.id))
        } else {
            None
        };
        let checkbox_id = if checkable {
            config.checkbox_id_for.and_then(|f| f(row.id))
        } else {
            None
        };
        let subpart_hovered = config.hovered_node.is_some_and(|hid| {
            !row.disabled && (Some(hid) == toggle_id || Some(hid) == checkbox_id)
        });

        let style_for_paint = row_style.clone();
        let label_cow: Cow<'static, str> = Cow::Owned(row.label.clone());
        let t = tokens.clone();

        let spec = PartSpec::new(row.id)
            .z_index(z + 1)
            .interactive(true)
            .cursor(if row.disabled {
                CursorIcon::NotAllowed
            } else {
                CursorIcon::Pointer
            })
            .state(
                PartState::new()
                    .with_flag(PartStateFlags::SELECTED, selected)
                    .with_flag(PartStateFlags::OPEN, row.has_children && row.is_expanded)
                    .with_flag(PartStateFlags::FOCUSED, row_focused)
                    .with_flag(PartStateFlags::DISABLED, row.disabled)
                    .with_flag(
                        PartStateFlags::CHECKED,
                        checkable && checked != CheckedState::Unchecked,
                    )
                    .with_flag(
                        PartStateFlags::INDETERMINATE,
                        checkable && checked == CheckedState::Indeterminate,
                    ),
            )
            .semantics(row_sem)
            .render_slot(move |cx, rect, state| {
                let effective_state = if subpart_hovered && !row.disabled {
                    state.with_flag(PartStateFlags::HOVER, true)
                } else {
                    *state
                };
                let resolved = style_for_paint.resolve(&effective_state);
                cx.push_rounded_clip(inner_clip_rect, inner_radius);
                resolved.paint(cx, rect, None);
                paint_tree_row_content(
                    cx,
                    rect,
                    &effective_state,
                    &resolved,
                    container_bg,
                    label_cow.clone(),
                    row.depth,
                    row.has_children,
                    row.is_expanded,
                    checkable,
                    checked,
                    row.disabled,
                    &t,
                    base_label_style,
                );
                cx.pop_clip();
            });
        ui_tree.add_overlay_child(tree_id, spec, row_rect);
        ui_tree.keep_focus_visible_on_press(row.id);

        let geom = row_geometry(row_rect, row.depth, checkable, tokens);
        let hit_cursor = if row.disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        };
        if let (Some(tid), Some(chev)) = (toggle_id, geom.chevron_rect) {
            let hit_rect = Rect {
                x: (chev.x - 2.0).max(row_rect.x),
                y: row_rect.y + 2.0,
                width: (chev.width + 4.0).min(row_rect.width),
                height: (row_rect.height - 4.0).max(0.0),
            };
            if let Some(vis_hit) = intersect_rect(hit_rect, inner_clip_rect) {
                ui_tree.add_overlay_child(
                    row.id,
                    PartSpec::new(tid)
                        .z_index(z + 2)
                        .interactive(true)
                        .cursor(hit_cursor)
                        .state(PartState::new().with_flag(PartStateFlags::DISABLED, row.disabled)),
                    vis_hit,
                );
            }
        }
        if let (Some(cid), Some(cb)) = (checkbox_id, geom.checkbox_rect) {
            let hit_rect = Rect {
                x: (cb.x - 2.0).max(row_rect.x),
                y: row_rect.y + 2.0,
                width: (cb.width + 4.0).min(row_rect.width),
                height: (row_rect.height - 4.0).max(0.0),
            };
            if let Some(vis_hit) = intersect_rect(hit_rect, inner_clip_rect) {
                ui_tree.add_overlay_child(
                    row.id,
                    PartSpec::new(cid)
                        .z_index(z + 2)
                        .interactive(true)
                        .cursor(hit_cursor)
                        .state(PartState::new().with_flag(PartStateFlags::DISABLED, row.disabled)),
                    vis_hit,
                );
            }
        }
    }
}
