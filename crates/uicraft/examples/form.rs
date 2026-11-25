//! Accessible form with `TextInput`, `Switch`, `Button`, `FocusVisible`, and WAI-ARIA 1.2 audit.
//! Run: `cargo run -p uicraft --example form`

use uicraft::prelude::*;

const ID_TITLE: NodeId = NodeId(100);
const ID_NAME: NodeId = NodeId(101);
const ID_TERMS: NodeId = NodeId(102);
const ID_SUBMIT: NodeId = NodeId(103);
const ID_STATUS: NodeId = NodeId(104);

struct FormApp {
    tree: UnstyledTree,
    name: TextInput,
    terms: Switch,
    submit: Button,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    viewport: Size,
    status: String,
}

impl FormApp {
    fn new() -> Self {
        Self {
            tree: UnstyledTree::new(NodeId(0), "UICraft Form"),
            name: TextInput::single_line(ID_NAME, "", PlatformProfile::WindowsLinux)
                .with_blink_timer(TimerId(1), 530),
            terms: Switch::new(ID_TERMS, true),
            submit: Button::new(ID_SUBMIT),
            focused: Some(ID_NAME),
            hovered: None,
            viewport: Size {
                width: 560.0,
                height: 420.0,
            },
            status: "Enter your name and press Submit.".into(),
        }
    }

    fn set_focus(&mut self, next: Option<NodeId>) {
        self.focused = next;
        let _ = self.name.set_focused(next == Some(ID_NAME));
    }
}

impl App for FormApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PointerMoved { target, .. } = event {
            self.hovered = target;
        }
        let vis = self.tree.on_input_event(&event);
        let mut eff = self.name.handle_event(&event, cx.now());
        eff.extend(self.terms.handle_event(&event));
        eff.extend(self.submit.handle_event(&event));

        for e in &eff {
            match *e {
                Effect::SetFocus(id) => self.set_focus(Some(id)),
                Effect::ClearFocus => self.set_focus(None),
                Effect::Activated(id) if id == ID_SUBMIT => {
                    if self.name.text().trim().is_empty() {
                        self.status = "Name is required.".into();
                    } else if !self.terms.is_on() {
                        self.status = "Please accept the terms.".into();
                    } else {
                        self.status = format!("Submitted for {}!", self.name.text().trim());
                    }
                }
                _ => {}
            }
        }
        cx.apply_effects(&vis);
        cx.apply_effects(&eff);
    }

    fn layout(&mut self, viewport: Size) {
        self.viewport = viewport;
        let root = taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            padding: taffy::Rect::length(32.0),
            gap: taffy::Size {
                width: taffy::LengthPercentage::length(12.0),
                height: taffy::LengthPercentage::length(12.0),
            },
            size: taffy::Size {
                width: taffy::Dimension::length(viewport.width as f32),
                height: taffy::Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root, self.focused);

        self.tree.add_part(
            None,
            PartSpec::new(ID_TITLE)
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(320.0),
                        height: taffy::Dimension::length(34.0),
                    },
                    ..Default::default()
                })
                .text("UICraft Form")
                .style(Style::new().base(BoxStyle::new().text(22.0, true, (250, 250, 250)))),
        );

        let field_layout = taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(340.0),
                height: taffy::Dimension::length(42.0),
            },
            ..Default::default()
        };

        let display_name = if self.name.text().is_empty() {
            "Type your name (IME supported)...".to_string()
        } else {
            self.name.text().to_string()
        };

        self.tree.add_part(
            None,
            PartSpec::new(ID_NAME)
                .layout(field_layout.clone())
                .interactive(true)
                .text_input(true)
                .text(display_name)
                .semantics(self.name.semantics_node("Full Name", Rect::default()))
                .style(
                    Style::new()
                        .base(
                            BoxStyle::new()
                                .bg(Color::from_rgb8(24, 24, 27))
                                .border(1.0, Color::from_rgb8(63, 63, 70))
                                .radius(8.0)
                                .text(14.0, false, (244, 244, 245)),
                        )
                        .when(
                            PartStateFlags::FOCUSED,
                            BoxStyle::new().focus_ring(2.0, 2.0, Color::from_rgb8(250, 250, 250)),
                        ),
                ),
        );

        let terms_label = if self.terms.is_on() {
            "[x] Accept terms of service"
        } else {
            "[ ] Accept terms of service"
        };
        self.tree.add_part(
            None,
            PartSpec::new(ID_TERMS)
                .layout(field_layout.clone())
                .interactive(true)
                .state(PartState::new().with_flag(PartStateFlags::CHECKED, self.terms.is_on()))
                .text(terms_label)
                .semantics(self.terms.semantics_node("Accept terms", Rect::default()))
                .style(
                    Style::new()
                        .base(
                            BoxStyle::new()
                                .bg(Color::from_rgb8(24, 24, 27))
                                .border(1.0, Color::from_rgb8(63, 63, 70))
                                .radius(8.0)
                                .text(14.0, false, (212, 212, 216)),
                        )
                        .when(
                            PartStateFlags::CHECKED,
                            BoxStyle::new().border(1.0, Color::from_rgb8(34, 197, 94)),
                        ),
                ),
        );

        self.tree.add_part(
            None,
            PartSpec::new(ID_SUBMIT)
                .layout(field_layout)
                .interactive(true)
                .state(
                    PartState::new().with_flag(PartStateFlags::PRESSED, self.submit.is_pressed()),
                )
                .text("Submit")
                .semantics(self.submit.semantics_node("Submit", Rect::default()))
                .style(
                    Style::new()
                        .base(
                            BoxStyle::new()
                                .bg(Color::from_rgb8(250, 250, 250))
                                .radius(8.0)
                                .text(15.0, true, (9, 9, 11)),
                        )
                        .when(
                            PartStateFlags::HOVER,
                            BoxStyle::new().bg(Color::from_rgb8(228, 228, 231)),
                        ),
                ),
        );

        self.tree.add_part(
            None,
            PartSpec::new(ID_STATUS)
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(340.0),
                        height: taffy::Dimension::length(28.0),
                    },
                    ..Default::default()
                })
                .text(self.status.clone())
                .style(Style::new().base(BoxStyle::new().text(13.0, false, (161, 161, 170)))),
        );

        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        cx.fill_rounded_rect(
            Rect {
                x: 0.0,
                y: 0.0,
                width: self.viewport.width,
                height: self.viewport.height,
            },
            0.0,
            Color::from_rgb8(9, 9, 11),
        );
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

fn main() {
    let mut app = FormApp::new();
    let _ = app.name.set_focused(true);
    uicraft::run(
        WindowConfig::new("UICraft — Accessible Form", 560.0, 420.0),
        app,
    );
}
