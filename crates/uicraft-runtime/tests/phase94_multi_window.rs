//! Phase 9.4: Kiểm thử Multi-Window Desktop Engine trên `TestHarness` headless.

use uicraft_behaviors::{
    InputEvent, Key, NodeId, Point, Rect, Role, SemanticsNode, SemanticsTree, Size,
};
use uicraft_runtime::{App, Color, PaintCx, RuntimeCx, TestHarness, WindowConfig, WindowId};

const INSPECTOR_WIN: WindowId = WindowId(1);
const OPEN_BTN: NodeId = NodeId(10);
const INSPECTOR_CLOSE_BTN: NodeId = NodeId(20);
const INSPECTOR_PING_BTN: NodeId = NodeId(21);

struct MultiWindowStudioApp {
    primary_clicks: u32,
    inspector_pings: u32,
    inspector_keys: Vec<String>,
    closed_windows: Vec<WindowId>,
    primary_viewport: Size,
    inspector_viewport: Size,
}

impl MultiWindowStudioApp {
    fn new() -> Self {
        Self {
            primary_clicks: 0,
            inspector_pings: 0,
            inspector_keys: Vec::new(),
            closed_windows: Vec::new(),
            primary_viewport: Size {
                width: 800.0,
                height: 600.0,
            },
            inspector_viewport: Size {
                width: 320.0,
                height: 480.0,
            },
        }
    }

    fn open_btn_rect() -> Rect {
        Rect {
            x: 20.0,
            y: 20.0,
            width: 160.0,
            height: 40.0,
        }
    }

    fn inspector_ping_rect() -> Rect {
        Rect {
            x: 20.0,
            y: 20.0,
            width: 120.0,
            height: 40.0,
        }
    }

    fn inspector_close_rect() -> Rect {
        Rect {
            x: 20.0,
            y: 80.0,
            width: 120.0,
            height: 40.0,
        }
    }
}

impl App for MultiWindowStudioApp {
    fn layout(&mut self, viewport: Size) {
        self.primary_viewport = viewport;
    }

    fn layout_window(&mut self, window_id: WindowId, viewport: Size) {
        if window_id.is_primary() {
            self.primary_viewport = viewport;
        } else if window_id == INSPECTOR_WIN {
            self.inspector_viewport = viewport;
        }
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        Self::open_btn_rect().contains(point).then_some(OPEN_BTN)
    }

    fn hit_test_window(&self, window_id: WindowId, point: Point) -> Option<NodeId> {
        if window_id.is_primary() {
            self.hit_test(point)
        } else if window_id == INSPECTOR_WIN {
            if Self::inspector_ping_rect().contains(point) {
                Some(INSPECTOR_PING_BTN)
            } else if Self::inspector_close_rect().contains(point) {
                Some(INSPECTOR_CLOSE_BTN)
            } else {
                None
            }
        } else {
            None
        }
    }

    fn on_event(&mut self, _event: InputEvent, _cx: &mut RuntimeCx) {}

    fn on_window_event(&mut self, window_id: WindowId, event: InputEvent, cx: &mut RuntimeCx) {
        assert_eq!(cx.window_id(), window_id);
        match (window_id, event) {
            (
                WindowId::PRIMARY,
                InputEvent::PointerUp {
                    target: Some(OPEN_BTN),
                    ..
                },
            ) => {
                self.primary_clicks += 1;
                cx.open_window(INSPECTOR_WIN, WindowConfig::new("Inspector", 320.0, 480.0));
            }
            (
                INSPECTOR_WIN,
                InputEvent::PointerUp {
                    target: Some(INSPECTOR_PING_BTN),
                    ..
                },
            ) => {
                self.inspector_pings += 1;
                cx.request_redraw();
            }
            (
                INSPECTOR_WIN,
                InputEvent::PointerUp {
                    target: Some(INSPECTOR_CLOSE_BTN),
                    ..
                },
            ) => {
                cx.close_window(INSPECTOR_WIN);
            }
            (
                INSPECTOR_WIN,
                InputEvent::KeyDown {
                    key: Key::Character(ch),
                    ..
                },
            ) => {
                self.inspector_keys.push(ch);
            }
            _ => {}
        }
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        cx.fill_rounded_rect(Self::open_btn_rect(), 8.0, Color::from_rgb8(37, 99, 235));
    }

    fn paint_window(&mut self, window_id: WindowId, cx: &mut PaintCx) {
        if window_id.is_primary() {
            self.paint(cx);
        } else if window_id == INSPECTOR_WIN {
            cx.fill_rounded_rect(
                Self::inspector_ping_rect(),
                6.0,
                Color::from_rgb8(16, 185, 129),
            );
            cx.fill_rounded_rect(
                Self::inspector_close_rect(),
                6.0,
                Color::from_rgb8(239, 68, 68),
            );
        }
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(
            SemanticsNode::new(OPEN_BTN, Role::Button, "Open Inspector")
                .with_bounds(Self::open_btn_rect()),
        );
        Some(tree)
    }

    fn semantics_window(&self, window_id: WindowId) -> Option<SemanticsTree> {
        if window_id.is_primary() {
            self.semantics()
        } else if window_id == INSPECTOR_WIN {
            let mut tree = SemanticsTree::new(NodeId(100));
            tree.push(
                SemanticsNode::new(INSPECTOR_PING_BTN, Role::Button, "Ping Inspector")
                    .with_bounds(Self::inspector_ping_rect()),
            );
            tree.push(
                SemanticsNode::new(INSPECTOR_CLOSE_BTN, Role::Button, "Close Inspector")
                    .with_bounds(Self::inspector_close_rect()),
            );
            Some(tree)
        } else {
            None
        }
    }

    fn on_window_closed(&mut self, window_id: WindowId) {
        self.closed_windows.push(window_id);
    }
}

#[test]
fn multi_window_open_interact_paint_and_close_secondary() {
    let mut harness = TestHarness::new(
        MultiWindowStudioApp::new(),
        Size {
            width: 800.0,
            height: 600.0,
        },
    );

    assert_eq!(harness.window_ids(), vec![WindowId::PRIMARY]);
    assert_eq!(harness.focused_window(), Some(WindowId::PRIMARY));
    assert!(!harness.has_window(INSPECTOR_WIN));

    // Click nút trên cửa sổ chính để mở cửa sổ Inspector phụ.
    harness.click_node(OPEN_BTN);
    assert_eq!(harness.app().primary_clicks, 1);
    assert_eq!(harness.window_ids(), vec![WindowId::PRIMARY, INSPECTOR_WIN]);
    assert_eq!(harness.focused_window(), Some(INSPECTOR_WIN));
    assert_eq!(
        harness.window_info(INSPECTOR_WIN).unwrap().title,
        "Inspector"
    );

    // Paint độc lập cho từng cửa sổ: Primary có 1 lệnh, Inspector có 2 lệnh.
    let primary_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    let inspector_scene = harness.paint_window_scene(INSPECTOR_WIN).unwrap();
    assert_eq!(primary_scene.commands().len(), 1);
    assert_eq!(inspector_scene.commands().len(), 2);

    // Resize độc lập cửa sổ Inspector mà không ảnh hưởng Primary.
    harness.resize_window(
        INSPECTOR_WIN,
        Size {
            width: 420.0,
            height: 500.0,
        },
    );
    assert_eq!(harness.app().primary_viewport.width, 800.0);
    assert_eq!(harness.app().inspector_viewport.width, 420.0);

    // Tương tác chuột & phím trực tiếp trên cửa sổ Inspector.
    harness.click_node_in(INSPECTOR_WIN, INSPECTOR_PING_BTN);
    harness.type_text_in(INSPECTOR_WIN, "ok");
    assert_eq!(harness.app().inspector_pings, 1);
    assert_eq!(harness.app().inspector_keys, vec!["o", "k"]);

    // Chuyển focus về lại cửa sổ chính.
    harness.focus_window(WindowId::PRIMARY);
    assert_eq!(harness.focused_window(), Some(WindowId::PRIMARY));
    assert!(
        harness
            .window_cx(WindowId::PRIMARY)
            .unwrap()
            .is_window_focused()
    );
    assert!(
        !harness
            .window_cx(INSPECTOR_WIN)
            .unwrap()
            .is_window_focused()
    );

    // Bấm nút Close trên cửa sổ Inspector — chỉ đóng cửa sổ phụ, Primary vẫn sống nguyên!
    harness.click_node_in(INSPECTOR_WIN, INSPECTOR_CLOSE_BTN);
    assert!(!harness.has_window(INSPECTOR_WIN));
    assert!(harness.has_window(WindowId::PRIMARY));
    assert_eq!(harness.window_ids(), vec![WindowId::PRIMARY]);
    assert_eq!(harness.app().closed_windows, vec![INSPECTOR_WIN]);
    assert!(harness.paint_window_scene(INSPECTOR_WIN).is_none());
}
