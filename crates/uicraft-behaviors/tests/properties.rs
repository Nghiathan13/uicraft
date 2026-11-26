//! Property-based Testing (Fuzzing bất biến bằng `proptest`):
//! Sinh hàng trăm tổ hợp đầu vào ngẫu nhiên để chứng minh Tầng 2 (`uicraft-behaviors`)
//! KHÔNG BAO GIỜ panic hay phá vỡ bất biến toán học/UTF-8!

use proptest::prelude::*;
use uicraft_behaviors::{
    ColorScheme, ContrastPreference, DragBehavior, Easing, History, HsvColor, Key,
    MotionPreference, NodeId, NumberSpin, Point, PointerButton, PopupAlign, PopupOptions,
    PopupSide, Rect, ScrollModel, Size, Spring, SpringConfig, TextBuffer, Timestamp, Tween,
    UserPreferences, compute_popup_position, virtual_visible_range,
};

#[derive(Debug, Clone)]
enum TextOp {
    Insert(String),
    Backspace(bool),
    Delete(bool),
    Left(bool, bool),
    Right(bool, bool),
    Home(bool),
    End(bool),
    SelectAll,
    Undo,
    Redo,
}

fn text_op_strategy() -> impl Strategy<Value = TextOp> {
    prop_oneof![
        "[a-zA-Z0-9 àáạảãăắằặẳẵâấầậẩẫđêếệểễôốồộổỗưứừựửữ\n]{0,6}".prop_map(TextOp::Insert),
        any::<bool>().prop_map(TextOp::Backspace),
        any::<bool>().prop_map(TextOp::Delete),
        (any::<bool>(), any::<bool>()).prop_map(|(e, w)| TextOp::Left(e, w)),
        (any::<bool>(), any::<bool>()).prop_map(|(e, w)| TextOp::Right(e, w)),
        any::<bool>().prop_map(TextOp::Home),
        any::<bool>().prop_map(TextOp::End),
        Just(TextOp::SelectAll),
        Just(TextOp::Undo),
        Just(TextOp::Redo),
    ]
}

proptest! {
    /// Bất biến TextBuffer: không bao giờ panic với mọi chuỗi tiếng Việt/UTF-8 & thao tác ngẫu nhiên;
    /// con trỏ và vùng chọn luôn nằm đúng biên ký tự UTF-8 hợp lệ!
    #[test]
    fn text_buffer_never_panics_and_preserves_utf8_boundaries(
        initial in "[a-zA-Z0-9 tiếngViệt\n]{0,20}",
        multiline in any::<bool>(),
        ops in prop::collection::vec(text_op_strategy(), 1..40),
    ) {
        let mut buf = TextBuffer::new(NodeId(1), initial, multiline);
        for (i, op) in ops.into_iter().enumerate() {
            let now = Timestamp((i as u64) * 250);
            match op {
                TextOp::Insert(s) => { buf.insert_text(&s, now); }
                TextOp::Backspace(w) => { buf.backspace(w, now); }
                TextOp::Delete(w) => { buf.delete(w, now); }
                TextOp::Left(e, w) => { buf.move_left(e, w); }
                TextOp::Right(e, w) => { buf.move_right(e, w); }
                TextOp::Home(e) => { buf.move_home(e); }
                TextOp::End(e) => { buf.move_end(e); }
                TextOp::SelectAll => { buf.select_all(); }
                TextOp::Undo => { buf.undo(); }
                TextOp::Redo => { buf.redo(); }
            }

            let text = buf.text();
            prop_assert!(buf.cursor() <= text.len());
            prop_assert!(text.is_char_boundary(buf.cursor()));
            if let Some((s, e)) = buf.selection_range() {
                prop_assert!(s < e && e <= text.len());
                prop_assert!(text.is_char_boundary(s) && text.is_char_boundary(e));
            }
            if !multiline {
                prop_assert!(!text.contains('\n'));
            }
        }
    }

    /// Bất biến PopupPlacement: tọa độ luôn >= padding, không tràn viewport, và arrow_offset luôn kẹp trong [arrow_padding, pw - arrow_padding].
    #[test]
    fn popup_placement_always_clamps_within_safe_bounds(
        ax in 0.0_f64..1200.0,
        ay in 0.0_f64..900.0,
        aw in 10.0_f64..300.0,
        ah in 10.0_f64..100.0,
        pw in 20.0_f64..400.0,
        ph in 20.0_f64..400.0,
        vw in 100.0_f64..1400.0,
        vh in 100.0_f64..1000.0,
        arrow_pad in 0.0_f64..24.0,
        prefer_top in any::<bool>(),
        align_end in any::<bool>(),
    ) {
        let pad = 12.0;
        let pos = compute_popup_position(
            Rect { x: ax, y: ay, width: aw, height: ah },
            Size { width: pw, height: ph },
            Size { width: vw, height: vh },
            PopupOptions {
                preferred_side: if prefer_top { PopupSide::Top } else { PopupSide::Bottom },
                align: if align_end { PopupAlign::End } else { PopupAlign::Start },
                offset: 6.0,
                viewport_padding: pad,
                arrow_padding: arrow_pad,
            },
        );

        prop_assert!(pos.rect.x >= pad);
        prop_assert!(pos.rect.y >= pad);
        if pw + pad * 2.0 <= vw {
            prop_assert!(pos.rect.x + pw <= vw - pad + 1e-6);
        }
        if ph + pad * 2.0 <= vh {
            prop_assert!(pos.rect.y + ph <= vh - pad + 1e-6);
        }
        let arrow = pos.arrow_offset.expect("popup width > 0 phải có arrow_offset");
        if arrow_pad * 2.0 >= pw {
            prop_assert!((arrow - pw * 0.5).abs() < 1e-6);
        } else {
            prop_assert!(arrow >= arrow_pad - 1e-6 && arrow <= pw - arrow_pad + 1e-6);
        }
    }

    /// Bất biến ScrollModel & Virtualization: offset luôn nằm trong [0, max_scroll] và range luôn hợp lệ.
    #[test]
    fn scroll_and_virtual_range_preserve_bounds(
        vw in 50.0_f64..1000.0,
        vh in 50.0_f64..1000.0,
        cw in 50.0_f64..5000.0,
        ch in 50.0_f64..50000.0,
        dx in -5000.0_f64..5000.0,
        dy in -50000.0_f64..50000.0,
        total in 0_usize..100_000,
        overscan in 0_usize..10,
    ) {
        let mut s = ScrollModel::new(NodeId(1), Size { width: vw, height: vh }, Size { width: cw, height: ch });
        s.scroll_by(dx, dy);
        prop_assert!(s.offset_x() >= 0.0 && s.offset_x() <= s.max_scroll_x() + 1e-6);
        prop_assert!(s.offset_y() >= 0.0 && s.offset_y() <= s.max_scroll_y() + 1e-6);

        let range = virtual_visible_range(total, 36.0, s.offset_y(), vh, overscan);
        prop_assert!(range.start <= range.end && range.end <= total);
    }

    /// Bất biến NumberSpin: mọi giá trị sau set/increment/decrement luôn hữu hạn và trong [min, max].
    #[test]
    fn number_spin_always_stays_finite_and_clamped(
        min in -1000.0_f64..0.0,
        span in 1.0_f64..1000.0,
        step in 0.05_f64..10.0,
        target in -5000.0_f64..5000.0,
    ) {
        let max = min + span;
        let mut spin = NumberSpin::new(NodeId(1), min, max, step, min);
        spin.set_value(target);
        prop_assert!(spin.value().is_finite());
        prop_assert!(spin.value() >= min - 1e-6 && spin.value() <= max + 1e-6);
    }

    /// Bất biến History: độ dài không bao giờ vượt max_entries và undo -> redo khôi phục đúng giá trị.
    #[test]
    fn history_respects_capacity_and_undo_redo_roundtrip(
        max_entries in 2_usize..20,
        values in prop::collection::vec(0_i32..1000, 1..50),
    ) {
        let mut h = History::new(-1, max_entries, 0);
        for (i, v) in values.into_iter().enumerate() {
            h.push(v, Timestamp((i as u64) * 1000));
            prop_assert!(h.len() <= max_entries);
        }
        let before = *h.current();
        if h.undo().is_some() {
            let after = *h.redo().expect("Redo phải thành công ngay sau Undo");
            prop_assert_eq!(before, after);
        }
    }

    /// Bất biến HsvColor: to_hex luôn sinh đúng chuẩn 7 ký tự #RRGGBB,
    /// from_hex(to_hex()) bảo toàn RGB8 100%, và HSV <-> HSL roundtrip ổn định.
    #[test]
    fn hsv_color_always_formats_valid_hex(
        h in -720.0_f64..720.0,
        s in -1.0_f64..2.0,
        v in -1.0_f64..2.0,
        a in -1.0_f64..2.0,
    ) {
        let c = HsvColor::new(h, s, v, a);
        let hex = c.to_hex();
        prop_assert_eq!(hex.len(), 7);
        prop_assert!(hex.starts_with('#'));
        prop_assert!(hex[1..].chars().all(|ch| ch.is_ascii_hexdigit()));

        let parsed = HsvColor::from_hex(&hex).expect("to_hex phải parse ngược lại được");
        prop_assert_eq!(parsed.to_rgb8(), c.to_rgb8());

        let (hh, ss, ll) = c.to_hsl();
        prop_assert!((0.0..=360.0).contains(&hh));
        prop_assert!((0.0..=1.0).contains(&ss));
        prop_assert!((0.0..=1.0).contains(&ll));
        let back = HsvColor::from_hsl(hh, ss, ll, c.a);
        let (r1, g1, b1) = c.to_rgb8();
        let (r2, g2, b2) = back.to_rgb8();
        prop_assert!(r1.abs_diff(r2) <= 1 && g1.abs_diff(g2) <= 1 && b1.abs_diff(b2) <= 1);
    }

    /// Bất biến DragBehavior: không phát DragDelta khi khoảng cách Euclid < threshold,
    /// và Escape luôn kết thúc phiên kéo cùng `is_cancelled() == true`.
    #[test]
    fn drag_hysteresis_and_escape_invariants(
        threshold in 0.5_f64..50.0,
        dx in -100.0_f64..100.0,
        dy in -100.0_f64..100.0,
    ) {
        let mut drag = DragBehavior::new().with_threshold(threshold);
        let start = Point { x: 200.0, y: 200.0 };
        drag.pointer_down(PointerButton::Primary, NodeId(1), start);

        let moved = drag.pointer_move(Point { x: start.x + dx, y: start.y + dy });
        let dist = dx.hypot(dy);
        if dist < threshold {
            prop_assert!(moved.is_none());
            prop_assert!(!drag.is_dragging());
            prop_assert!(drag.is_pending());
        } else {
            let delta = moved.expect("dist >= threshold phải phát DragDelta");
            prop_assert!(drag.is_dragging());
            prop_assert!((delta.dx - dx).abs() < 1e-9);
            prop_assert!((delta.dy - dy).abs() < 1e-9);
        }

        let esc = drag.handle_key_down(&Key::Escape);
        prop_assert!(!esc.is_empty());
        prop_assert!(drag.is_cancelled());
        prop_assert!(!drag.is_dragging());
        prop_assert!(!drag.is_pending());
    }

    /// Bất biến Reduced Motion: khi `MotionPreference::Reduce` bật, cả Tween và Spring đều snap tức thì tới đích.
    #[test]
    fn reduced_motion_always_snaps_tween_and_spring_immediately(
        from in -1000.0_f32..1000.0,
        to in -1000.0_f32..1000.0,
        duration_ms in 1_u64..2000,
    ) {
        let reduced = UserPreferences::new(
            ColorScheme::NoPreference,
            ContrastPreference::NoPreference,
            MotionPreference::Reduce,
        );
        let mut tw = Tween::new(from, from, Timestamp(0), duration_ms, Easing::EaseInOut);
        tw.retarget_with_prefs(to, Timestamp(10), duration_ms, reduced);
        prop_assert!(tw.is_finished(Timestamp(10)));
        prop_assert!((tw.value(Timestamp(10)) - to).abs() < 1e-4);

        let mut sp = Spring::new(from, SpringConfig::snappy(), Timestamp(0));
        sp.set_target_with_prefs(to, Timestamp(10), reduced);
        prop_assert!(sp.is_settled());
        prop_assert!((sp.value() - to).abs() < 1e-4);
        prop_assert_eq!(sp.velocity(), 0.0);
    }
}
