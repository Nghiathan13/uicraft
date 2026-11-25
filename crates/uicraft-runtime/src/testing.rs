//! Headless `TestHarness`: Chạy và kiểm thử bất kỳ [`App`] nào mà **KHÔNG CẦN MỞ CỬA SỔ OS**.
//! Dùng đồng hồ ảo (`now_ms`) nên kiểm thử được cả `Typeahead` 500ms, `PointerCapture`,
//! `FocusTrap`, `PopupPlacement` auto-flip, OS Clipboard, FileDrop, `EventProxy` wakeup và `SemanticsTree`!

use std::sync::Arc;
use std::sync::atomic::Ordering;

use uicraft_behaviors::{
    InputEvent, Key, Modifiers, NodeId, Point, PointerButton, SemanticAction, SemanticsTree, Size,
    Timestamp, UserPreferences,
};

use crate::{App, EventProxy, RuntimeCx, TestWakeupQueue};

pub struct TestHarness<A: App> {
    app: A,
    cx: RuntimeCx,
    cursor: Point,
    wakeup_queue: Arc<TestWakeupQueue>,
}

impl<A: App> TestHarness<A> {
    pub fn new(mut app: A, viewport: Size) -> Self {
        let wakeup_queue = Arc::new(TestWakeupQueue::default());
        let mut cx = RuntimeCx::new(viewport);
        cx.event_proxy = Some(EventProxy::for_testing(wakeup_queue.clone()));
        app.on_init(&mut cx);
        app.layout(viewport);
        Self {
            app,
            cx,
            cursor: Point::default(),
            wakeup_queue,
        }
    }

    pub fn app(&self) -> &A {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }

    pub fn cx(&self) -> &RuntimeCx {
        &self.cx
    }

    pub fn cx_mut(&mut self) -> &mut RuntimeCx {
        &mut self.cx
    }

    pub fn event_proxy(&self) -> EventProxy {
        EventProxy::for_testing(self.wakeup_queue.clone())
    }

    pub fn is_pointer_captured(&self) -> bool {
        self.cx.is_pointer_captured()
    }

    pub fn hovered(&self) -> Option<NodeId> {
        self.cx.hovered()
    }

    pub fn semantics(&self) -> Option<SemanticsTree> {
        self.app.semantics()
    }

    pub fn clipboard_text(&self) -> Option<&str> {
        self.cx.clipboard_text()
    }

    pub fn set_clipboard(&mut self, text: impl Into<String>) {
        self.cx.set_clipboard_text(text);
    }

    /// Dán nội dung hiện có trong clipboard (mô phỏng `Ctrl+V` / `Cmd+V`).
    pub fn trigger_paste(&mut self) {
        if let Some(text) = self.cx.clipboard_text().map(str::to_string) {
            self.paste(text);
        }
    }

    pub fn resize(&mut self, viewport: Size) {
        self.cx.viewport = viewport;
        self.app.layout(viewport);
        self.dispatch(InputEvent::Resized(viewport));
    }

    pub fn move_pointer(&mut self, point: Point) {
        self.cursor = point;
        let target = self
            .cx
            .captured_pointer
            .or_else(|| self.app.hit_test(point));
        self.cx.hovered = target;
        self.dispatch(InputEvent::PointerMoved {
            position: point,
            target,
        });
    }

    pub fn pointer_down(&mut self, point: Point) {
        self.move_pointer(point);
        let target = self
            .cx
            .captured_pointer
            .or_else(|| self.app.hit_test(point));
        self.dispatch(InputEvent::PointerDown {
            position: point,
            button: PointerButton::Primary,
            target,
        });
    }

    pub fn pointer_up(&mut self, point: Point) {
        self.cursor = point;
        let target = self
            .cx
            .captured_pointer
            .or_else(|| self.app.hit_test(point));
        self.dispatch(InputEvent::PointerUp {
            position: point,
            button: PointerButton::Primary,
            target,
        });
    }

    /// Click chuột trái đầy đủ (move → down → up) tại tọa độ `point`.
    pub fn click_at(&mut self, point: Point) {
        self.pointer_down(point);
        self.pointer_up(point);
    }

    /// Click vào trung tâm hình chữ nhật của một `NodeId` tìm được trong `SemanticsTree`.
    pub fn click_node(&mut self, id: NodeId) {
        let tree = self.app.semantics().expect("App phải xuất SemanticsTree");
        let node = tree
            .find(id)
            .expect("Không tìm thấy NodeId trong SemanticsTree");
        let center = Point {
            x: node.bounds.x + node.bounds.width * 0.5,
            y: node.bounds.y + node.bounds.height * 0.5,
        };
        self.click_at(center);
    }

    pub fn press_key(&mut self, key: Key) {
        self.press_key_with(key, Modifiers::default());
    }

    pub fn press_key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.dispatch(InputEvent::KeyDown {
            key: key.clone(),
            repeat: false,
            modifiers,
        });
        self.dispatch(InputEvent::KeyUp { key });
    }

    pub fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            let s = ch.to_string();
            self.press_key(Key::Character(s));
        }
    }

    pub fn semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        self.dispatch(InputEvent::SemanticAction { target, action });
    }

    pub fn send_ime_preedit(&mut self, text: impl Into<String>) {
        self.dispatch(InputEvent::ImePreedit { text: text.into() });
    }

    pub fn send_ime_commit(&mut self, text: impl Into<String>) {
        self.dispatch(InputEvent::ImeCommit(text.into()));
    }

    pub fn paste(&mut self, text: impl Into<String>) {
        self.dispatch(InputEvent::ClipboardPaste(text.into()));
    }

    pub fn hover_file(&mut self, path: impl Into<String>) {
        self.dispatch(InputEvent::FileHovered(path.into()));
    }

    pub fn cancel_file_hover(&mut self) {
        self.dispatch(InputEvent::FileHoverCancelled);
    }

    pub fn drop_file(&mut self, path: impl Into<String>) {
        self.dispatch(InputEvent::FileDropped(path.into()));
    }

    pub fn wake(&mut self, tag: u64) {
        self.dispatch(InputEvent::UserWakeup(tag));
    }

    pub fn set_preferences(&mut self, prefs: UserPreferences) {
        self.cx.preferences = prefs;
        self.dispatch(InputEvent::PreferencesChanged(prefs));
    }

    /// Xả toàn bộ tín hiệu [`EventProxy::wake`] và `request_redraw` được gửi từ background thread.
    /// Trả về số lượng `UserWakeup` đã được xử lý.
    pub fn drain_wakeups(&mut self) -> usize {
        let tags: Vec<u64> = {
            let mut guard = self.wakeup_queue.wakeups.lock().expect("wakeup mutex");
            std::mem::take(&mut *guard)
        };
        let count = tags.len();
        for tag in tags {
            self.dispatch(InputEvent::UserWakeup(tag));
        }
        if self
            .wakeup_queue
            .redraw_requested
            .swap(false, Ordering::AcqRel)
        {
            self.app.layout(self.cx.viewport);
        }
        count
    }

    /// Tua đồng hồ ảo thêm `delta_ms` mili-giây và tự động bắn tất cả Timer đã tới hạn!
    pub fn advance_time(&mut self, delta_ms: u64) {
        let target_ms = self.cx.now.0.saturating_add(delta_ms);

        loop {
            let next_due = self
                .cx
                .timers
                .iter()
                .filter(|&(_, &deadline)| deadline <= target_ms)
                .min_by_key(|&(_, &deadline)| deadline)
                .map(|(&id, &deadline)| (id, deadline));

            let Some((id, deadline)) = next_due else {
                break;
            };

            self.cx.timers.remove(&id);
            self.cx.now = Timestamp(deadline);
            self.dispatch(InputEvent::TimerFired(id));
        }

        self.cx.now = Timestamp(target_ms);
    }

    fn dispatch(&mut self, event: InputEvent) {
        self.app.on_event(event, &mut self.cx);
        if self.cx.needs_redraw {
            self.cx.needs_redraw = false;
            self.app.layout(self.cx.viewport);
        }
    }
}
