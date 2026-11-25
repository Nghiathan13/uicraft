//! Adapter tổng quát (`uicraft-runtime`):
//! Nối Tầng 1 (`winit` + `taffy` + `cosmic-text` + `accesskit` + **GPU `wgpu` song song CPU `tiny-skia` fallback**)
//! với bất kỳ ứng dụng nào cài đặt trait [`App`].
//! Crate này KHÔNG phụ thuộc `uicraft-primitives` và KHÔNG chứa code demo cứng.

pub mod a11y;
pub mod clipboard;
pub mod damage;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod image;
pub mod scene;
#[cfg(feature = "software")]
pub mod software;
pub mod storage;
pub mod style;
pub mod stylesheet;
pub mod testing;
pub mod text;
pub mod text_metrics;
pub mod unstyled;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use accesskit_winit::{
    Adapter as AccessKitAdapter, Event as AccessKitEvent, WindowEvent as AkEvent,
};
use uicraft_behaviors::{
    ColorScheme, CursorIcon as UiCursorIcon, Effect, InputEvent, Key, Modifiers, NodeId, Point,
    PointerButton, Rect, SemanticsTree, Size, TimerId, Timestamp, UserPreferences,
};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, NamedKey};
use winit::window::{CursorIcon as WinitCursorIcon, Theme, Window, WindowId, WindowLevel};

pub use clipboard::OsClipboard;
pub use damage::{DamageRect, DamageReport, DamageTracker};
#[cfg(feature = "gpu")]
pub use gpu::GpuOffscreenRenderer;
pub use image::{ImageData, ImageId};
pub use scene::{Color, DrawCmd, PaintCx, Scene, TextAlign};
#[cfg(feature = "software")]
pub use software::SoftwareRenderer;
pub use storage::FileStorage;
pub use style::{
    Background, BoxShadowSpec, BoxStyle, PartState, PartStateFlags, Style, WcagLevel,
    contrast_ratio, meets_wcag, relative_luminance,
};
pub use stylesheet::{StyleHotReloader, StyleSheet, StyleSheetError, TokenValue, parse_color_str};
pub use taffy;
pub use testing::TestHarness;
pub use text::{
    DecorationRect, FontFamily, GlyphBitmap, GlyphContent, PositionedGlyph, ShapedLayout,
    SubpixelMode, TextEngine, TextOverflow, TextRun, TextStyle,
};
pub use text_metrics::{
    GlyphCluster, LineMetrics, TextEditPaintStyle, TextMetrics, VirtualCodeLine,
    VirtualCodePaintStyle, paint_text_editor, paint_virtual_code_lines,
};
pub use uicraft_behaviors::CursorIcon;
pub use unstyled::{
    CustomRenderFn, PartRenderer, PartSpec, PartsConfig, SlotBinding, UnstyledTree,
};

/// Sự kiện nội bộ đi qua `winit::EventLoopProxy` (ẩn hoàn toàn khỏi public API).
#[derive(Debug)]
enum RuntimeEvent {
    AccessKit(AccessKitEvent),
    Wakeup(u64),
    RequestRedraw,
}

impl From<AccessKitEvent> for RuntimeEvent {
    fn from(event: AccessKitEvent) -> Self {
        Self::AccessKit(event)
    }
}

#[derive(Debug, Default)]
pub(crate) struct TestWakeupQueue {
    pub(crate) wakeups: Mutex<Vec<u64>>,
    pub(crate) redraw_requested: AtomicBool,
}

#[derive(Clone)]
enum EventProxyInner {
    Winit(EventLoopProxy<RuntimeEvent>),
    Test(Arc<TestWakeupQueue>),
}

/// Tay cầm `Clone + Send + Sync` cho phép background thread hoặc async runtime (`tokio`, HTTP/LLM
/// streaming, SQLite worker, file watcher) đánh thức UI thread đang ngủ (`ControlFlow::Wait`) ngay lập tức.
#[derive(Clone)]
pub struct EventProxy {
    inner: EventProxyInner,
}

impl EventProxy {
    fn from_winit(proxy: EventLoopProxy<RuntimeEvent>) -> Self {
        Self {
            inner: EventProxyInner::Winit(proxy),
        }
    }

    pub(crate) fn for_testing(queue: Arc<TestWakeupQueue>) -> Self {
        Self {
            inner: EventProxyInner::Test(queue),
        }
    }

    /// Đánh thức UI thread và gửi [`InputEvent::UserWakeup`] kèm `tag` vào [`App::on_event`].
    /// Trả về `false` nếu vòng lặp sự kiện đã đóng.
    pub fn wake(&self, tag: u64) -> bool {
        match &self.inner {
            EventProxyInner::Winit(proxy) => proxy.send_event(RuntimeEvent::Wakeup(tag)).is_ok(),
            EventProxyInner::Test(queue) => {
                if let Ok(mut guard) = queue.wakeups.lock() {
                    guard.push(tag);
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Yêu cầu vẽ lại khung hình từ một luồng nền mà không cần gửi `UserWakeup`.
    pub fn request_redraw(&self) -> bool {
        match &self.inner {
            EventProxyInner::Winit(proxy) => proxy.send_event(RuntimeEvent::RequestRedraw).is_ok(),
            EventProxyInner::Test(queue) => {
                queue.redraw_requested.store(true, Ordering::Release);
                true
            }
        }
    }
}

/// Lệnh điều khiển cửa sổ OS được ghi nhận từ [`RuntimeCx`] (dùng cho custom titlebar, close, maximize...).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WindowCommand {
    SetTitle(String),
    DragWindow,
    SetMinimized(bool),
    SetMaximized(bool),
    Close,
}

/// Tùy chọn backend đồ họa khi khởi chạy cửa sổ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RendererPreference {
    /// Ưu tiên GPU (`wgpu`), tự động hạ êm xuống CPU (`tiny-skia + softbuffer`) nếu không có GPU.
    #[default]
    Auto,
    /// Bắt buộc GPU (`wgpu`), vẫn fallback CPU nếu build có `software` và init GPU lỗi.
    Gpu,
    /// Chỉ dùng CPU (`tiny-skia + softbuffer`) — siêu nhẹ, không dùng VRAM.
    Software,
}

/// Backend đồ họa thực tế đang hoạt động sau khi mở cửa sổ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveRenderer {
    Gpu,
    Software,
}

/// Cấu hình mở cửa sổ ban đầu (hỗ trợ custom titlebar, min/max size, transparent, maximized).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowConfig {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub min_size: Option<Size>,
    pub max_size: Option<Size>,
    pub resizable: bool,
    /// Đặt `false` để tắt viền OS và tự vẽ custom titlebar (dùng kèm `cx.drag_window()`).
    pub decorations: bool,
    pub transparent: bool,
    pub maximized: bool,
    pub always_on_top: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "UICraft".to_string(),
            width: 960.0,
            height: 620.0,
            min_size: None,
            max_size: None,
            resizable: true,
            decorations: true,
            transparent: false,
            maximized: false,
            always_on_top: false,
        }
    }
}

impl WindowConfig {
    pub fn new(title: impl Into<String>, width: f64, height: f64) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            ..Self::default()
        }
    }

    pub fn with_min_size(mut self, width: f64, height: f64) -> Self {
        self.min_size = Some(Size { width, height });
        self
    }

    pub fn with_max_size(mut self, width: f64, height: f64) -> Self {
        self.max_size = Some(Size { width, height });
        self
    }

    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn with_decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    pub fn with_transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    pub fn with_maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    pub fn with_always_on_top(mut self, always_on_top: bool) -> Self {
        self.always_on_top = always_on_top;
        self
    }
}

/// Ngữ cảnh điều khiển Runtime truyền vào [`App::on_init`] và [`App::on_event`].
pub struct RuntimeCx {
    pub(crate) now: Timestamp,
    pub(crate) viewport: Size,
    pub(crate) window_focused: bool,
    pub(crate) hovered: Option<NodeId>,
    pub(crate) captured_pointer: Option<NodeId>,
    /// Thời điểm hết hạn theo đồng hồ đơn điệu `Timestamp` (mili-giây), dùng chung cho cả
    /// cửa sổ thật (`winit`) lẫn `TestHarness` headless!
    pub(crate) timers: HashMap<TimerId, u64>,
    pub(crate) needs_redraw: bool,
    pub(crate) pending_cursor: Option<UiCursorIcon>,
    pub(crate) pending_ime_area: Option<Rect>,
    pub(crate) last_ime_area: Option<Rect>,
    pub(crate) pending_clipboard_write: Option<String>,
    pub(crate) last_clipboard: Option<String>,
    pub(crate) pending_window_cmds: Vec<WindowCommand>,
    pub(crate) window_title: String,
    pub(crate) is_maximized: bool,
    pub(crate) is_minimized: bool,
    pub(crate) close_requested: bool,
    pub(crate) preferences: UserPreferences,
    pub(crate) event_proxy: Option<EventProxy>,
}

impl RuntimeCx {
    pub(crate) fn new(viewport: Size) -> Self {
        Self {
            now: Timestamp(0),
            viewport,
            window_focused: true,
            hovered: None,
            captured_pointer: None,
            timers: HashMap::new(),
            needs_redraw: false,
            pending_cursor: None,
            pending_ime_area: None,
            last_ime_area: None,
            pending_clipboard_write: None,
            last_clipboard: None,
            pending_window_cmds: Vec::new(),
            window_title: String::new(),
            is_maximized: false,
            is_minimized: false,
            close_requested: false,
            preferences: UserPreferences::default(),
            event_proxy: None,
        }
    }

    pub fn now(&self) -> Timestamp {
        self.now
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }

    pub fn is_window_focused(&self) -> bool {
        self.window_focused
    }

    pub fn hovered(&self) -> Option<NodeId> {
        self.hovered
    }

    pub fn is_pointer_captured(&self) -> bool {
        self.captured_pointer.is_some()
    }

    pub fn request_redraw(&mut self) {
        self.needs_redraw = true;
    }

    pub fn set_cursor(&mut self, cursor: UiCursorIcon) {
        self.pending_cursor = Some(cursor);
    }

    /// Đặt vùng con trỏ IME (logical px) để OS hiển thị bảng gợi ý Telex/VNI/CJK/Emoji ngay dưới caret.
    pub fn set_ime_cursor_area(&mut self, rect: Rect) {
        self.pending_ime_area = Some(rect);
        self.last_ime_area = Some(rect);
    }

    /// Vùng con trỏ IME gần nhất đã được ứng dụng gửi xuống Runtime (hữu ích cho `TestHarness`).
    pub fn ime_cursor_area(&self) -> Option<Rect> {
        self.last_ime_area
    }

    /// Tùy chọn hệ điều hành hiện tại (Dark/Light mode, Reduced Motion, High Contrast).
    pub fn preferences(&self) -> UserPreferences {
        self.preferences
    }

    /// Lấy [`EventProxy`] để truyền sang background thread / async runtime nhằm đánh thức UI thread.
    pub fn event_proxy(&self) -> Option<EventProxy> {
        self.event_proxy.clone()
    }

    /// Ghi văn bản vào Clipboard hệ điều hành (và bản sao trong bộ nhớ cho `TestHarness`).
    pub fn set_clipboard_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.last_clipboard = Some(text.clone());
        self.pending_clipboard_write = Some(text);
    }

    /// Chuỗi clipboard gần nhất được ứng dụng ghi hoặc đồng bộ xuống Runtime.
    pub fn clipboard_text(&self) -> Option<&str> {
        self.last_clipboard.as_deref()
    }

    /// Đổi tiêu đề cửa sổ OS.
    pub fn set_title(&mut self, title: impl Into<String>) {
        let title = title.into();
        self.window_title = title.clone();
        self.pending_window_cmds
            .push(WindowCommand::SetTitle(title));
    }

    /// Bắt đầu kéo cửa sổ OS (dùng khi bấm giữ chuột trên custom titlebar với `decorations: false`).
    pub fn drag_window(&mut self) {
        self.pending_window_cmds.push(WindowCommand::DragWindow);
    }

    /// Thu nhỏ hoặc khôi phục cửa sổ OS.
    pub fn set_minimized(&mut self, minimized: bool) {
        self.is_minimized = minimized;
        self.pending_window_cmds
            .push(WindowCommand::SetMinimized(minimized));
    }

    /// Phóng to hoặc khôi phục cửa sổ OS.
    pub fn set_maximized(&mut self, maximized: bool) {
        self.is_maximized = maximized;
        self.pending_window_cmds
            .push(WindowCommand::SetMaximized(maximized));
    }

    /// Yêu cầu đóng cửa sổ và thoát vòng lặp ứng dụng một cách êm ái.
    pub fn request_close(&mut self) {
        self.close_requested = true;
        self.pending_window_cmds.push(WindowCommand::Close);
    }

    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    pub fn is_maximized(&self) -> bool {
        self.is_maximized
    }

    pub fn is_minimized(&self) -> bool {
        self.is_minimized
    }

    pub fn is_close_requested(&self) -> bool {
        self.close_requested
    }

    /// Lấy và xóa danh sách [`WindowCommand`] đang chờ (hữu ích để kiểm chứng trong `TestHarness`).
    pub fn take_window_commands(&mut self) -> Vec<WindowCommand> {
        std::mem::take(&mut self.pending_window_cmds)
    }

    /// Tự động thực thi các `Effect` cấp hệ thống từ `uicraft-behaviors` / `uicraft-primitives`:
    /// Pointer Capture, Timer scheduling, Native IME Cursor Area, OS Clipboard và RequestRedraw.
    pub fn apply_effects(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::CapturePointer(id) => {
                    self.captured_pointer = Some(*id);
                }
                Effect::ReleasePointer(id) => {
                    if self.captured_pointer == Some(*id) {
                        self.captured_pointer = None;
                    }
                }
                Effect::ScheduleTimer { id, delay_ms } => {
                    self.timers
                        .insert(*id, self.now.0.saturating_add(*delay_ms));
                }
                Effect::CancelTimer(id) => {
                    self.timers.remove(id);
                }
                Effect::SetImeCursorArea(rect) => {
                    self.set_ime_cursor_area(*rect);
                }
                Effect::CopyToClipboard(text) => {
                    self.set_clipboard_text(text.clone());
                }
                Effect::RequestRedraw => {
                    self.needs_redraw = true;
                }
                Effect::SetFocus(_)
                | Effect::ClearFocus
                | Effect::Activated(_)
                | Effect::CheckedChanged { .. }
                | Effect::SelectionChanged(_)
                | Effect::OpenChanged { .. }
                | Effect::ValueChanged { .. }
                | Effect::TextChanged { .. }
                | Effect::ScrollChanged { .. }
                | Effect::Reordered { .. }
                | Effect::ShortcutTriggered(_) => {}
            }
        }
    }
}

/// Trait chính mà mỗi ứng dụng cài đặt để chạy trên `uicraft-runtime`.
pub trait App {
    /// Gọi 1 lần ngay sau khi Runtime sẵn sàng (trước frame đầu tiên) — nơi lý tưởng để lấy
    /// [`RuntimeCx::event_proxy`] và khởi chạy background thread / async tasks.
    fn on_init(&mut self, _cx: &mut RuntimeCx) {}

    /// Tính bố cục cho toàn bộ phần tử theo kích thước cửa sổ hiện tại (Logical pixels).
    fn layout(&mut self, viewport: Size);

    /// Hit-testing: tìm `NodeId` nằm trên cùng tại tọa độ chuột `point`.
    fn hit_test(&self, point: Point) -> Option<NodeId>;

    /// Trả về hình con trỏ chuột phù hợp với node đang hover.
    fn cursor_for(&self, _hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        CursorIcon::Default
    }

    /// Xử lý sự kiện đã được chuẩn hóa (Pointer Capture, Scale Factor, Modifiers, Timer, AccessKit, Clipboard, FileDrop, Wakeup).
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx);

    /// Vẽ giao diện lên màn hình bằng [`PaintCx`] (ghi vào Display List chạy được cả GPU lẫn CPU).
    fn paint(&mut self, cx: &mut PaintCx);

    /// Xuất cây Ngữ nghĩa (`SemanticsTree`) cho AccessKit (Screen Reader OS) và AI Agent.
    fn semantics(&self) -> Option<SemanticsTree> {
        None
    }
}

#[cfg(feature = "software")]
struct SoftwareWindowBackend {
    _context: softbuffer::Context<Arc<Window>>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    renderer: SoftwareRenderer,
}

#[cfg(feature = "software")]
impl SoftwareWindowBackend {
    fn try_new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let context = softbuffer::Context::new(window.clone())
            .map_err(|e| format!("softbuffer Context: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window)
            .map_err(|e| format!("softbuffer Surface: {e}"))?;
        let renderer = SoftwareRenderer::new(size.width.max(1), size.height.max(1))
            .ok_or_else(|| "Pixmap::new thất bại".to_string())?;
        Ok(Self {
            _context: context,
            surface,
            renderer,
        })
    }

    fn render_scene_damaged(
        &mut self,
        width: u32,
        height: u32,
        scale: f64,
        scene: &Scene,
        damage: &DamageReport,
        text_engine: &mut TextEngine,
    ) {
        if damage.is_none() {
            return;
        }
        let (Some(nw), Some(nh)) = (
            std::num::NonZeroU32::new(width),
            std::num::NonZeroU32::new(height),
        ) else {
            return;
        };
        self.renderer.resize(width, height);
        self.renderer
            .render_scene_damaged(scene, damage, text_engine, scale);

        if let Err(err) = self.surface.resize(nw, nh) {
            eprintln!("Không thể resize softbuffer surface: {err}");
            return;
        }
        let Ok(mut buffer) = self.surface.buffer_mut() else {
            return;
        };
        self.renderer.copy_damage_to_softbuffer(&mut buffer, damage);
        let present_res = match damage {
            DamageReport::Partial(rects) => {
                let sb_rects: Vec<softbuffer::Rect> = rects
                    .iter()
                    .filter_map(|r| {
                        Some(softbuffer::Rect {
                            x: r.x,
                            y: r.y,
                            width: std::num::NonZeroU32::new(r.width)?,
                            height: std::num::NonZeroU32::new(r.height)?,
                        })
                    })
                    .collect();
                if sb_rects.is_empty() {
                    buffer.present()
                } else {
                    buffer.present_with_damage(&sb_rects)
                }
            }
            _ => buffer.present(),
        };
        if let Err(err) = present_res {
            eprintln!("Không thể present softbuffer frame: {err}");
        }
    }
}

enum WindowRenderer {
    #[cfg(feature = "gpu")]
    Gpu(Box<gpu::GpuWindowRenderer>),
    #[cfg(feature = "software")]
    Software(SoftwareWindowBackend),
}

impl WindowRenderer {
    fn create(window: Arc<Window>, pref: RendererPreference) -> Self {
        #[cfg(feature = "gpu")]
        let want_gpu = matches!(pref, RendererPreference::Auto | RendererPreference::Gpu);

        #[cfg(feature = "gpu")]
        if want_gpu {
            match gpu::GpuWindowRenderer::try_new(window.clone()) {
                Ok(gpu_renderer) => return Self::Gpu(Box::new(gpu_renderer)),
                Err(err) => {
                    eprintln!(
                        "[uicraft-runtime] Không khởi tạo được GPU backend ({err}) — tự động chuyển sang CPU software fallback."
                    );
                }
            }
        }

        #[cfg(feature = "software")]
        {
            let _ = pref;
            match SoftwareWindowBackend::try_new(window) {
                Ok(sw) => Self::Software(sw),
                Err(err) => panic!("Không thể khởi tạo Software backend: {err}"),
            }
        }

        #[cfg(not(feature = "software"))]
        {
            let _ = (window, pref);
            panic!("uicraft-runtime cần ít nhất 1 feature `gpu` hoặc `software` được bật!");
        }
    }

    fn active_kind(&self) -> ActiveRenderer {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu(_) => ActiveRenderer::Gpu,
            #[cfg(feature = "software")]
            Self::Software(_) => ActiveRenderer::Software,
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu(gpu) => gpu.resize(width, height),
            #[cfg(feature = "software")]
            Self::Software(sw) => sw.renderer.resize(width, height),
        }
    }

    fn render_damaged(
        &mut self,
        width: u32,
        height: u32,
        scale: f64,
        scene: &Scene,
        damage: &DamageReport,
        text_engine: &mut TextEngine,
    ) -> bool {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu(gpu) => {
                gpu.resize(width, height);
                if let Err(err) = gpu.render_scene_damaged(scale, scene, damage, text_engine) {
                    eprintln!("[uicraft-runtime] GPU render frame warning: {err}");
                    return false;
                }
                true
            }
            #[cfg(feature = "software")]
            Self::Software(sw) => {
                sw.render_scene_damaged(width, height, scale, scene, damage, text_engine);
                true
            }
        }
    }
}

struct WindowHost {
    window: Arc<Window>,
    renderer: WindowRenderer,
    a11y: AccessKitAdapter,
    clipboard: OsClipboard,
    text_engine: TextEngine,
    scene: Scene,
    damage: DamageTracker,
    started_at: Instant,
    cx: RuntimeCx,
    modifiers: Modifiers,
    cursor: Point,
    last_cursor_icon: UiCursorIcon,
}

struct RuntimeHost<A: App> {
    config: WindowConfig,
    preference: RendererPreference,
    proxy: EventLoopProxy<RuntimeEvent>,
    app: A,
    host: Option<WindowHost>,
}

impl<A: App> RuntimeHost<A> {
    fn new(
        config: WindowConfig,
        preference: RendererPreference,
        proxy: EventLoopProxy<RuntimeEvent>,
        app: A,
    ) -> Self {
        Self {
            config,
            preference,
            proxy,
            app,
            host: None,
        }
    }

    fn push_a11y_update(&mut self) {
        let Some(host) = self.host.as_mut() else {
            return;
        };
        let scale = host.window.scale_factor();
        let title = if host.cx.window_title.is_empty() {
            self.config.title.as_str()
        } else {
            host.cx.window_title.as_str()
        };
        let app = &self.app;

        host.a11y.update_if_active(|| match app.semantics() {
            Some(tree) => a11y::to_tree_update(&tree, scale),
            None => a11y::fallback_window_tree(title),
        });
    }

    fn flush_host_commands(&mut self, event_loop: Option<&ActiveEventLoop>) {
        let Some(host) = self.host.as_mut() else {
            return;
        };

        if let Some(icon) = host.cx.pending_cursor.take()
            && icon != host.last_cursor_icon
        {
            host.last_cursor_icon = icon;
            host.window.set_cursor(to_winit_cursor(icon));
        }

        if let Some(ime_rect) = host.cx.pending_ime_area.take() {
            host.window.set_ime_cursor_area(
                LogicalPosition::new(ime_rect.x, ime_rect.y),
                LogicalSize::new(ime_rect.width.max(1.0), ime_rect.height.max(1.0)),
            );
        }

        if let Some(text) = host.cx.pending_clipboard_write.take() {
            host.clipboard.set_text(text);
        }

        let cmds = std::mem::take(&mut host.cx.pending_window_cmds);
        for cmd in cmds {
            match cmd {
                WindowCommand::SetTitle(title) => {
                    self.config.title = title.clone();
                    host.window.set_title(&title);
                }
                WindowCommand::DragWindow => {
                    let _ = host.window.drag_window();
                }
                WindowCommand::SetMinimized(minimized) => {
                    host.window.set_minimized(minimized);
                }
                WindowCommand::SetMaximized(maximized) => {
                    host.window.set_maximized(maximized);
                }
                WindowCommand::Close => {
                    host.cx.close_requested = true;
                    if let Some(el) = event_loop {
                        el.exit();
                    }
                }
            }
        }

        if host.cx.close_requested
            && let Some(el) = event_loop
        {
            el.exit();
        }

        if host.cx.needs_redraw {
            host.cx.needs_redraw = false;
            host.window.request_redraw();
        }
    }

    fn dispatch(&mut self, event: InputEvent, event_loop: Option<&ActiveEventLoop>) {
        let Some(host) = self.host.as_mut() else {
            return;
        };

        host.cx.now = Timestamp(host.started_at.elapsed().as_millis() as u64);
        self.app.on_event(event, &mut host.cx);
        self.flush_host_commands(event_loop);
    }

    fn update_cursor_icon(&mut self) {
        let Some(host) = self.host.as_mut() else {
            return;
        };
        let icon = self
            .app
            .cursor_for(host.cx.hovered, host.cx.is_pointer_captured());
        if icon != host.last_cursor_icon {
            host.last_cursor_icon = icon;
            host.window.set_cursor(to_winit_cursor(icon));
        }
    }

    fn render(&mut self) {
        let Some(host) = self.host.as_mut() else {
            return;
        };

        let physical = host.window.inner_size();
        if physical.width == 0 || physical.height == 0 {
            return;
        }

        let scale = host.window.scale_factor();
        let logical: LogicalSize<f64> = physical.to_logical(scale);
        let viewport = Size {
            width: logical.width,
            height: logical.height,
        };
        host.cx.viewport = viewport;

        self.app.layout(viewport);

        host.scene.clear_commands();
        {
            let mut paint_cx = PaintCx::new(viewport, &mut host.scene);
            self.app.paint(&mut paint_cx);
        }

        let report =
            host.damage
                .diff_and_commit(&host.scene, physical.width, physical.height, scale);
        if !report.is_none()
            && !host.renderer.render_damaged(
                physical.width,
                physical.height,
                scale,
                &host.scene,
                &report,
                &mut host.text_engine,
            )
        {
            host.damage.invalidate_all();
        }

        // Đồng bộ cây Accessibility với OS mỗi khi giao diện vừa cập nhật.
        self.push_a11y_update();
    }
}

impl<A: App> ApplicationHandler<RuntimeEvent> for RuntimeHost<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.host.is_some() {
            return;
        }

        // AccessKit yêu cầu tạo cửa sổ ở trạng thái ẩn trước, gắn Adapter xong mới `set_visible(true)`.
        let mut attrs = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(self.config.width, self.config.height))
            .with_resizable(self.config.resizable)
            .with_decorations(self.config.decorations)
            .with_transparent(self.config.transparent)
            .with_maximized(self.config.maximized)
            .with_visible(false);

        if let Some(min) = self.config.min_size {
            attrs = attrs.with_min_inner_size(LogicalSize::new(min.width, min.height));
        }
        if let Some(max) = self.config.max_size {
            attrs = attrs.with_max_inner_size(LogicalSize::new(max.width, max.height));
        }
        if self.config.always_on_top {
            attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop);
        }

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Không thể tạo cửa sổ"),
        );

        let a11y = AccessKitAdapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        window.set_visible(true);
        window.set_ime_allowed(true);

        let renderer = WindowRenderer::create(window.clone(), self.preference);
        let _active = renderer.active_kind();

        let logical: LogicalSize<f64> = window.inner_size().to_logical(window.scale_factor());
        let viewport = Size {
            width: logical.width,
            height: logical.height,
        };

        let mut cx = RuntimeCx::new(viewport);
        cx.window_title = self.config.title.clone();
        cx.is_maximized = self.config.maximized;
        if let Some(theme) = window.theme() {
            cx.preferences.color_scheme = match theme {
                Theme::Dark => ColorScheme::Dark,
                Theme::Light => ColorScheme::Light,
            };
        }
        cx.event_proxy = Some(EventProxy::from_winit(self.proxy.clone()));

        self.app.on_init(&mut cx);
        self.app.layout(viewport);
        window.request_redraw();

        self.host = Some(WindowHost {
            window,
            renderer,
            a11y,
            clipboard: OsClipboard::new(),
            text_engine: TextEngine::new(),
            scene: Scene::new(),
            damage: DamageTracker::new(),
            started_at: Instant::now(),
            cx,
            modifiers: Modifiers::default(),
            cursor: Point::default(),
            last_cursor_icon: UiCursorIcon::Default,
        });
        self.flush_host_commands(Some(event_loop));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: RuntimeEvent) {
        match event {
            RuntimeEvent::AccessKit(ak) => match ak.window_event {
                AkEvent::InitialTreeRequested => {
                    self.push_a11y_update();
                }
                AkEvent::ActionRequested(request) => {
                    if let Some(input_event) = a11y::from_action_request(request) {
                        self.dispatch(input_event, Some(event_loop));
                        self.push_a11y_update();
                    }
                }
                AkEvent::AccessibilityDeactivated => {}
            },
            RuntimeEvent::Wakeup(tag) => {
                self.dispatch(InputEvent::UserWakeup(tag), Some(event_loop));
                if let Some(host) = self.host.as_ref() {
                    host.window.request_redraw();
                }
            }
            RuntimeEvent::RequestRedraw => {
                if let Some(host) = self.host.as_ref() {
                    host.window.request_redraw();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(host) = self.host.as_mut() else {
            return;
        };

        host.a11y.process_event(&host.window, &event);
        let scale = host.window.scale_factor();

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }

            WindowEvent::Resized(physical_size) => {
                host.renderer
                    .resize(physical_size.width, physical_size.height);
                host.damage.invalidate_all();
                let logical: LogicalSize<f64> = physical_size.to_logical(scale);
                let size = Size {
                    width: logical.width,
                    height: logical.height,
                };
                host.cx.viewport = size;
                self.app.layout(size);
                host.window.request_redraw();
                self.dispatch(InputEvent::Resized(size), Some(event_loop));
            }

            WindowEvent::ScaleFactorChanged { .. } => {
                host.damage.invalidate_all();
                host.window.request_redraw();
            }

            WindowEvent::ThemeChanged(theme) => {
                host.cx.preferences.color_scheme = match theme {
                    Theme::Dark => ColorScheme::Dark,
                    Theme::Light => ColorScheme::Light,
                };
                let prefs = host.cx.preferences;
                host.window.request_redraw();
                self.dispatch(InputEvent::PreferencesChanged(prefs), Some(event_loop));
            }

            WindowEvent::ModifiersChanged(mods) => {
                let s = mods.state();
                host.modifiers = Modifiers {
                    shift: s.shift_key(),
                    ctrl: s.control_key(),
                    alt: s.alt_key(),
                    meta: s.super_key(),
                };
            }

            WindowEvent::Focused(focused) => {
                host.cx.window_focused = focused;
                if !focused {
                    host.cx.captured_pointer = None;
                }
                host.window.request_redraw();
                self.dispatch(InputEvent::WindowFocused(focused), Some(event_loop));
            }

            WindowEvent::CursorMoved { position, .. } => {
                let logical = position.to_logical::<f64>(scale);
                let point = Point {
                    x: logical.x,
                    y: logical.y,
                };
                host.cursor = point;

                let target = host
                    .cx
                    .captured_pointer
                    .or_else(|| self.app.hit_test(point));

                if target != host.cx.hovered {
                    host.cx.hovered = target;
                    host.window.request_redraw();
                }

                self.update_cursor_icon();
                self.dispatch(
                    InputEvent::PointerMoved {
                        position: point,
                        target,
                    },
                    Some(event_loop),
                );
            }

            WindowEvent::CursorLeft { .. } => {
                if !host.cx.is_pointer_captured() && host.cx.hovered.take().is_some() {
                    host.window.request_redraw();
                    self.update_cursor_icon();
                }
            }

            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                let button = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    _ => PointerButton::Other,
                };
                let position = host.cursor;
                let target = host
                    .cx
                    .captured_pointer
                    .or_else(|| self.app.hit_test(position));

                let input = match btn_state {
                    ElementState::Pressed => InputEvent::PointerDown {
                        position,
                        button,
                        target,
                    },
                    ElementState::Released => InputEvent::PointerUp {
                        position,
                        button,
                        target,
                    },
                };
                self.dispatch(input, Some(event_loop));
                self.update_cursor_icon();
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let (delta_x, delta_y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x as f64 * 40.0, y as f64 * 40.0),
                    MouseScrollDelta::PixelDelta(pos) => {
                        let logical = pos.to_logical::<f64>(scale);
                        (logical.x, logical.y)
                    }
                };
                let target = self.app.hit_test(host.cursor);
                self.dispatch(
                    InputEvent::PointerWheel {
                        delta_x,
                        delta_y,
                        target,
                    },
                    Some(event_loop),
                );
            }

            WindowEvent::HoveredFile(path) => {
                self.dispatch(
                    InputEvent::FileHovered(path.to_string_lossy().into_owned()),
                    Some(event_loop),
                );
            }

            WindowEvent::HoveredFileCancelled => {
                self.dispatch(InputEvent::FileHoverCancelled, Some(event_loop));
            }

            WindowEvent::DroppedFile(path) => {
                self.dispatch(
                    InputEvent::FileDropped(path.to_string_lossy().into_owned()),
                    Some(event_loop),
                );
            }

            WindowEvent::Ime(ime) => match ime {
                Ime::Preedit(text, _) => {
                    self.dispatch(InputEvent::ImePreedit { text }, Some(event_loop));
                }
                Ime::Commit(text) => {
                    self.dispatch(InputEvent::ImeCommit(text), Some(event_loop));
                }
                _ => {}
            },

            WindowEvent::KeyboardInput { event, .. } => {
                let key = translate_key(&event.logical_key);
                let modifiers = host.modifiers;
                if event.state == ElementState::Pressed
                    && !modifiers.alt
                    && (modifiers.ctrl || modifiers.meta)
                    && matches!(&key, Key::Character(s) if s.eq_ignore_ascii_case("v"))
                    && let Some(text) = host.clipboard.get_text()
                {
                    host.cx.last_clipboard = Some(text.clone());
                    self.dispatch(InputEvent::ClipboardPaste(text), Some(event_loop));
                    return;
                }

                let input = match event.state {
                    ElementState::Pressed => InputEvent::KeyDown {
                        key,
                        repeat: event.repeat,
                        modifiers,
                    },
                    ElementState::Released => InputEvent::KeyUp { key },
                };
                self.dispatch(input, Some(event_loop));
            }

            WindowEvent::RedrawRequested => {
                self.render();
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let expired: Vec<TimerId> = match self.host.as_mut() {
            Some(host) => {
                let now_ms = host.started_at.elapsed().as_millis() as u64;
                host.cx.now = Timestamp(now_ms);
                let due: Vec<TimerId> = host
                    .cx
                    .timers
                    .iter()
                    .filter_map(|(&id, &deadline)| (deadline <= now_ms).then_some(id))
                    .collect();
                for id in &due {
                    host.cx.timers.remove(id);
                }
                due
            }
            None => Vec::new(),
        };

        for id in expired {
            self.dispatch(InputEvent::TimerFired(id), Some(event_loop));
        }

        let next_deadline = self.host.as_ref().and_then(|host| {
            host.cx
                .timers
                .values()
                .min()
                .map(|&ms| host.started_at + Duration::from_millis(ms))
        });

        match next_deadline {
            Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

fn to_winit_cursor(icon: UiCursorIcon) -> WinitCursorIcon {
    match icon {
        UiCursorIcon::Default => WinitCursorIcon::Default,
        UiCursorIcon::Pointer => WinitCursorIcon::Pointer,
        UiCursorIcon::Text => WinitCursorIcon::Text,
        UiCursorIcon::Crosshair => WinitCursorIcon::Crosshair,
        UiCursorIcon::Move => WinitCursorIcon::Move,
        UiCursorIcon::NotAllowed => WinitCursorIcon::NotAllowed,
        UiCursorIcon::Wait => WinitCursorIcon::Wait,
        UiCursorIcon::Progress => WinitCursorIcon::Progress,
        UiCursorIcon::Grab => WinitCursorIcon::Grab,
        UiCursorIcon::Grabbing => WinitCursorIcon::Grabbing,
        UiCursorIcon::ColResize => WinitCursorIcon::ColResize,
        UiCursorIcon::RowResize => WinitCursorIcon::RowResize,
        UiCursorIcon::EwResize => WinitCursorIcon::EwResize,
        UiCursorIcon::NsResize => WinitCursorIcon::NsResize,
        UiCursorIcon::NeswResize => WinitCursorIcon::NeswResize,
        UiCursorIcon::NwseResize => WinitCursorIcon::NwseResize,
        UiCursorIcon::ZoomIn => WinitCursorIcon::ZoomIn,
        UiCursorIcon::ZoomOut => WinitCursorIcon::ZoomOut,
        UiCursorIcon::Copy => WinitCursorIcon::Copy,
        UiCursorIcon::Alias => WinitCursorIcon::Alias,
        UiCursorIcon::Help => WinitCursorIcon::Help,
        _ => WinitCursorIcon::Default,
    }
}

fn translate_key(key: &WinitKey) -> Key {
    match key {
        WinitKey::Named(NamedKey::ArrowLeft) => Key::ArrowLeft,
        WinitKey::Named(NamedKey::ArrowRight) => Key::ArrowRight,
        WinitKey::Named(NamedKey::ArrowUp) => Key::ArrowUp,
        WinitKey::Named(NamedKey::ArrowDown) => Key::ArrowDown,
        WinitKey::Named(NamedKey::Home) => Key::Home,
        WinitKey::Named(NamedKey::End) => Key::End,
        WinitKey::Named(NamedKey::PageUp) => Key::PageUp,
        WinitKey::Named(NamedKey::PageDown) => Key::PageDown,
        WinitKey::Named(NamedKey::Backspace) => Key::Backspace,
        WinitKey::Named(NamedKey::Delete) => Key::Delete,
        WinitKey::Named(NamedKey::Enter) => Key::Enter,
        WinitKey::Named(NamedKey::Space) => Key::Space,
        WinitKey::Named(NamedKey::Escape) => Key::Escape,
        WinitKey::Named(NamedKey::Tab) => Key::Tab,
        WinitKey::Named(NamedKey::F11) => Key::F11,
        WinitKey::Named(NamedKey::F12) => Key::F12,
        WinitKey::Character(s) if s == " " => Key::Space,
        WinitKey::Character(s) => Key::Character(s.to_string()),
        _ => Key::Other,
    }
}

/// Khởi chạy ứng dụng với chế độ chọn backend tự động (`RendererPreference::Auto`: ưu tiên GPU,
/// tự động fallback xuống CPU software nếu máy không có GPU).
pub fn run<A: App + 'static>(config: WindowConfig, app: A) {
    run_with_renderer(config, RendererPreference::Auto, app);
}

/// Khởi chạy ứng dụng với tùy chọn backend đồ họa tường minh (`Auto` / `Gpu` / `Software`).
pub fn run_with_renderer<A: App + 'static>(
    config: WindowConfig,
    renderer: RendererPreference,
    app: A,
) {
    let event_loop = EventLoop::<RuntimeEvent>::with_user_event()
        .build()
        .expect("Không thể khởi tạo EventLoop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let proxy = event_loop.create_proxy();
    let mut host = RuntimeHost::new(config, renderer, proxy, app);
    event_loop.run_app(&mut host).expect("Lỗi chạy event loop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_cx_applies_pointer_timer_and_redraw_effects() {
        let mut cx = RuntimeCx::new(Size {
            width: 800.0,
            height: 600.0,
        });
        cx.now = Timestamp(100);

        cx.apply_effects(&[
            Effect::CapturePointer(NodeId(4)),
            Effect::ScheduleTimer {
                id: TimerId(1),
                delay_ms: 500,
            },
            Effect::RequestRedraw,
        ]);

        assert!(cx.is_pointer_captured());
        assert_eq!(cx.timers.get(&TimerId(1)), Some(&600));
        assert!(cx.needs_redraw);

        cx.apply_effects(&[Effect::ReleasePointer(NodeId(99))]);
        assert!(cx.is_pointer_captured());

        cx.apply_effects(&[
            Effect::ReleasePointer(NodeId(4)),
            Effect::CancelTimer(TimerId(1)),
        ]);
        assert!(!cx.is_pointer_captured());
        assert!(cx.timers.is_empty());
    }
}
