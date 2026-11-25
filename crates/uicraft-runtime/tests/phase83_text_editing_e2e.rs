//! Kiểm định E2E Wave 8 — Pha 8.3:
//! - Nhấp nháy con trỏ (Caret Blink) chỉ đánh bẩn đúng dải ~2px của con trỏ (< 0.15% màn hình!)
//!   và khớp **100.00% bit-for-bit** trên cả **CPU (`SoftwareRenderer`)** lẫn **GPU (`GpuOffscreenRenderer`)**!
//! - Vẽ tích hợp **Selection Highlight đa dòng**, **IME Preedit Underline** và phát **`Effect::SetImeCursorArea`**
//!   vào `RuntimeCx`.
//! - Tương tác chuột thật (`TextEngine::index_for_point` → `TextArea::pointer_down_at_index` /
//!   `pointer_move_to_index` / double-click / triple-click) + Auto-Scroll Caret (`ensure_caret_visible_in`).

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, Rect, Size, TimerId,
    Timestamp,
};
use uicraft_primitives::TextArea;
use uicraft_runtime::{
    App, Color, DamageReport, DamageTracker, FontFamily, PaintCx, RuntimeCx, Scene, TestHarness,
    TextAlign, TextEditPaintStyle, TextEngine, TextStyle, paint_text_editor,
};

const EDITOR_VIEWPORT: Rect = Rect {
    x: 24.0,
    y: 24.0,
    width: 552.0,
    height: 352.0,
};

fn edit_paint_style() -> TextEditPaintStyle {
    TextEditPaintStyle::new(
        TextStyle::new(15.0, (248, 250, 252)).family(FontFamily::Monospace),
        Color::from_rgba8(59, 130, 246, 120),
        Color::from_rgb8(56, 189, 248),
    )
    .with_preedit((250, 204, 21), Some(Color::from_rgba8(250, 204, 21, 45)))
}

fn build_editor_scene_in(
    engine: &mut TextEngine,
    editor: &TextArea,
    viewport: Rect,
) -> (Scene, Rect) {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 600.0,
            height: 400.0,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);
    cx.fill_rounded_rect(
        Rect {
            x: viewport.x - 8.0,
            y: viewport.y - 8.0,
            width: viewport.width + 16.0,
            height: viewport.height + 16.0,
        },
        10.0,
        Color::from_rgb8(24, 34, 54),
    );
    let caret_screen = paint_text_editor(
        &mut cx,
        engine,
        viewport,
        editor.text(),
        editor.cursor(),
        editor.selection_range(),
        editor.preedit(),
        editor.is_caret_visible(),
        editor.scroll_offset(),
        TextAlign::Left,
        edit_paint_style(),
        1.0,
    );
    (scene, caret_screen)
}

fn build_editor_scene(engine: &mut TextEngine, editor: &TextArea) -> (Scene, Rect) {
    build_editor_scene_in(engine, editor, EDITOR_VIEWPORT)
}

#[test]
fn caret_blink_damages_only_tiny_2px_caret_strip_and_matches_full_on_cpu_and_gpu() {
    let mut engine = TextEngine::new();
    let mut editor = TextArea::multiline(
        NodeId(100),
        "fn main() {\n    println!(\"Xin chào Native Rust UI 🇻🇳!\");\n    let family = \"👨‍👩‍👧‍👦\";\n}",
        PlatformProfile::WindowsLinux,
    )
    .with_blink_timer(TimerId(83), 530);
    editor.set_focused(true);

    let (scene_on, caret_rect) = build_editor_scene(&mut engine, &editor);
    assert!(editor.is_caret_visible());
    assert_eq!(caret_rect.width, 2.0);

    // Đảo trạng thái blink sang tắt (caret ẩn đi)
    let _ = editor.handle_event(&InputEvent::TimerFired(TimerId(83)), Timestamp(530));
    assert!(!editor.is_caret_visible());
    let (scene_off, _) = build_editor_scene(&mut engine, &editor);

    // 1. Kiểm chứng Exact Pixel Damage chỉ đánh bẩn đúng vùng ~2px của con trỏ (< 0.15% màn hình 600×400!)
    let mut tracker = DamageTracker::new();
    let d1 = tracker.diff_and_commit(&scene_on, 600, 400, 1.0);
    assert!(d1.is_full());

    let d2 = tracker.diff_and_commit(&scene_off, 600, 400, 1.0);
    let DamageReport::Partial(ref rects) = d2 else {
        panic!("Nhấp nháy con trỏ phải tạo DamageReport::Partial, thực tế: {d2:?}");
    };
    assert_eq!(rects.len(), 1);
    let damaged_area = rects[0].area();
    assert!(
        damaged_area <= 320,
        "Nhấp nháy con trỏ chỉ được đánh bẩn dải 2px của caret (<= 320 px²), thực tế: {damaged_area} px² ({:?})",
        rects[0]
    );

    // 2. CPU Partial Damage vs Full Redraw: 100.00% bit-for-bit!
    #[cfg(feature = "software")]
    {
        let mut partial_cpu = uicraft_runtime::SoftwareRenderer::new(600, 400).expect("sw");
        let mut full_cpu = uicraft_runtime::SoftwareRenderer::new(600, 400).expect("sw");

        partial_cpu.render_scene_damaged(&scene_on, &d1, &mut engine, 1.0);
        partial_cpu.render_scene_damaged(&scene_off, &d2, &mut engine, 1.0);
        full_cpu.render_scene(&scene_off, &mut engine, 1.0);

        assert_eq!(
            partial_cpu.pixmap().data(),
            full_cpu.pixmap().data(),
            "CPU Caret Blink Partial Damage phải khớp 100.00% bit-for-bit với Full Redraw!"
        );
    }

    // 3. GPU Partial Damage vs Full Redraw: 100.00% bit-for-bit!
    #[cfg(feature = "gpu")]
    if let (Ok(mut partial_gpu), Ok(mut full_gpu)) = (
        uicraft_runtime::GpuOffscreenRenderer::try_new(600, 400),
        uicraft_runtime::GpuOffscreenRenderer::try_new(600, 400),
    ) {
        let _ = partial_gpu.render_scene_damaged(&scene_on, &d1, &mut engine, 1.0);
        let _ = partial_gpu.render_scene_damaged(&scene_off, &d2, &mut engine, 1.0);
        let partial_px = partial_gpu.readback_rgba();

        full_gpu.render_scene(&scene_off, &mut engine, 1.0);
        let full_px = full_gpu.readback_rgba();

        assert_eq!(
            partial_px, full_px,
            "GPU Caret Blink Partial Damage phải khớp 100.00% bit-for-bit với Full Redraw!"
        );
    }
}

#[test]
fn pointer_selection_ime_preedit_underline_and_partial_damage_pixel_exact() {
    let mut engine = TextEngine::new();
    let mut editor = TextArea::multiline(
        NodeId(101),
        "hello_world rust\nTiếng Việt rất mượt\nDòng thứ ba",
        PlatformProfile::WindowsLinux,
    );
    let style = edit_paint_style().text_style;

    let input_box = Rect {
        x: 24.0,
        y: 24.0,
        width: 340.0,
        height: 110.0,
    };

    // 1. Hit-test tọa độ chuột thực -> double-click chọn từ "hello_world"
    let caret_at_3 =
        engine.caret_rect_for_index(input_box, editor.text(), style, TextAlign::Left, 3, 1.0);
    let click_pt = Point {
        x: caret_at_3.x + 1.0,
        y: caret_at_3.y + caret_at_3.height * 0.5,
    };
    let hit_idx = engine.index_for_point(
        input_box,
        editor.text(),
        style,
        TextAlign::Left,
        click_pt,
        1.0,
    );
    let _ = editor.pointer_down_at_index(hit_idx, click_pt, false, Timestamp(100));
    let _ = editor.pointer_up();
    let _ = editor.pointer_down_at_index(hit_idx, click_pt, false, Timestamp(220));
    let _ = editor.pointer_up();
    assert_eq!(editor.selected_text(), "hello_world");

    let (scene_sel, _) = build_editor_scene_in(&mut engine, &editor, input_box);

    // 2. Bắt đầu gõ IME preedit ("Vieejt") ngay trên vùng chọn / con trỏ
    let _ = editor.handle_event(
        &InputEvent::ImePreedit {
            text: "Vieejt".into(),
        },
        Timestamp(300),
    );
    let (scene_ime, ime_caret) = build_editor_scene_in(&mut engine, &editor, input_box);
    assert!(ime_caret.x >= input_box.x);
    assert!(ime_caret.height > 10.0);

    let mut tracker = DamageTracker::new();
    let d1 = tracker.diff_and_commit(&scene_sel, 600, 400, 1.0);
    let d2 = tracker.diff_and_commit(&scene_ime, 600, 400, 1.0);
    assert!(d2.partial_rects().is_some());

    #[cfg(feature = "software")]
    {
        let mut p_cpu = uicraft_runtime::SoftwareRenderer::new(600, 400).expect("sw");
        let mut f_cpu = uicraft_runtime::SoftwareRenderer::new(600, 400).expect("sw");
        p_cpu.render_scene_damaged(&scene_sel, &d1, &mut engine, 1.0);
        p_cpu.render_scene_damaged(&scene_ime, &d2, &mut engine, 1.0);
        f_cpu.render_scene(&scene_ime, &mut engine, 1.0);
        assert_eq!(p_cpu.pixmap().data(), f_cpu.pixmap().data());
    }

    #[cfg(feature = "gpu")]
    if let (Ok(mut p_gpu), Ok(mut f_gpu)) = (
        uicraft_runtime::GpuOffscreenRenderer::try_new(600, 400),
        uicraft_runtime::GpuOffscreenRenderer::try_new(600, 400),
    ) {
        let _ = p_gpu.render_scene_damaged(&scene_sel, &d1, &mut engine, 1.0);
        let _ = p_gpu.render_scene_damaged(&scene_ime, &d2, &mut engine, 1.0);
        let p_px = p_gpu.readback_rgba();
        f_gpu.render_scene(&scene_ime, &mut engine, 1.0);
        let f_px = f_gpu.readback_rgba();
        assert_eq!(p_px, f_px);
    }
}

struct MiniEditorApp {
    editor: TextArea,
    engine: TextEngine,
    rect: Rect,
}

impl App for MiniEditorApp {
    fn layout(&mut self, _viewport: Size) {}

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.rect.contains(point).then_some(self.editor.id())
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        let mut eff = self.editor.handle_event(&event, cx.now());
        // Tự cuộn giữ caret trong khung nhìn + đẩy Effect::SetImeCursorArea cho OS!
        let style = edit_paint_style().text_style;
        let local_caret = self.engine.caret_rect_for_index(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1200.0,
                height: 600.0,
            },
            self.editor.text(),
            style,
            TextAlign::Left,
            self.editor.cursor(),
            1.0,
        );
        eff.extend(self.editor.ensure_caret_visible_in(
            local_caret,
            Size {
                width: self.rect.width,
                height: self.rect.height,
            },
            8.0,
        ));
        let scroll = self.editor.scroll_offset();
        eff.push(Effect::SetImeCursorArea(Rect {
            x: self.rect.x + local_caret.x - scroll.x,
            y: self.rect.y + local_caret.y - scroll.y,
            width: local_caret.width,
            height: local_caret.height,
        }));
        cx.apply_effects(&eff);
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        let _ = paint_text_editor(
            cx,
            &mut self.engine,
            self.rect,
            self.editor.text(),
            self.editor.cursor(),
            self.editor.selection_range(),
            self.editor.preedit(),
            self.editor.is_caret_visible(),
            self.editor.scroll_offset(),
            TextAlign::Left,
            edit_paint_style(),
            1.0,
        );
    }
}

#[test]
fn runtime_cx_receives_set_ime_cursor_area_and_auto_scrolls_caret_on_narrow_viewport() {
    let app = MiniEditorApp {
        editor: TextArea::single_line(NodeId(500), "", PlatformProfile::WindowsLinux),
        engine: TextEngine::new(),
        rect: Rect {
            x: 20.0,
            y: 30.0,
            width: 120.0,
            height: 36.0,
        },
    };
    let mut harness = TestHarness::new(
        app,
        Size {
            width: 300.0,
            height: 200.0,
        },
    );

    // Click vào ô nhập liệu để focus
    harness.click_at(Point { x: 40.0, y: 45.0 });
    // Gõ chuỗi dài hơn 120px để kích hoạt Auto-Scroll ngang + cập nhật IME Cursor Area
    harness.send_ime_commit("Chuỗi tiếng Việt dài vượt khung nhìn 120px 🇻🇳");

    let scroll = harness.app().editor.scroll_offset();
    assert!(
        scroll.x > 50.0,
        "Auto-scroll ngang phải dịch khung nhìn theo con trỏ: scroll={scroll:?}"
    );
    let ime_area = harness
        .cx()
        .ime_cursor_area()
        .expect("RuntimeCx phải nhận Effect::SetImeCursorArea");
    assert!(
        ime_area.x >= 20.0 && ime_area.x <= 140.0,
        "Vùng gợi ý IME phải nằm ngay trong khung nhìn ô nhập liệu sau khi auto-scroll: {ime_area:?}"
    );

    // Nhấn Ctrl+Home -> quay về đầu chuỗi và tự auto-scroll ngược về 0.0!
    harness.press_key_with(
        Key::Home,
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    assert_eq!(harness.app().editor.cursor(), 0);
    assert_eq!(harness.app().editor.scroll_offset().x, 0.0);
}
