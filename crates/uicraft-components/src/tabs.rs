//! Neutral Tabs recipe — `h=32 · font=12 · lh=16 · pad=8x8 · r=8`.
//! Installed via `uicraft add tabs`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn tab_trigger_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new()
                .bg(tokens.surface_pressed)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .text_color(GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

/// Natural trigger size with the theme's control height and horizontal padding.
/// Include custom selected label styles so selecting a tab leaves the row in place.
pub fn tab_trigger_size(
    label: &str,
    tokens: &GeistTokens,
    text_engine: &mut TextEngine,
    scale: f32,
) -> Size {
    let style = tokens.themed_only("tabs", tab_trigger_style(tokens));
    let scale = scale.max(0.01);
    let label_width = [PartStateFlags::NONE, PartStateFlags::SELECTED]
        .into_iter()
        .map(|flags| {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            let text = TextStyle {
                size: resolved.font_size.unwrap_or(14.0),
                bold: resolved.font_bold.unwrap_or(false),
                family: resolved.font_family.unwrap_or_default(),
                weight: resolved.font_weight,
                italic: resolved.font_italic.unwrap_or(false),
                ..TextStyle::default()
            };
            text_engine
                .measure_text_aligned(
                    label,
                    text,
                    resolved.text_align.unwrap_or(TextAlign::Center),
                    None,
                    scale,
                )
                .width
        })
        .fold(0.0, f32::max);
    let pixel_scale = f64::from(scale);
    let text_width = (f64::from(label_width) * pixel_scale).ceil() / pixel_scale;
    Size {
        width: (text_width + 2.0 * f64::from(tokens.pad_x)).ceil(),
        height: f64::from(tokens.ctrl_height),
    }
}

pub fn tab_trigger_part(
    tabs: &Tabs,
    id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = tabs.is_selected(id);
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::PRESSED, tabs.is_pressed(id)),
        )
        .text(label)
        .semantics(SemanticsNode::new(id, Role::Tab, label).with_selected(selected))
        .style(tokens.themed_only("tabs", tab_trigger_style(tokens)))
}

/// Link the selected tab to the panel mounted by the host.
pub fn tab_trigger_for_panel_part(
    tabs: &Tabs,
    id: NodeId,
    label: &'static str,
    panel: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut trigger = tab_trigger_part(tabs, id, label, layout, tokens);
    if tabs.is_selected(id)
        && let Some(semantics) = trigger.semantics.as_mut()
    {
        semantics.controls.push(panel);
    }
    trigger
}

/// Host one mounted panel, with its accessible label taken from the selected tab.
pub fn tab_panel_semantics(panel: NodeId, selected_tab: NodeId) -> SemanticsNode {
    SemanticsNode::new(panel, Role::TabPanel, "").with_labelled_by([selected_tab])
}
