//! Bộ test toàn diện cho Pha 5.1 — Exact Pixel Damage Calculator (`DamageTracker`) & `Cow` Scene.

use std::borrow::Cow;

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{
    Color, DamageRect, DamageReport, DamageTracker, DrawCmd, PaintCx, Scene, TextStyle,
    damage::merge_damage_rects,
};

fn build_grid_scene(
    hovered_idx: Option<usize>,
    show_popup: bool,
    clear_rgb: (u8, u8, u8),
) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 1000.0,
            height: 600.0,
        },
        &mut scene,
    );
    cx.clear(clear_rgb.0, clear_rgb.1, clear_rgb.2);

    let style = TextStyle::new(14.0, (248, 250, 252));

    for i in 0..20 {
        let col = i % 5;
        let row = i / 5;
        let rect = Rect {
            x: 20.0 + col as f64 * 180.0,
            y: 20.0 + row as f64 * 120.0,
            width: 150.0,
            height: 80.0,
        };
        let fill = if hovered_idx == Some(i) {
            Color::from_rgba8(59, 130, 246, 255)
        } else {
            Color::from_rgba8(30, 41, 59, 255)
        };
        cx.fill_rounded_rect(rect, 8.0, fill);
        cx.draw_text_centered_cow(rect, Cow::Borrowed("Static Button"), style);
    }

    if show_popup {
        let pop = Rect {
            x: 400.0,
            y: 200.0,
            width: 220.0,
            height: 120.0,
        };
        cx.draw_shadow(pop, 12.0, 14.0, 0.0, 6.0, Color::from_rgba8(0, 0, 0, 180));
        cx.fill_rounded_rect(pop, 12.0, Color::from_rgba8(15, 23, 42, 255));
        cx.stroke_rounded_rect(pop, 12.0, 2.0, Color::from_rgba8(96, 165, 250, 255));
    }

    scene
}

#[test]
fn identical_frame_produces_zero_damage_and_static_text_is_borrowed() {
    let scene = build_grid_scene(None, false, (15, 23, 42));
    // Kiểm chứng zero-alloc Cow::Borrowed cho nhãn tĩnh!
    let has_borrowed = scene.commands().iter().any(|cmd| {
        matches!(
            cmd,
            DrawCmd::DrawText {
                text: Cow::Borrowed("Static Button"),
                ..
            }
        )
    });
    assert!(has_borrowed);

    let mut tracker = DamageTracker::new();
    // Frame 1 luôn là Full.
    assert_eq!(
        tracker.diff_and_commit(&scene, 1000, 600, 1.0),
        DamageReport::Full
    );
    // Frame 2 y hệt -> None (0 pixel thay đổi!).
    assert_eq!(
        tracker.diff_and_commit(&scene, 1000, 600, 1.0),
        DamageReport::None
    );
}

#[test]
fn hovering_single_button_damages_only_that_button() {
    let mut tracker = DamageTracker::new();
    let base = build_grid_scene(None, false, (15, 23, 42));
    tracker.diff_and_commit(&base, 1000, 600, 1.0);

    // Đổi hover sang nút #7 (col=2, row=1 -> x=380, y=140, w=150, h=80)
    let hovered = build_grid_scene(Some(7), false, (15, 23, 42));
    let report = tracker.diff_and_commit(&hovered, 1000, 600, 1.0);
    let rects = report
        .partial_rects()
        .expect("Phải trả Partial damage cho đúng 1 nút!");
    assert_eq!(rects.len(), 1);
    let r = rects[0];
    // Phải bao trọn (380..530, 140..220) và KHÔNG lan sang các nút khác!
    assert!(r.x <= 380 && r.right() >= 530);
    assert!(r.y <= 140 && r.bottom() >= 220);
    assert!(r.width <= 154 && r.height <= 84);

    // Chuyển hover từ nút #7 sang nút #12 (col=2, row=2 -> x=380, y=260) -> đúng 2 damage rects!
    let next = build_grid_scene(Some(12), false, (15, 23, 42));
    let report2 = tracker.diff_and_commit(&next, 1000, 600, 1.0);
    let rects2 = report2.partial_rects().expect("Phải trả 2 vùng damage");
    assert_eq!(rects2.len(), 2);
}

#[test]
fn opening_and_closing_popup_damages_full_shadow_bounds_without_ghosting() {
    let mut tracker = DamageTracker::new();
    let closed = build_grid_scene(None, false, (15, 23, 42));
    tracker.diff_and_commit(&closed, 1000, 600, 1.0);

    // Mở popup có bóng đổ blur=14, offset_y=6 -> damage phải bao phủ cả phần bóng!
    let open = build_grid_scene(None, true, (15, 23, 42));
    let open_rep = tracker.diff_and_commit(&open, 1000, 600, 1.0);
    let open_rects = open_rep.partial_rects().expect("Mở popup phải là Partial");
    assert_eq!(open_rects.len(), 1);
    let r = open_rects[0];
    // Popup ở (400..620, 200..320) + shadow blur=14 + offset_y=6 -> đáy bóng tới >= 340!
    assert!(r.x <= 386 && r.right() >= 634);
    assert!(r.y <= 192 && r.bottom() >= 340);

    // Đóng popup -> old_bounds của cả bóng đổ phải được đánh bẩn để không bao giờ bị ghosting!
    let close_rep = tracker.diff_and_commit(&closed, 1000, 600, 1.0);
    let close_rects = close_rep
        .partial_rects()
        .expect("Đóng popup phải là Partial");
    assert_eq!(close_rects, open_rects);
}

#[test]
fn moving_element_damages_both_old_and_new_positions_and_respects_clip() {
    let make = |x: f64| {
        let mut s = Scene::new();
        let mut cx = PaintCx::new(
            Size {
                width: 800.0,
                height: 600.0,
            },
            &mut s,
        );
        cx.clear(0, 0, 0);
        cx.push_clip(Rect {
            x: 50.0,
            y: 50.0,
            width: 300.0,
            height: 200.0,
        });
        cx.fill_rounded_rect(
            Rect {
                x,
                y: 80.0,
                width: 100.0,
                height: 60.0,
            },
            4.0,
            Color::from_rgb8(255, 0, 0),
        );
        cx.pop_clip();
        s
    };

    let mut tracker = DamageTracker::new();
    tracker.diff_and_commit(&make(60.0), 800, 600, 1.0);

    // Di chuyển khối sang x=300 (tràn ra ngoài clip x=350 -> bounds mới phải bị cắt tại 350!)
    let rep = tracker.diff_and_commit(&make(300.0), 800, 600, 1.0);
    let rects = rep.partial_rects().expect("Phải là Partial");
    assert_eq!(rects.len(), 2);
    // Đảm bảo không rect nào vượt ra ngoài vùng clip x=350!
    assert!(rects.iter().all(|r| r.x >= 50 && r.right() <= 350));
}

#[test]
fn z_order_swap_and_clear_or_resize_changes_trigger_exact_damage() {
    let make_pair = |red_first: bool| {
        let mut s = Scene::new();
        let mut cx = PaintCx::new(
            Size {
                width: 800.0,
                height: 600.0,
            },
            &mut s,
        );
        cx.clear(0, 0, 0);
        let a = (
            Rect {
                x: 100.0,
                y: 100.0,
                width: 80.0,
                height: 80.0,
            },
            Color::from_rgb8(255, 0, 0),
        );
        let b = (
            Rect {
                x: 140.0,
                y: 140.0,
                width: 80.0,
                height: 80.0,
            },
            Color::from_rgb8(0, 255, 0),
        );
        if red_first {
            cx.fill_rounded_rect(a.0, 0.0, a.1);
            cx.fill_rounded_rect(b.0, 0.0, b.1);
        } else {
            cx.fill_rounded_rect(b.0, 0.0, b.1);
            cx.fill_rounded_rect(a.0, 0.0, a.1);
        }
        s
    };

    let mut tracker = DamageTracker::new();
    let s1 = make_pair(true);
    tracker.diff_and_commit(&s1, 800, 600, 1.0);

    // Đảo thứ tự Z-order -> phải phát hiện thay đổi và gộp vùng chồng lấn của A và B!
    let s2 = make_pair(false);
    let rep = tracker.diff_and_commit(&s2, 800, 600, 1.0);
    let rects = rep.partial_rects().expect("Đảo Z-order phải sinh damage");
    assert_eq!(rects.len(), 1);
    assert!(rects[0].x <= 100 && rects[0].right() >= 220);

    // Đổi kích thước cửa sổ hoặc đổi màu Clear -> Full!
    assert_eq!(
        tracker.diff_and_commit(&s2, 900, 600, 1.0),
        DamageReport::Full
    );
    let different_bg = build_grid_scene(None, false, (255, 255, 255));
    assert_eq!(
        tracker.diff_and_commit(&different_bg, 900, 600, 1.0),
        DamageReport::Full
    );
}

#[test]
fn merge_damage_rects_respects_max_cap_and_coalesces_adjacent() {
    let raw: Vec<DamageRect> = (0..30)
        .map(|i| DamageRect::new(i * 30, (i % 5) * 30, 10, 10))
        .collect();
    let merged = merge_damage_rects(&raw, 8);
    assert!(merged.len() <= 8);
    // Mọi rect gốc phải nằm trọn trong ít nhất 1 rect sau khi gộp!
    for r in &raw {
        assert!(merged.iter().any(|m| {
            m.x <= r.x && m.y <= r.y && m.right() >= r.right() && m.bottom() >= r.bottom()
        }));
    }
}
