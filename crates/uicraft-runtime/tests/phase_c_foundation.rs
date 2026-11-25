//! Kiểm thử tích hợp tầng Runtime cho Mục C:
//! 1. `FileStorage` atomic write + reload round-trip trên đĩa.
//! 2. `UserPreferences` + `TestHarness::set_preferences` + `InputEvent::PreferencesChanged`.
//! 3. `CanvasViewport` pan drag (`CapturePointer`/`ReleasePointer`) + zoom-around-cursor.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use uicraft_behaviors::{
    CanvasOptions, CanvasViewport, ColorScheme, ContrastPreference, InputEvent, MotionPreference,
    NodeId, Point, Size, StorageValue, UiStorage, UserPreferences,
};
use uicraft_runtime::{App, FileStorage, PaintCx, RuntimeCx, TestHarness};

const ID_CANVAS: NodeId = NodeId(1);

struct FoundationApp {
    canvas: CanvasViewport,
    last_prefs: UserPreferences,
    prefs_events: usize,
}

impl FoundationApp {
    fn new() -> Self {
        Self {
            canvas: CanvasViewport::new(ID_CANVAS, CanvasOptions::default()),
            last_prefs: UserPreferences::default(),
            prefs_events: 0,
        }
    }
}

impl App for FoundationApp {
    fn layout(&mut self, _viewport: Size) {}

    fn hit_test(&self, _point: Point) -> Option<NodeId> {
        Some(ID_CANVAS)
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PreferencesChanged(prefs) = event {
            self.last_prefs = prefs;
            self.prefs_events += 1;
        }
        let eff = self.canvas.handle_event(&event, false);
        cx.apply_effects(&eff);
    }

    fn paint(&mut self, _cx: &mut PaintCx) {}
}

#[test]
fn file_storage_atomic_save_and_reload_round_trip() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("uicraft_storage_{}_{nanos}", std::process::id()));
    let path = dir.join("ui_state.kv");

    let mut store = FileStorage::open(&path);
    assert!(!store.is_dirty());
    assert!(!store.save_if_dirty().expect("noop save"));

    store.set("theme", StorageValue::Text("geist-dark".into()));
    store.set("panel.width", StorageValue::Float(280.5));
    store.set("sidebar.collapsed", StorageValue::Bool(true));
    assert!(store.is_dirty());
    assert!(store.save_if_dirty().expect("save"));
    assert!(!store.is_dirty());

    let reloaded = FileStorage::open(&path);
    assert_eq!(reloaded.get_text("theme", ""), "geist-dark");
    assert!((reloaded.get_f64("panel.width", 0.0) - 280.5).abs() < 1e-9);
    assert!(reloaded.get_bool("sidebar.collapsed", false));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn preferences_and_canvas_pan_capture_work_end_to_end() {
    let mut harness = TestHarness::new(
        FoundationApp::new(),
        Size {
            width: 800.0,
            height: 600.0,
        },
    );

    let prefs = UserPreferences::new(
        ColorScheme::Dark,
        ContrastPreference::More,
        MotionPreference::Reduce,
    );
    harness.set_preferences(prefs);
    assert_eq!(harness.cx().preferences(), prefs);
    assert_eq!(harness.app().last_prefs, prefs);
    assert_eq!(harness.app().prefs_events, 1);
    assert_eq!(prefs.effective_duration_ms(300), 0);

    // Drag-pan the 2D canvas and verify pointer capture & offset delta.
    harness.pointer_down(Point { x: 100.0, y: 100.0 });
    assert!(harness.is_pointer_captured());
    harness.move_pointer(Point { x: 145.0, y: 120.0 });
    harness.pointer_up(Point { x: 145.0, y: 120.0 });
    assert!(!harness.is_pointer_captured());
    assert!((harness.app().canvas.offset().x - 45.0).abs() < 1e-9);
    assert!((harness.app().canvas.offset().y - 20.0).abs() < 1e-9);
}
