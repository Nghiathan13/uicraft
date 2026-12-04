use uicraft::prelude::*;
use uicraft_components::{
    button::button_part,
    card::card_part,
    empty_state::{EmptyStateContent, mount_empty_state},
    tokens::GeistTokens,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectState {
    Empty,
    Added,
    Removed,
}

pub struct EmptyStatePreview {
    pub action: Button,
    state: ProjectState,
}

impl EmptyStatePreview {
    pub fn new(action: NodeId) -> Self {
        Self {
            action: Button::new(action),
            state: ProjectState::Empty,
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let effects = self.action.handle_event(event);
        if effects.contains(&Effect::Activated(self.action.id())) {
            self.state = if self.state == ProjectState::Added {
                ProjectState::Removed
            } else {
                ProjectState::Added
            };
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &EmptyStatePreview,
    [panel, heading, content, status]: [NodeId; 4],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(312.0);
    let line = f64::from(tokens.line_height);
    let pad = f64::from(tokens.pad_x);
    let pad_y = f64::from(tokens.pad_y);
    let gap = f64::from(tokens.gap);
    let ctrl = f64::from(tokens.ctrl_height);
    let height = 3.0 * line + 4.0 + gap * 0.5 + 2.0 * pad_y;
    let total = height + ctrl + line + 2.0 * gap;
    let frame = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - total) * 0.5).max(0.0),
        width,
        height,
    };
    let has_project = preview.state == ProjectState::Added;
    if has_project {
        tree.add_overlay(
            card_part(panel, Default::default(), tokens)
                .z_index(1)
                .semantics(SemanticsNode::new(panel, Role::Region, "").with_labelled_by([heading])),
            frame,
        );
        let title = Rect {
            x: frame.x + pad,
            y: frame.y + pad_y,
            width: (frame.width - 2.0 * pad).max(0.0),
            height: line,
        };
        let heading_style = tokens.control_text(tokens.fg).weight(600);
        tree.add_overlay_child(
            panel,
            PartSpec::new(heading)
                .semantics(SemanticsNode::new(heading, Role::Heading, "Projects").with_level(2))
                .render_slot(move |cx, rect, _| {
                    cx.draw_text_left_cow(rect, "Projects", heading_style)
                }),
            title,
        );
        let style = tokens.control_text(tokens.fg_muted);
        tree.add_overlay_child(
            panel,
            PartSpec::new(content)
                .semantics(SemanticsNode::new(content, Role::Label, "Sample project"))
                .render_slot(move |cx, rect, _| {
                    cx.draw_text_left_cow(rect, "Sample project", style)
                }),
            Rect {
                y: title.y + line + gap,
                ..title
            },
        );
    } else {
        mount_empty_state(
            tree,
            [panel, heading, content],
            EmptyStateContent {
                title: "No projects yet",
                description: "Projects group your models and settings.",
                heading_level: 2,
                icon_svg: None,
            },
            frame,
            tokens,
        );
    }

    let button_width = width.min(166.0);
    let mut button = button_part(
        &preview.action,
        if has_project {
            "Remove sample project"
        } else {
            "Add sample project"
        },
        tokens.control_layout(button_width as f32),
        tokens,
    );
    if let Some(node) = &mut button.semantics {
        node.controls.push(panel);
    }
    let button_bounds = Rect {
        x: frame.x + (width - button_width) * 0.5,
        y: frame.y + height + gap,
        width: button_width,
        height: ctrl,
    };
    tree.add_overlay(button.z_index(1), button_bounds);

    let message = match preview.state {
        ProjectState::Empty => "",
        ProjectState::Added => "Sample project added.",
        ProjectState::Removed => "Sample project removed.",
    };
    let style = tokens.control_text(tokens.fg_muted);
    tree.add_overlay(
        PartSpec::new(status)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status, Role::Status, message)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                if !message.is_empty() {
                    cx.draw_text_centered_cow(rect, message, style);
                }
            }),
        Rect {
            y: button_bounds.y + ctrl + gap,
            height: line,
            ..frame
        },
    );
}
