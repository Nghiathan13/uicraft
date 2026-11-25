//! Kiểm thử tích hợp Pha B — OS Bridge & Clean Window Abstraction:
//! 1. `CursorIcon` độc lập khỏi `winit` (0 rò rỉ kiểu backend).
//! 2. `WindowConfig` builder (custom titlebar `decorations: false`, min/max size, transparent, maximized, always_on_top).
//! 3. `RuntimeCx` window commands (`set_title`, `drag_window`, `set_minimized`, `set_maximized`, `request_close`).
//! 4. OS Clipboard round-trip (`Effect::CopyToClipboard` → `RuntimeCx` → `trigger_paste` → `TextInput`).
//! 5. Multi-thread async wakeup qua `EventProxy` (`std::thread::spawn` + `mpsc::channel` → `InputEvent::UserWakeup`).
//! 6. OS File Drag & Drop (`FileHovered` / `FileHoverCancelled` / `FileDropped` → `FileDropZone`).

use std::sync::mpsc;

use uicraft_behaviors::{
    CursorIcon, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, Size,
};
use uicraft_primitives::{DroppedFile, FileDropZone, TextInput};
use uicraft_runtime::{
    App, EventProxy, PaintCx, RuntimeCx, TestHarness, WindowCommand, WindowConfig,
};

const ID_SRC_INPUT: NodeId = NodeId(10);
const ID_DST_INPUT: NodeId = NodeId(11);
const ID_DROP_ZONE: NodeId = NodeId(12);
const ID_DROP_TRIGGER: NodeId = NodeId(13);

struct OsBridgeApp {
    src: TextInput,
    dst: TextInput,
    drop_zone: FileDropZone,
    focused: NodeId,
    proxy: Option<EventProxy>,
    rx: mpsc::Receiver<String>,
    tx: Option<mpsc::Sender<String>>,
    received_messages: Vec<(u64, String)>,
    hovered_paths: Vec<String>,
    hover_cancelled_count: usize,
}

impl OsBridgeApp {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let mut src = TextInput::single_line(
            ID_SRC_INPUT,
            "UICraft OS Bridge",
            PlatformProfile::WindowsLinux,
        );
        let _ = src.set_focused(true);
        let dst = TextInput::single_line(ID_DST_INPUT, "", PlatformProfile::WindowsLinux);
        let drop_zone = FileDropZone::new(ID_DROP_ZONE, ID_DROP_TRIGGER, 1_000)
            .with_accept_extensions(["rs", "toml"])
            .with_max_files(4);
        Self {
            src,
            dst,
            drop_zone,
            focused: ID_SRC_INPUT,
            proxy: None,
            rx,
            tx: Some(tx),
            received_messages: Vec::new(),
            hovered_paths: Vec::new(),
            hover_cancelled_count: 0,
        }
    }

    fn focus(&mut self, id: NodeId) {
        self.focused = id;
        let _ = self.src.set_focused(id == ID_SRC_INPUT);
        let _ = self.dst.set_focused(id == ID_DST_INPUT);
    }

    fn spawn_worker(&mut self, tag: u64, payload: &'static str) -> std::thread::JoinHandle<()> {
        let proxy = self.proxy.clone().expect("on_init must provide EventProxy");
        let tx = self.tx.as_ref().expect("sender").clone();
        std::thread::spawn(move || {
            tx.send(payload.to_string()).expect("send payload");
            assert!(proxy.wake(tag));
            assert!(proxy.request_redraw());
        })
    }
}

impl App for OsBridgeApp {
    fn on_init(&mut self, cx: &mut RuntimeCx) {
        self.proxy = cx.event_proxy();
        cx.set_title("UICraft Custom Titlebar");
    }

    fn layout(&mut self, _viewport: Size) {}

    fn hit_test(&self, _point: Point) -> Option<NodeId> {
        Some(self.focused)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        match hovered {
            Some(ID_SRC_INPUT | ID_DST_INPUT) => CursorIcon::Text,
            Some(ID_DROP_ZONE) => CursorIcon::Copy,
            _ => CursorIcon::Default,
        }
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        match &event {
            InputEvent::UserWakeup(tag) => {
                while let Ok(msg) = self.rx.try_recv() {
                    self.received_messages.push((*tag, msg));
                }
                cx.request_redraw();
            }
            InputEvent::FileHovered(path) => {
                self.hovered_paths.push(path.clone());
                self.drop_zone.set_drag_over(true);
            }
            InputEvent::FileHoverCancelled => {
                self.hover_cancelled_count += 1;
                self.drop_zone.set_drag_over(false);
            }
            InputEvent::FileDropped(path) => {
                self.drop_zone.set_drag_over(false);
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                let _ = self
                    .drop_zone
                    .drop_files(vec![DroppedFile::new(name, "text/plain", 128)]);
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } => {
                cx.drag_window();
                cx.set_maximized(true);
                cx.set_minimized(false);
                cx.request_close();
            }
            _ => {}
        }

        let eff = if self.focused == ID_SRC_INPUT {
            self.src.handle_event(&event, cx.now())
        } else {
            self.dst.handle_event(&event, cx.now())
        };
        cx.apply_effects(&eff);
    }

    fn paint(&mut self, _cx: &mut PaintCx) {}
}

#[test]
fn window_config_builders_and_commands_work_cleanly() {
    let cfg = WindowConfig::new("Frameless App", 1024.0, 640.0)
        .with_min_size(640.0, 400.0)
        .with_max_size(1920.0, 1080.0)
        .with_resizable(true)
        .with_decorations(false)
        .with_transparent(true)
        .with_maximized(false)
        .with_always_on_top(true);

    assert_eq!(cfg.title, "Frameless App");
    assert_eq!(
        cfg.min_size,
        Some(Size {
            width: 640.0,
            height: 400.0
        })
    );
    assert_eq!(
        cfg.max_size,
        Some(Size {
            width: 1920.0,
            height: 1080.0
        })
    );
    assert!(!cfg.decorations);
    assert!(cfg.transparent);
    assert!(cfg.always_on_top);

    let mut harness = TestHarness::new(
        OsBridgeApp::new(),
        Size {
            width: 800.0,
            height: 500.0,
        },
    );
    assert_eq!(harness.cx().window_title(), "UICraft Custom Titlebar");
    assert_eq!(
        harness.app().cursor_for(Some(ID_SRC_INPUT), false),
        CursorIcon::Text
    );
    assert_eq!(
        harness.app().cursor_for(Some(ID_DROP_ZONE), false),
        CursorIcon::Copy
    );

    harness.press_key(Key::Escape);
    assert!(harness.cx().is_maximized());
    assert!(!harness.cx().is_minimized());
    assert!(harness.cx().is_close_requested());

    let cmds = harness.cx_mut().take_window_commands();
    assert_eq!(
        cmds,
        vec![
            WindowCommand::SetTitle("UICraft Custom Titlebar".into()),
            WindowCommand::DragWindow,
            WindowCommand::SetMaximized(true),
            WindowCommand::SetMinimized(false),
            WindowCommand::Close,
        ]
    );
}

#[test]
fn clipboard_copy_effect_and_paste_round_trip() {
    let mut harness = TestHarness::new(
        OsBridgeApp::new(),
        Size {
            width: 800.0,
            height: 500.0,
        },
    );

    // Select all (Ctrl+A) and Copy (Ctrl+C) in src TextInput -> emits Effect::CopyToClipboard
    let ctrl = Modifiers {
        ctrl: true,
        ..Default::default()
    };
    harness.press_key_with(Key::Character("a".into()), ctrl);
    harness.press_key_with(Key::Character("c".into()), ctrl);
    assert_eq!(harness.clipboard_text(), Some("UICraft OS Bridge"));

    // Focus destination TextInput and trigger paste from Runtime clipboard
    harness.app_mut().focus(ID_DST_INPUT);
    harness.trigger_paste();
    assert_eq!(harness.app().dst.text(), "UICraft OS Bridge");
}

#[test]
fn background_thread_wakes_ui_via_event_proxy() {
    let mut harness = TestHarness::new(
        OsBridgeApp::new(),
        Size {
            width: 800.0,
            height: 500.0,
        },
    );

    let handle = harness
        .app_mut()
        .spawn_worker(777, "LLM token chunk #1 ready");
    handle.join().expect("worker thread joined");

    let drained = harness.drain_wakeups();
    assert_eq!(drained, 1);
    assert_eq!(
        harness.app().received_messages,
        vec![(777, "LLM token chunk #1 ready".to_string())]
    );
}

#[test]
fn os_file_drag_and_drop_drives_file_drop_zone() {
    let mut harness = TestHarness::new(
        OsBridgeApp::new(),
        Size {
            width: 800.0,
            height: 500.0,
        },
    );

    harness.hover_file("/tmp/main.rs");
    assert!(harness.app().drop_zone.is_drag_over());
    assert_eq!(harness.app().hovered_paths, vec!["/tmp/main.rs"]);

    harness.cancel_file_hover();
    assert!(!harness.app().drop_zone.is_drag_over());
    assert_eq!(harness.app().hover_cancelled_count, 1);

    // Drop one accepted (.rs) and one rejected (.png) file
    harness.drop_file("/workspace/src/lib.rs");
    harness.drop_file("/workspace/logo.png");
    assert_eq!(harness.app().drop_zone.accepted().len(), 1);
    assert_eq!(harness.app().drop_zone.accepted()[0].file.name, "lib.rs");
    assert_eq!(harness.app().drop_zone.last_rejected().len(), 1);
}
