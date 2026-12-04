use uicraft::prelude::*;
use uicraft_components::titlebar::{TitlebarWindowAction, titlebar_drag_requested};

struct WindowApp;

impl App for WindowApp {
    fn layout(&mut self, _viewport: Size) {}

    fn hit_test(&self, _point: Point) -> Option<NodeId> {
        None
    }

    fn on_event(&mut self, _event: InputEvent, _cx: &mut RuntimeCx) {}

    fn paint(&mut self, _cx: &mut PaintCx<'_>) {}
}

#[test]
fn native_titlebar_starts_drag_only_on_its_surface_and_queues_window_actions() {
    let drag = NodeId(1);
    let controls = NodeId(2);
    let down = |button, target| InputEvent::PointerDown {
        position: Point::default(),
        button,
        target: Some(target),
    };
    assert!(titlebar_drag_requested(
        drag,
        &down(PointerButton::Primary, drag)
    ));
    assert!(!titlebar_drag_requested(
        drag,
        &down(PointerButton::Primary, controls)
    ));
    assert!(!titlebar_drag_requested(
        drag,
        &down(PointerButton::Secondary, drag)
    ));
    assert!(!titlebar_drag_requested(
        drag,
        &InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(drag),
        },
    ));

    let mut harness = TestHarness::new(
        WindowApp,
        Size {
            width: 400.0,
            height: 260.0,
        },
    );
    let cx = harness.cx_mut();
    if titlebar_drag_requested(drag, &down(PointerButton::Primary, drag)) {
        cx.drag_window();
    }
    TitlebarWindowAction::Maximize.apply(cx);
    assert!(cx.is_maximized());
    TitlebarWindowAction::Restore.apply(cx);
    assert!(!cx.is_maximized());
    TitlebarWindowAction::Minimize.apply(cx);
    assert!(cx.is_minimized());
    TitlebarWindowAction::Close.apply(cx);
    assert!(cx.is_close_requested());
    assert!(matches!(
        cx.take_window_commands().as_slice(),
        [
            WindowCommand::DragWindow,
            WindowCommand::SetMaximized(true),
            WindowCommand::SetMaximized(false),
            WindowCommand::SetMinimized(true),
            WindowCommand::Close,
        ]
    ));
}
