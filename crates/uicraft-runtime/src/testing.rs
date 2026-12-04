//! Headless `TestHarness`: Chạy và kiểm thử bất kỳ [`App`] nào (cả đơn cửa sổ lẫn đa cửa sổ)
//! mà **KHÔNG CẦN MỞ CỬA SỔ OS**.
//! Dùng đồng hồ ảo (`now_ms`) nên kiểm thử được cả `Typeahead` 500ms, `PointerCapture`,
//! `FocusTrap`, `PopupPlacement` auto-flip, OS Clipboard, FileDrop, `EventProxy` wakeup,
//! Multi-Window orchestration (`open_window`/`close_window`/`focus_window`) và `SemanticsTree`!

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use uicraft_behaviors::{
    InputEvent, Key, Modifiers, NodeId, Point, PointerButton, SemanticAction, SemanticsTree, Size,
    Timestamp, UserPreferences,
};
use winit::{dpi::PhysicalPosition, event::MouseScrollDelta};

use crate::{
    App, EventProxy, PaintCx, RuntimeCx, Scene, TestWakeupQueue, TextEngine, WindowCommand,
    WindowConfig, WindowId, WindowInfo, WindowManager, pointer_wheel_event,
};

struct TestWindowState {
    cx: RuntimeCx,
    cursor: Point,
    cursor_inside: bool,
}

fn in_viewport(point: Point, viewport: Size) -> bool {
    point.x >= 0.0 && point.x < viewport.width && point.y >= 0.0 && point.y < viewport.height
}

pub struct TestHarness<A: App> {
    app: A,
    primary: TestWindowState,
    secondary: HashMap<WindowId, TestWindowState>,
    window_manager: WindowManager,
    wakeup_queue: Arc<TestWakeupQueue>,
    text_engine: TextEngine,
}

impl<A: App> TestHarness<A> {
    pub fn new(mut app: A, viewport: Size) -> Self {
        let wakeup_queue = Arc::new(TestWakeupQueue::default());
        let mut cx = RuntimeCx::new_for_window(WindowId::PRIMARY, viewport);
        cx.event_proxy = Some(EventProxy::for_testing(wakeup_queue.clone()));
        app.on_init(&mut cx);
        let mut text_engine = TextEngine::new();
        app.layout_window_with_text(WindowId::PRIMARY, viewport, 1.0, &mut text_engine);

        let mut window_manager = WindowManager::new();
        let mut primary_info = WindowInfo::new(
            WindowId::PRIMARY,
            if cx.window_title.is_empty() {
                "Primary".to_string()
            } else {
                cx.window_title.clone()
            },
            viewport,
        );
        primary_info.focused = true;
        window_manager.register(primary_info);

        let mut harness = Self {
            app,
            primary: TestWindowState {
                cx,
                cursor: Point::default(),
                cursor_inside: false,
            },
            secondary: HashMap::new(),
            window_manager,
            wakeup_queue,
            text_engine,
        };
        harness.process_multi_window_commands(WindowId::PRIMARY);
        harness
    }

    pub fn app(&self) -> &A {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }

    pub fn cx(&self) -> &RuntimeCx {
        &self.primary.cx
    }

    pub fn cx_mut(&mut self) -> &mut RuntimeCx {
        &mut self.primary.cx
    }

    /// Lấy [`RuntimeCx`] của bất kỳ cửa sổ nào đang mở theo `id`.
    pub fn window_cx(&self, id: WindowId) -> Option<&RuntimeCx> {
        if id.is_primary() {
            Some(&self.primary.cx)
        } else {
            self.secondary.get(&id).map(|w| &w.cx)
        }
    }

    /// Lấy `&mut RuntimeCx` của bất kỳ cửa sổ nào đang mở theo `id`.
    pub fn window_cx_mut(&mut self, id: WindowId) -> Option<&mut RuntimeCx> {
        if id.is_primary() {
            Some(&mut self.primary.cx)
        } else {
            self.secondary.get_mut(&id).map(|w| &mut w.cx)
        }
    }

    /// Danh sách [`WindowId`] hiện đang mở (theo thứ tự tăng dần deterministic).
    pub fn window_ids(&self) -> Vec<WindowId> {
        self.window_manager.ids()
    }

    /// Kiểm tra xem cửa sổ `id` có đang mở hay không.
    pub fn has_window(&self, id: WindowId) -> bool {
        self.window_manager.contains(id)
    }

    /// Cửa sổ đang giữ focus hiện tại.
    pub fn focused_window(&self) -> Option<WindowId> {
        self.window_manager.focused()
    }

    /// Thông tin metadata của cửa sổ đang mở.
    pub fn window_info(&self, id: WindowId) -> Option<&WindowInfo> {
        self.window_manager.get(id)
    }

    pub fn event_proxy(&self) -> EventProxy {
        EventProxy::for_testing(self.wakeup_queue.clone())
    }

    pub fn is_pointer_captured(&self) -> bool {
        self.primary.cx.is_pointer_captured()
    }

    pub fn hovered(&self) -> Option<NodeId> {
        self.primary.cx.hovered()
    }

    pub fn semantics(&self) -> Option<SemanticsTree> {
        self.app.semantics_window(WindowId::PRIMARY)
    }

    /// Xuất `SemanticsTree` riêng cho cửa sổ `id`.
    pub fn semantics_of(&self, id: WindowId) -> Option<SemanticsTree> {
        if !self.has_window(id) {
            return None;
        }
        self.app.semantics_window(id)
    }

    /// Vẽ [`Scene`] cho cửa sổ `id` (tự động gọi `layout_window` + `paint_window`).
    pub fn paint_window_scene(&mut self, id: WindowId) -> Option<Scene> {
        if !self.has_window(id) {
            return None;
        }
        let viewport = self.window_cx(id)?.viewport;
        self.layout_window(id, viewport);
        let mut scene = Scene::new();
        {
            let mut paint_cx = PaintCx::new(viewport, &mut scene);
            self.app.paint_window(id, &mut paint_cx);
        }
        Some(scene)
    }

    pub fn clipboard_text(&self) -> Option<&str> {
        self.primary.cx.clipboard_text()
    }

    pub fn set_clipboard(&mut self, text: impl Into<String>) {
        self.primary.cx.set_clipboard_text(text);
    }

    /// Dán nội dung hiện có trong clipboard (mô phỏng `Ctrl+V` / `Cmd+V`).
    pub fn trigger_paste(&mut self) {
        if let Some(text) = self.primary.cx.clipboard_text().map(str::to_string) {
            self.paste(text);
        }
    }

    pub fn resize(&mut self, viewport: Size) {
        self.resize_window(WindowId::PRIMARY, viewport);
    }

    /// Đổi kích thước cửa sổ `id` và gửi `InputEvent::Resized`.
    pub fn resize_window(&mut self, id: WindowId, viewport: Size) {
        let Some(win) = self.window_state_mut(id) else {
            return;
        };
        win.cx.viewport = viewport;
        if let Some(info) = self.window_manager.get_mut(id) {
            info.viewport = viewport;
        }
        self.layout_window(id, viewport);
        self.dispatch_to(id, InputEvent::Resized(viewport));
    }

    /// Chuyển focus sang cửa sổ `id` và gửi `WindowFocused(false)` / `WindowFocused(true)`.
    pub fn focus_window(&mut self, id: WindowId) {
        if !self.has_window(id) {
            return;
        }
        let prev = self.window_manager.focused();
        if prev == Some(id) {
            return;
        }
        self.window_manager.set_focused(id, true);
        if let Some(old_id) = prev
            && self.has_window(old_id)
        {
            if let Some(old_win) = self.window_state_mut(old_id) {
                old_win.cx.window_focused = false;
                old_win.cx.captured_pointer = None;
            }
            self.dispatch_to(old_id, InputEvent::WindowFocused(false));
        }
        if let Some(new_win) = self.window_state_mut(id) {
            new_win.cx.window_focused = true;
        }
        self.dispatch_to(id, InputEvent::WindowFocused(true));
    }

    /// Giả lập người dùng bấm nút đóng (X) trên cửa sổ `id`.
    pub fn close_window(&mut self, id: WindowId) {
        if !self.has_window(id) {
            return;
        }
        self.window_manager.remove(id);
        if id.is_primary() {
            self.primary.cx.close_requested = true;
            self.primary.cx.window_focused = false;
        } else {
            self.secondary.remove(&id);
        }
        self.app.on_window_closed(id);
    }

    pub fn move_pointer(&mut self, point: Point) {
        self.move_pointer_in(WindowId::PRIMARY, point);
    }

    pub fn move_pointer_in(&mut self, id: WindowId, point: Point) {
        let target = {
            let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id) else {
                return;
            };
            win.cursor = point;
            win.cursor_inside = in_viewport(point, win.cx.viewport);
            let target = win.cx.captured_pointer.or_else(|| {
                if win.cursor_inside {
                    self.app.hit_test_window(id, point)
                } else {
                    None
                }
            });
            win.cx.hovered = target;
            target
        };
        self.dispatch_to(
            id,
            InputEvent::PointerMoved {
                position: point,
                target,
            },
        );
    }

    /// Simulate the pointer leaving the primary window without a move event.
    pub fn leave_pointer(&mut self) {
        self.primary.cursor_inside = false;
        let cx = &mut self.primary.cx;
        let captured = cx.is_pointer_captured();
        if !captured && cx.hovered.take().is_some() {
            cx.request_redraw();
        }
        self.app.on_window_pointer_left(WindowId::PRIMARY, cx);
        if captured && !cx.is_pointer_captured() {
            cx.hovered = None;
            cx.request_redraw();
        }
        let needs_layout = std::mem::take(&mut cx.needs_redraw).then_some(cx.viewport);
        self.process_multi_window_commands(WindowId::PRIMARY);
        if let Some(viewport) = needs_layout {
            self.layout_window(WindowId::PRIMARY, viewport);
        }
    }

    /// Scroll discrete wheel steps at the current pointer position.
    pub fn wheel_steps(&mut self, x: f32, y: f32) {
        self.scroll_pointer(MouseScrollDelta::LineDelta(x, y));
    }

    /// Scroll logical pixels at the current pointer position.
    pub fn wheel_pixels(&mut self, x: f64, y: f64) {
        self.scroll_pointer(MouseScrollDelta::PixelDelta(PhysicalPosition::new(x, y)));
    }

    fn scroll_pointer(&mut self, delta: MouseScrollDelta) {
        let id = WindowId::PRIMARY;
        let target = self.app.hit_test_wheel(id, self.primary.cursor);
        let event = pointer_wheel_event(&self.app, id, target, delta, 1.0);
        self.dispatch_to(id, event);
    }

    pub fn pointer_down(&mut self, point: Point) {
        self.pointer_down_in(WindowId::PRIMARY, point);
    }

    /// Set the keys held during pointer events in the primary window.
    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.primary.cx.modifiers = modifiers;
    }

    pub fn pointer_down_in(&mut self, id: WindowId, point: Point) {
        self.move_pointer_in(id, point);
        let target = {
            let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id) else {
                return;
            };
            win.cx.captured_pointer.or_else(|| {
                if win.cursor_inside {
                    self.app.hit_test_window(id, point)
                } else {
                    None
                }
            })
        };
        self.dispatch_to(
            id,
            InputEvent::PointerDown {
                position: point,
                button: PointerButton::Primary,
                target,
            },
        );
    }

    pub fn pointer_up(&mut self, point: Point) {
        self.pointer_up_in(WindowId::PRIMARY, point);
    }

    pub fn pointer_up_in(&mut self, id: WindowId, point: Point) {
        let target = {
            let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id) else {
                return;
            };
            win.cursor = point;
            win.cursor_inside = in_viewport(point, win.cx.viewport);
            win.cx.captured_pointer.or_else(|| {
                if win.cursor_inside {
                    self.app.hit_test_window(id, point)
                } else {
                    None
                }
            })
        };
        self.dispatch_to(
            id,
            InputEvent::PointerUp {
                position: point,
                button: PointerButton::Primary,
                target,
            },
        );
    }

    /// Click chuột trái đầy đủ (move → down → up) tại tọa độ `point` trên cửa sổ chính.
    pub fn click_at(&mut self, point: Point) {
        self.click_at_window(WindowId::PRIMARY, point);
    }

    /// Click chuột trái đầy đủ (move → down → up) tại tọa độ `point` trên cửa sổ `id`.
    pub fn click_at_window(&mut self, id: WindowId, point: Point) {
        self.pointer_down_in(id, point);
        self.pointer_up_in(id, point);
    }

    /// Click vào trung tâm hình chữ nhật của một `NodeId` tìm được trong `SemanticsTree`.
    pub fn click_node(&mut self, id: NodeId) {
        self.click_node_in(WindowId::PRIMARY, id);
    }

    /// Click vào trung tâm hình chữ nhật của `node_id` trong cửa sổ `window_id`.
    pub fn click_node_in(&mut self, window_id: WindowId, node_id: NodeId) {
        let tree = self
            .semantics_of(window_id)
            .expect("App phải xuất SemanticsTree cho cửa sổ");
        let node = tree
            .find(node_id)
            .expect("Không tìm thấy NodeId trong SemanticsTree");
        let center = Point {
            x: node.bounds.x + node.bounds.width * 0.5,
            y: node.bounds.y + node.bounds.height * 0.5,
        };
        self.click_at_window(window_id, center);
    }

    /// Secondary click (right-click) at `point` on the primary window.
    pub fn right_click_at(&mut self, point: Point) {
        self.right_click_at_window(WindowId::PRIMARY, point);
    }

    /// Secondary click (right-click) at `point` on window `id`.
    pub fn right_click_at_window(&mut self, id: WindowId, point: Point) {
        self.move_pointer_in(id, point);
        let target = {
            let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id) else {
                return;
            };
            win.cx
                .captured_pointer
                .or_else(|| self.app.hit_test_window(id, point))
        };
        self.dispatch_to(
            id,
            InputEvent::PointerDown {
                position: point,
                button: PointerButton::Secondary,
                target,
            },
        );
        let target = {
            let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id) else {
                return;
            };
            win.cursor = point;
            win.cx
                .captured_pointer
                .or_else(|| self.app.hit_test_window(id, point))
        };
        self.dispatch_to(
            id,
            InputEvent::PointerUp {
                position: point,
                button: PointerButton::Secondary,
                target,
            },
        );
    }

    /// Secondary click (right-click) at the center of `node_id` on the primary window.
    pub fn right_click_node(&mut self, id: NodeId) {
        let tree = self
            .semantics_of(WindowId::PRIMARY)
            .expect("App phải xuất SemanticsTree cho cửa sổ");
        let node = tree
            .find(id)
            .expect("Không tìm thấy NodeId trong SemanticsTree");
        let center = Point {
            x: node.bounds.x + node.bounds.width * 0.5,
            y: node.bounds.y + node.bounds.height * 0.5,
        };
        self.right_click_at_window(WindowId::PRIMARY, center);
    }

    pub fn press_key(&mut self, key: Key) {
        self.press_key_with(key, Modifiers::default());
    }

    pub fn press_key_in(&mut self, id: WindowId, key: Key) {
        self.press_key_with_in(id, key, Modifiers::default());
    }

    pub fn press_key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.press_key_with_in(WindowId::PRIMARY, key, modifiers);
    }

    pub fn press_key_with_in(&mut self, id: WindowId, key: Key, modifiers: Modifiers) {
        self.dispatch_to(
            id,
            InputEvent::KeyDown {
                key: key.clone(),
                repeat: false,
                modifiers,
            },
        );
        self.dispatch_to(id, InputEvent::KeyUp { key });
    }

    pub fn type_text(&mut self, text: &str) {
        self.type_text_in(WindowId::PRIMARY, text);
    }

    pub fn type_text_in(&mut self, id: WindowId, text: &str) {
        for ch in text.chars() {
            let s = ch.to_string();
            self.press_key_in(id, Key::Character(s));
        }
    }

    pub fn semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        self.semantic_action_in(WindowId::PRIMARY, target, action);
    }

    pub fn semantic_action_in(&mut self, id: WindowId, target: NodeId, action: SemanticAction) {
        self.dispatch_to(id, InputEvent::SemanticAction { target, action });
    }

    pub fn send_ime_preedit(&mut self, text: impl Into<String>) {
        self.dispatch_to(
            WindowId::PRIMARY,
            InputEvent::ImePreedit { text: text.into() },
        );
    }

    pub fn send_ime_commit(&mut self, text: impl Into<String>) {
        self.dispatch_to(WindowId::PRIMARY, InputEvent::ImeCommit(text.into()));
    }

    pub fn paste(&mut self, text: impl Into<String>) {
        self.dispatch_to(WindowId::PRIMARY, InputEvent::ClipboardPaste(text.into()));
    }

    pub fn hover_file(&mut self, path: impl Into<String>) {
        self.dispatch_to(WindowId::PRIMARY, InputEvent::FileHovered(path.into()));
    }

    pub fn cancel_file_hover(&mut self) {
        self.dispatch_to(WindowId::PRIMARY, InputEvent::FileHoverCancelled);
    }

    pub fn drop_file(&mut self, path: impl Into<String>) {
        self.dispatch_to(WindowId::PRIMARY, InputEvent::FileDropped(path.into()));
    }

    pub fn wake(&mut self, tag: u64) {
        self.dispatch_to(WindowId::PRIMARY, InputEvent::UserWakeup(tag));
    }

    pub fn set_preferences(&mut self, prefs: UserPreferences) {
        self.primary.cx.preferences = prefs;
        for win in self.secondary.values_mut() {
            win.cx.preferences = prefs;
        }
        self.dispatch_to(WindowId::PRIMARY, InputEvent::PreferencesChanged(prefs));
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
            self.dispatch_to(WindowId::PRIMARY, InputEvent::UserWakeup(tag));
        }
        if self
            .wakeup_queue
            .redraw_requested
            .swap(false, Ordering::AcqRel)
        {
            for win_id in self.window_ids() {
                if let Some(vp) = self.window_cx(win_id).map(|cx| cx.viewport) {
                    self.layout_window(win_id, vp);
                }
            }
        }
        count
    }

    /// Tua đồng hồ ảo thêm `delta_ms` mili-giây và tự động bắn tất cả Timer đã tới hạn trên mọi cửa sổ!
    pub fn advance_time(&mut self, delta_ms: u64) {
        let target_ms = self.primary.cx.now.0.saturating_add(delta_ms);

        loop {
            let mut next_due: Option<(WindowId, uicraft_behaviors::TimerId, u64)> = None;

            for (&id, &deadline) in &self.primary.cx.timers {
                if deadline <= target_ms && next_due.is_none_or(|(_, _, d)| deadline < d) {
                    next_due = Some((WindowId::PRIMARY, id, deadline));
                }
            }
            for (&win_id, win) in &self.secondary {
                for (&id, &deadline) in &win.cx.timers {
                    if deadline <= target_ms && next_due.is_none_or(|(_, _, d)| deadline < d) {
                        next_due = Some((win_id, id, deadline));
                    }
                }
            }

            let Some((win_id, timer_id, deadline)) = next_due else {
                break;
            };

            self.sync_clock(Timestamp(deadline));
            if let Some(win) = self.window_state_mut(win_id) {
                win.cx.timers.remove(&timer_id);
            }
            self.dispatch_to(win_id, InputEvent::TimerFired(timer_id));
        }

        self.sync_clock(Timestamp(target_ms));
    }

    fn sync_clock(&mut self, now: Timestamp) {
        self.primary.cx.now = now;
        for win in self.secondary.values_mut() {
            win.cx.now = now;
        }
    }

    fn window_state_mut(&mut self, id: WindowId) -> Option<&mut TestWindowState> {
        if id.is_primary() {
            Some(&mut self.primary)
        } else {
            self.secondary.get_mut(&id)
        }
    }

    fn spawn_secondary_window(&mut self, id: WindowId, config: WindowConfig) {
        if id.is_primary() || self.secondary.contains_key(&id) {
            self.focus_window(id);
            return;
        }
        let viewport = Size {
            width: config.width,
            height: config.height,
        };
        let mut cx = RuntimeCx::new_for_window(id, viewport);
        cx.now = self.primary.cx.now;
        cx.window_title = config.title.clone();
        cx.is_maximized = config.maximized;
        cx.preferences = self.primary.cx.preferences;
        cx.event_proxy = Some(EventProxy::for_testing(self.wakeup_queue.clone()));

        let mut info = WindowInfo::new(id, config.title, viewport);
        info.focused = true;
        self.window_manager.register(info);

        // Bỏ trạng thái focus cũ trên primary / các cửa sổ khác.
        self.primary.cx.window_focused = false;
        for win in self.secondary.values_mut() {
            win.cx.window_focused = false;
        }
        cx.window_focused = true;

        self.secondary.insert(
            id,
            TestWindowState {
                cx,
                cursor: Point::default(),
                cursor_inside: false,
            },
        );
        self.layout_window(id, viewport);
    }

    fn process_multi_window_commands(&mut self, source_id: WindowId) {
        let mut to_open: Vec<(WindowId, WindowConfig)> = Vec::new();
        let mut to_close: Vec<WindowId> = Vec::new();
        let mut to_focus: Vec<WindowId> = Vec::new();

        if let Some(win) = self.window_state_mut(source_id) {
            let mut remaining = Vec::with_capacity(win.cx.pending_window_cmds.len());
            for cmd in std::mem::take(&mut win.cx.pending_window_cmds) {
                match cmd {
                    WindowCommand::OpenWindow { id, config } => {
                        to_open.push((id, config));
                    }
                    WindowCommand::CloseWindow(target_id) => {
                        to_close.push(target_id);
                    }
                    WindowCommand::FocusWindow(target_id) => {
                        to_focus.push(target_id);
                    }
                    WindowCommand::Close if !source_id.is_primary() => {
                        to_close.push(source_id);
                    }
                    other => remaining.push(other),
                }
            }
            win.cx.pending_window_cmds = remaining;
        }

        for (new_id, config) in to_open {
            self.spawn_secondary_window(new_id, config);
        }
        for target_id in to_focus {
            self.focus_window(target_id);
        }
        for close_id in to_close {
            self.close_window(close_id);
        }
    }

    fn dispatch_to(&mut self, id: WindowId, event: InputEvent) {
        let (needs_layout, released) = {
            let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id) else {
                return;
            };
            let captured = win.cx.is_pointer_captured();
            if matches!(event, InputEvent::WindowFocused(false)) {
                win.cx.modifiers = Modifiers::default();
            }
            self.app.on_window_event(id, event, &mut win.cx);
            let needs_layout = if win.cx.needs_redraw {
                win.cx.needs_redraw = false;
                Some(win.cx.viewport)
            } else {
                None
            };
            (needs_layout, captured && !win.cx.is_pointer_captured())
        };

        self.process_multi_window_commands(id);

        if let Some(viewport) = needs_layout
            && self.has_window(id)
        {
            self.layout_window(id, viewport);
        }
        if released && let Some(win) = window_state_mut(&mut self.primary, &mut self.secondary, id)
        {
            win.cx.hovered = if win.cursor_inside {
                self.app.hit_test_window(id, win.cursor)
            } else {
                None
            };
        }
    }

    fn layout_window(&mut self, id: WindowId, viewport: Size) {
        self.app
            .layout_window_with_text(id, viewport, 1.0, &mut self.text_engine);
    }
}

fn window_state_mut<'a>(
    primary: &'a mut TestWindowState,
    secondary: &'a mut HashMap<WindowId, TestWindowState>,
    id: WindowId,
) -> Option<&'a mut TestWindowState> {
    if id.is_primary() {
        Some(primary)
    } else {
        secondary.get_mut(&id)
    }
}
