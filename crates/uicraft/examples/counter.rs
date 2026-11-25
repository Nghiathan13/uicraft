//! Interactive counter using `Button`, `UnstyledTree`, `Style::when`, and Auto-Semantics.
//! Run: `cargo run -p uicraft --example counter`

use uicraft::prelude::*;

const ID_LABEL: NodeId = NodeId(10);
const ID_ROW: NodeId = NodeId(11);
const ID_DEC: NodeId = NodeId(12);
const ID_INC: NodeId = NodeId(13);

struct CounterApp {
    tree: UnstyledTree,
    dec: Button,
    inc: Button,
    count: i64,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    viewport: Size,
}

impl CounterApp {
    fn new() -> Self {
        Self {
            tree: UnstyledTree::new(NodeId(0), "UICraft Counter"),
            dec: Button::new(ID_DEC),
            inc: Button::new(ID_INC),
            count: 0,
            focused: None,
            hovered: None,
            viewport: Size {
                width: 520.0,
                height: 320.0,
            },
        }
    }

    fn button_style() -> Style {
        Style::new()
            .base(
                BoxStyle::new()
                    .bg(Color::from_rgb8(24, 24, 27))
                    .border(1.0, Color::from_rgb8(63, 63, 70))
                    .radius(8.0)
                    .text(15.0, true, (250, 250, 250)),
            )
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new().bg(Color::from_rgb8(39, 39, 42)),
            )
            .when(
                PartStateFlags::PRESSED,
                BoxStyle::new().bg(Color::from_rgb8(63, 63, 70)),
            )
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, Color::from_rgb8(250, 250, 250)),
            )
    }
}

impl App for CounterApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PointerMoved { target, .. } = event {
            self.hovered = target;
        }
        let vis = self.tree.on_input_event(&event);
        let mut eff = self.dec.handle_event(&event);
        eff.extend(self.inc.handle_event(&event));
        for e in &eff {
            match *e {
                Effect::SetFocus(id) => self.focused = Some(id),
                Effect::ClearFocus => self.focused = None,
                Effect::Activated(id) if id == ID_DEC => self.count -= 1,
                Effect::Activated(id) if id == ID_INC => self.count += 1,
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
                width: taffy::LengthPercentage::length(16.0),
                height: taffy::LengthPercentage::length(16.0),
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
            PartSpec::new(ID_LABEL)
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(260.0),
                        height: taffy::Dimension::length(40.0),
                    },
                    ..Default::default()
                })
                .text(format!("Count: {}", self.count))
                .style(Style::new().base(BoxStyle::new().text(26.0, true, (250, 250, 250)))),
        );

        self.tree.add_part(
            None,
            PartSpec::new(ID_ROW).layout(taffy::Style {
                flex_direction: taffy::FlexDirection::Row,
                gap: taffy::Size {
                    width: taffy::LengthPercentage::length(12.0),
                    height: taffy::LengthPercentage::length(12.0),
                },
                ..Default::default()
            }),
        );

        let btn_layout = taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(130.0),
                height: taffy::Dimension::length(42.0),
            },
            ..Default::default()
        };

        self.tree.add_part(
            Some(ID_ROW),
            PartSpec::new(ID_DEC)
                .layout(btn_layout.clone())
                .interactive(true)
                .state(PartState::new().with_flag(PartStateFlags::PRESSED, self.dec.is_pressed()))
                .text("− Decrement")
                .semantics(self.dec.semantics_node("Decrement", Rect::default()))
                .style(Self::button_style()),
        );
        self.tree.add_part(
            Some(ID_ROW),
            PartSpec::new(ID_INC)
                .layout(btn_layout)
                .interactive(true)
                .state(PartState::new().with_flag(PartStateFlags::PRESSED, self.inc.is_pressed()))
                .text("+ Increment")
                .semantics(self.inc.semantics_node("Increment", Rect::default()))
                .style(Self::button_style()),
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
    uicraft::run(
        WindowConfig::new("UICraft — Counter", 520.0, 320.0),
        CounterApp::new(),
    );
}
