//! Contract Tests: Text, History, Shortcuts, NumberSpin, FormField & Color2D.

mod common;

use common::{assert_has_effect, assert_no_effects, mods_ctrl, mods_meta, mods_none, mods_shift};
use uicraft_behaviors::{
    Color2D, Effect, FormField, History, HsvColor, Key, KeyChord, NodeId, NumberSpin,
    PlatformProfile, Point, PointerButton, Rect, ShortcutBinding, ShortcutId, ShortcutRegistry,
    TextBuffer, TimerId, Timestamp,
};

#[test]
fn text_buffer_multiline_home_end_and_delete_word_contract() {
    let mut buf = TextBuffer::new(NodeId(1), "dòng một\ndòng hai", true);

    // Home trên dòng 2 -> nhảy về đầu dòng 2 ("dòng hai"), không về 0!
    buf.move_home(false);
    buf.insert_text("-> ", Timestamp(10));
    assert_eq!(buf.text(), "dòng một\n-> dòng hai");

    // End trên dòng 2 -> cuối dòng 2; Delete ở cuối -> no-op!
    buf.move_end(false);
    assert_no_effects(&buf.delete(false, Timestamp(20)));

    // Single-line tự lọc bỏ ký tự xuống dòng khi dán.
    let mut single = TextBuffer::new(NodeId(2), "", false);
    single.insert_text("a\nb\r\nc", Timestamp(10));
    assert_eq!(single.text(), "abc");
}

#[test]
fn history_exact_coalesce_boundary() {
    let mut h = History::new("a".to_string(), 10, 400);
    h.push("ab".into(), Timestamp(100));
    // Đúng 400ms (t=500): vẫn gộp vào bước "ab".
    h.push("abc".into(), Timestamp(500));
    assert_eq!(h.len(), 2);

    // Quá 400ms (t=901): tạo bước mới!
    h.push("abcd".into(), Timestamp(901));
    assert_eq!(h.len(), 3);
    assert_eq!(h.undo().map(String::as_str), Some("abc"));
    assert_eq!(h.undo().map(String::as_str), Some("a"));
}

#[test]
fn shortcuts_cross_platform_and_partial_mismatch_clears_buffer() {
    let mut win = ShortcutRegistry::new(PlatformProfile::WindowsLinux, TimerId(1));
    win.register(ShortcutBinding {
        id: ShortcutId(1),
        sequence: vec![KeyChord::primary(Key::Character("z".into())).with_shift()],
        allow_in_text_input: true,
    });
    win.register(ShortcutBinding {
        id: ShortcutId(2),
        sequence: vec![
            KeyChord::plain(Key::Character("g".into())),
            KeyChord::plain(Key::Character("d".into())),
        ],
        allow_in_text_input: false,
    });

    // Windows/Linux: Meta+Shift+Z không khớp, Ctrl+Shift+Z mới khớp!
    assert_no_effects(&win.handle_key_down(
        &Key::Character("z".into()),
        mods_shift_meta(),
        false,
        false,
        Timestamp(10),
    ));
    let mut ctrl_shift = mods_ctrl();
    ctrl_shift.shift = true;
    assert_has_effect(
        &win.handle_key_down(
            &Key::Character("z".into()),
            ctrl_shift,
            false,
            true,
            Timestamp(20),
        ),
        &Effect::ShortcutTriggered(ShortcutId(1)),
    );

    // Chuỗi 'g' -> 'x' (sai) -> 'd' không được kích hoạt ShortcutId(2).
    win.handle_key_down(
        &Key::Character("g".into()),
        mods_none(),
        false,
        false,
        Timestamp(100),
    );
    assert_no_effects(&win.handle_key_down(
        &Key::Character("x".into()),
        mods_none(),
        false,
        false,
        Timestamp(150),
    ));
    assert_no_effects(&win.handle_key_down(
        &Key::Character("d".into()),
        mods_none(),
        false,
        false,
        Timestamp(200),
    ));

    // Kiểm tra mods_meta/mods_shift helper.
    let _ = (mods_meta(), mods_shift());
}

fn mods_shift_meta() -> uicraft_behaviors::Modifiers {
    let mut m = mods_meta();
    m.shift = true;
    m
}

#[test]
fn number_spin_form_field_and_color_2d_contracts() {
    // NumberSpin từ chối NaN & Infinity an toàn.
    let mut spin = NumberSpin::new(NodeId(1), -10.0, 10.0, 0.25, 0.0).with_large_step(2.5);
    assert_no_effects(&spin.set_value(f64::NAN));
    assert_no_effects(&spin.set_value(f64::INFINITY));
    spin.decrement(true);
    assert_eq!(spin.formatted(), "-2.50");

    // FormField: chuỗi chỉ có khoảng trắng vẫn tính là rỗng khi required = true.
    let mut field = FormField::new(NodeId(2), true);
    assert!(!field.validate("   ", |_| Ok(())));
    field.mark_submitted();
    assert!(field.visible_error().is_some());
    field.reset();
    assert!(!field.is_dirty());
    assert!(!field.is_touched());
    assert!(field.visible_error().is_none());

    // Color2D + HsvColor wraparound h=360 == h=0 (#FF0000).
    assert_eq!(HsvColor::new(360.0, 1.0, 1.0, 1.0).to_hex(), "#FF0000");
    let area = Rect {
        x: 10.0,
        y: 10.0,
        width: 100.0,
        height: 100.0,
    };
    let mut c2d = Color2D::new(NodeId(3), HsvColor::new(0.0, 0.5, 0.5, 1.0));
    c2d.pointer_down(PointerButton::Primary, Point { x: -50.0, y: 999.0 }, area);
    assert_eq!(c2d.color().s, 0.0);
    assert_eq!(c2d.color().v, 0.0);
    assert_has_effect(&c2d.cancel(), &Effect::ReleasePointer(NodeId(3)));
}
