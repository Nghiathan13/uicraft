use uicraft::prelude::*;
use uicraft_components::{
    card::card_part,
    sidebar::{
        SIDEBAR_COLLAPSED_WIDTH, sidebar_container_part_with_width, sidebar_link_part,
        sidebar_toggle_button_part,
    },
    tokens::GeistTokens,
};

const PAGES: [(&str, &str); 3] = [
    ("Overview", "3 active projects"),
    ("Models", "2 local models"),
    ("Settings", "Auto-save enabled"),
];

pub struct SidebarPreview {
    controls: [Button; 4],
    heading: NodeId,
    current: usize,
    collapsed: bool,
}

impl SidebarPreview {
    pub fn new(toggle: NodeId, [first, second, third]: [NodeId; 3], heading: NodeId) -> Self {
        Self {
            controls: [toggle, first, second, third].map(Button::new),
            heading,
            current: 0,
            collapsed: false,
        }
    }

    pub fn owns_focus(&self, id: NodeId) -> bool {
        self.heading == id || self.tab_order().any(|button| button == id)
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.controls.iter().map(Button::id)
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let mut effects: Vec<_> = self
            .controls
            .iter_mut()
            .filter(|button| Some(button.id()) != target)
            .flat_map(|button| button.set_focused(false))
            .collect();
        if let Some(button) = self
            .controls
            .iter_mut()
            .find(|button| Some(button.id()) == target)
        {
            effects.extend(button.set_focused(true));
        }
        effects
    }

    // The host moves to the destination heading on activation. Tab is normal
    // sequential navigation. Only the disclosure button handles Space.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let index = match event {
            InputEvent::PointerDown {
                target: Some(id),
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::SemanticAction { target: id, .. } => {
                self.controls.iter().position(|button| button.id() == *id)
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::WindowFocused(false) => self.controls.iter().position(Button::is_pressed),
            InputEvent::KeyDown {
                key: Key::Enter, ..
            } => self.controls.iter().position(Button::is_focused),
            InputEvent::KeyDown {
                key: Key::Space, ..
            }
            | InputEvent::KeyUp { key: Key::Space }
                if self.controls[0].is_focused() =>
            {
                Some(0)
            }
            _ => None,
        };
        let Some(index) = index else {
            return Vec::new();
        };
        let button = &mut self.controls[index];
        let mut effects = button.handle_event(event);
        if effects.contains(&Effect::Activated(button.id())) {
            if index == 0 {
                self.collapsed = !self.collapsed;
            } else {
                self.current = index - 1;
                effects.extend(self.set_focused(None));
                effects.push(Effect::SetFocus(self.heading));
            }
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &SidebarPreview,
    [nav, panel, body]: [NodeId; 3],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(424.0);
    let row = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let item_gap = gap * 0.5;
    let height = 2.0 * pad
        + row * preview.controls.len() as f64
        + item_gap * (preview.controls.len() - 1) as f64;
    let nav_width = if preview.collapsed {
        f64::from(SIDEBAR_COLLAPSED_WIDTH)
    } else {
        (width * 0.45).min(160.0)
    };
    let nav_bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width: nav_width,
        height,
    };
    tree.add_overlay(
        sidebar_container_part_with_width(
            nav,
            nav_width as f32,
            height as f32,
            preview.collapsed,
            "Workspace",
            tokens,
        )
        .z_index(1),
        nav_bounds,
    );
    let mut item = Rect {
        x: nav_bounds.x + pad,
        y: nav_bounds.y + pad,
        width: (nav_width - 2.0 * pad).max(0.0),
        height: row,
    };
    tree.add_overlay_child(
        nav,
        sidebar_toggle_button_part(&preview.controls[0], nav, preview.collapsed, tokens),
        Rect {
            width: row.min(item.width),
            ..item
        },
    );
    for (index, (button, (title, _))) in preview.controls[1..].iter().zip(PAGES).enumerate() {
        item.y += row + item_gap;
        tree.add_overlay_child(
            nav,
            sidebar_link_part(
                button,
                title,
                None,
                index == preview.current,
                preview.collapsed,
                tokens,
            ),
            item,
        );
    }
    let page = Rect {
        x: nav_bounds.x + nav_width + gap,
        width: (width - nav_width - gap).max(0.0),
        ..nav_bounds
    };
    tree.add_overlay(
        card_part(panel, Default::default(), tokens)
            .z_index(1)
            .semantics(
                SemanticsNode::new(panel, Role::Region, "").with_labelled_by([preview.heading]),
            ),
        page,
    );
    let (title, detail) = PAGES[preview.current];
    let heading = Rect {
        x: page.x + pad,
        y: page.y + pad,
        width: (page.width - 2.0 * pad).max(0.0),
        height: line,
    };
    tree.add_overlay_child(
        panel,
        PartSpec::new(preview.heading)
            .text(title)
            .semantics(
                SemanticsNode::new(preview.heading, Role::Heading, title)
                    .with_level(2)
                    .with_focusable(true),
            )
            .style(
                Style::new()
                    .base(
                        BoxStyle::new()
                            .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg))
                            .text_align(TextAlign::Left),
                    )
                    .when(
                        PartStateFlags::FOCUS_VISIBLE,
                        BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
                    ),
            ),
        heading,
    );
    let text = tokens
        .control_text(tokens.fg_muted)
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay_child(
        panel,
        PartSpec::new(body)
            .semantics(SemanticsNode::new(body, Role::Label, detail))
            .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, detail, text)),
        Rect {
            y: heading.y + heading.height + gap,
            ..heading
        },
    );
}
