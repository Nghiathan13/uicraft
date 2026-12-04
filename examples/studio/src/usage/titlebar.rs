use uicraft::{behaviors::DragBehavior, prelude::*};
use uicraft_components::{
    button::button_part,
    titlebar::{
        TitlebarWindowAction, titlebar_drag_part, titlebar_drag_requested, titlebar_height,
        titlebar_window_control_part,
    },
    tokens::GeistTokens,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewMode {
    Windowed,
    Maximized,
    Minimized,
    Closed,
}

pub struct TitlebarPreview {
    drag_id: NodeId,
    controls: [Button; 3],
    recover: Button,
    mode: PreviewMode,
    drag: DragBehavior,
    origin: Point,
    offset: Point,
    travel: Point,
}

impl TitlebarPreview {
    pub fn new(drag_id: NodeId, controls: [NodeId; 3], recover: NodeId) -> Self {
        Self {
            drag_id,
            controls: controls.map(Button::new),
            recover: Button::new(recover),
            mode: PreviewMode::Windowed,
            drag: DragBehavior::new(),
            origin: Point::default(),
            offset: Point::default(),
            travel: Point::default(),
        }
    }

    fn is_visible(&self) -> bool {
        matches!(self.mode, PreviewMode::Windowed | PreviewMode::Maximized)
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.visible_controls().iter().map(Button::id)
    }

    fn visible_controls(&self) -> &[Button] {
        if self.is_visible() {
            &self.controls
        } else {
            std::slice::from_ref(&self.recover)
        }
    }

    fn visible_controls_mut(&mut self) -> &mut [Button] {
        if self.is_visible() {
            &mut self.controls
        } else {
            std::slice::from_mut(&mut self.recover)
        }
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let target = target.filter(|&id| self.tab_order().any(|control| control == id));
        let mut effects = Vec::new();
        for button in self.controls.iter_mut().chain([&mut self.recover]) {
            if Some(button.id()) != target {
                effects.extend(button.set_focused(false));
            }
        }
        if let Some(button) = self
            .visible_controls_mut()
            .iter_mut()
            .find(|button| Some(button.id()) == target)
        {
            effects.extend(button.set_focused(true));
        }
        effects
    }

    pub fn cancel_drag(&mut self) -> Vec<Effect> {
        if self.drag.is_dragging() {
            self.offset = self.origin;
        }
        self.drag.cancel()
    }

    fn actions(&self) -> [TitlebarWindowAction; 3] {
        use TitlebarWindowAction::*;
        [
            Minimize,
            if self.mode == PreviewMode::Maximized {
                Restore
            } else {
                Maximize
            },
            Close,
        ]
    }

    fn activate(&mut self, index: usize) -> Vec<Effect> {
        if !self.is_visible() {
            self.mode = PreviewMode::Windowed;
            return self.set_focused(Some(self.controls[1].id()));
        }
        let (mode, recover) = match self.actions()[index] {
            TitlebarWindowAction::Minimize => (PreviewMode::Minimized, true),
            TitlebarWindowAction::Maximize => (PreviewMode::Maximized, false),
            TitlebarWindowAction::Restore => (PreviewMode::Windowed, false),
            TitlebarWindowAction::Close => (PreviewMode::Closed, true),
        };
        self.mode = mode;
        let mut effects = self.cancel_drag();
        if recover {
            effects.extend(self.set_focused(Some(self.recover.id())));
        }
        effects
    }

    fn move_drag(&mut self, position: Point) -> bool {
        let Some(delta) = self.drag.pointer_move(position) else {
            return false;
        };
        let offset = Point {
            x: (self.origin.x + delta.current.x - delta.start.x)
                .clamp(-self.travel.x, self.travel.x),
            y: (self.origin.y + delta.current.y - delta.start.y)
                .clamp(-self.travel.y, self.travel.y),
        };
        let changed = self.offset != offset;
        self.offset = offset;
        changed
    }

    // Native windows can route the same drag predicate to cx.drag_window() and
    // each activated control to TitlebarWindowAction::apply(cx).
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                button, position, ..
            } if self.mode == PreviewMode::Windowed
                && titlebar_drag_requested(self.drag_id, event) =>
            {
                self.origin = self.offset;
                return self.drag.pointer_down(*button, self.drag_id, *position);
            }
            InputEvent::PointerMoved { position, .. } if self.drag.is_dragging() => {
                if self.move_drag(*position) {
                    return vec![Effect::RequestRedraw];
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                position,
                ..
            } if self.drag.is_dragging() => {
                self.move_drag(*position);
                return self.drag.pointer_up(PointerButton::Primary);
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            }
            | InputEvent::WindowFocused(false)
                if self.drag.is_dragging() =>
            {
                return self.cancel_drag();
            }
            _ => {}
        }

        let visible = self.visible_controls_mut();
        let index = match event {
            InputEvent::PointerDown {
                target: Some(id),
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::SemanticAction { target: id, .. } => {
                visible.iter().position(|button| button.id() == *id)
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::WindowFocused(false) => visible.iter().position(Button::is_pressed),
            InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } => {
                visible.iter().position(Button::is_focused)
            }
            _ => None,
        };
        let Some(index) = index else {
            return Vec::new();
        };
        let button = &mut visible[index];
        let mut effects = button.handle_event(event);
        if effects.contains(&Effect::Activated(button.id())) {
            effects.extend(self.activate(index));
        }
        effects
    }
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    preview: &mut TitlebarPreview,
    [frame_id, status_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = (area.width * 0.8).min(288.0);
    let height = area.height.min(112.0);
    preview.travel = Point {
        x: (area.width - width) * 0.5,
        y: (area.height - height) * 0.5,
    };
    preview.offset = Point {
        x: preview.offset.x.clamp(-preview.travel.x, preview.travel.x),
        y: preview.offset.y.clamp(-preview.travel.y, preview.travel.y),
    };
    let frame = if preview.mode == PreviewMode::Maximized {
        area
    } else {
        Rect {
            x: area.x + preview.travel.x + preview.offset.x,
            y: area.y + preview.travel.y + preview.offset.y,
            width,
            height,
        }
    };
    let control = f64::from(tokens.ctrl_height);
    let header = f64::from(titlebar_height(tokens));
    let gap = f64::from(tokens.gap) * 0.5;
    let line = f64::from(tokens.line_height);

    if preview.is_visible() {
        let surface = Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(tokens.radius_card),
        );
        tree.add_overlay(PartSpec::new(frame_id).z_index(1).style(surface), frame);
        let drag = Rect {
            x: frame.x + gap,
            y: frame.y + gap,
            width: (frame.width - control * 3.0 - gap * 5.0).max(0.0),
            height: header,
        };
        let draggable = preview.mode == PreviewMode::Windowed;
        tree.add_overlay(
            titlebar_drag_part(
                preview.drag_id,
                "Sample window",
                drag.width as f32,
                false,
                tokens,
            )
            .z_index(2)
            .interactive(draggable)
            .cursor(if draggable {
                CursorIcon::Grab
            } else {
                CursorIcon::Default
            }),
            drag,
        );
        for (index, (button, action)) in preview.controls.iter().zip(preview.actions()).enumerate()
        {
            tree.add_overlay(
                titlebar_window_control_part(button, action, tokens).z_index(2),
                Rect {
                    x: drag.x + drag.width + gap + index as f64 * (control + gap),
                    y: drag.y + (header - control) * 0.5,
                    width: control,
                    height: control,
                },
            );
        }
    } else {
        let label = if preview.mode == PreviewMode::Closed {
            "Reopen preview"
        } else {
            "Restore preview"
        };
        let width = frame.width.min(140.0);
        tree.add_overlay(
            button_part(
                &preview.recover,
                label,
                tokens.control_layout(width as f32),
                tokens,
            )
            .z_index(2),
            Rect {
                x: frame.x + (frame.width - width) * 0.5,
                y: frame.y + line + f64::from(tokens.gap),
                width,
                height: control,
            },
        );
    }
    let status = match preview.mode {
        PreviewMode::Windowed => "Windowed",
        PreviewMode::Maximized => "Maximized",
        PreviewMode::Minimized => "Preview minimized",
        PreviewMode::Closed => "Preview closed",
    };
    let style = tokens.control_text(tokens.fg_muted);
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(2)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| cx.draw_text_centered_cow(rect, status, style)),
        Rect {
            y: if preview.is_visible() {
                frame.y + (header + gap + frame.height - line) * 0.5
            } else {
                frame.y
            },
            height: line,
            ..frame
        },
    );
}
