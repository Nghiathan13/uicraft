//! Minimal UICraft window example.
//! Run: `cargo run -p uicraft --example hello`

use uicraft::prelude::*;

struct HelloApp {
    tree: UnstyledTree,
    hovered: Option<NodeId>,
    viewport: Size,
}

impl App for HelloApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PointerMoved { target, .. } = event {
            self.hovered = target;
        }
        let effects = self.tree.on_input_event(&event);
        cx.apply_effects(&effects);
    }

    fn layout(&mut self, viewport: Size) {
        self.viewport = viewport;
        let root = taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            padding: taffy::Rect::length(32.0),
            size: taffy::Size {
                width: taffy::Dimension::length(viewport.width as f32),
                height: taffy::Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root, None);
        self.tree.add_part(
            None,
            PartSpec::new(NodeId(1))
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(240.0),
                        height: taffy::Dimension::length(52.0),
                    },
                    ..Default::default()
                })
                .text("Hello, UICraft!")
                .style(
                    Style::new().base(
                        BoxStyle::new()
                            .bg(Color::from_rgb8(24, 24, 27))
                            .border(1.0, Color::from_rgb8(63, 63, 70))
                            .radius(10.0)
                            .text(20.0, true, (250, 250, 250)),
                    ),
                ),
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
}

fn main() {
    uicraft::run(
        WindowConfig::new("UICraft — Hello", 560.0, 360.0),
        HelloApp {
            tree: UnstyledTree::new(NodeId(0), "UICraft Hello"),
            hovered: None,
            viewport: Size {
                width: 560.0,
                height: 360.0,
            },
        },
    );
}
