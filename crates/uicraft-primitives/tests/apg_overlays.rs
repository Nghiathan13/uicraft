//! WAI-ARIA APG Conformance Matrix — Nhóm Overlays, Modals & Live Regions:
//! `Dialog`, `AlertDialog`, `Popover`, `Tooltip` (+ `SkipDelayGroup`), `ToastQueue`.

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, Point, PointerButton, SkipDelayGroup, TimerId,
    Timestamp,
};
use uicraft_primitives::{AlertDialog, Dialog, Popover, ToastQueue, Tooltip};

fn key_down(key: Key, shift: bool) -> InputEvent {
    InputEvent::KeyDown {
        key,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ..Default::default()
        },
    }
}

#[test]
fn apg_dialog_traps_focus_and_restores_on_escape_or_backdrop() {
    let mut dlg = Dialog::new(NodeId(1), NodeId(2), NodeId(3), NodeId(4));
    let open = dlg.open(Some(NodeId(99)));
    assert!(dlg.is_open());
    assert!(open.contains(&Effect::SetFocus(NodeId(3))));

    // Tab vòng 3 -> 4 -> 3; Shift+Tab vòng ngược 3 -> 4.
    dlg.handle_event(&key_down(Key::Tab, false));
    assert!(dlg.is_focused(NodeId(4)));
    dlg.handle_event(&key_down(Key::Tab, false));
    assert!(dlg.is_focused(NodeId(3)));
    dlg.handle_event(&key_down(Key::Tab, true));
    assert!(dlg.is_focused(NodeId(4)));

    // Escape đóng dialog và khôi phục focus về nút mở (NodeId 99).
    let esc = dlg.handle_event(&key_down(Key::Escape, false));
    assert!(!dlg.is_open());
    assert!(esc.contains(&Effect::SetFocus(NodeId(99))));

    // Mở lại và đóng bằng click backdrop.
    dlg.open(Some(NodeId(99)));
    dlg.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(2)),
    });
    assert!(dlg.is_open());
    let bg = dlg.handle_event(&InputEvent::PointerUp {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(2)),
    });
    assert!(!dlg.is_open());
    assert!(bg.contains(&Effect::SetFocus(NodeId(99))));
}

#[test]
fn apg_alert_dialog_blocks_backdrop_and_escape_by_default() {
    let mut alert = AlertDialog::new(NodeId(10), NodeId(11), NodeId(12));
    alert.open(Some(NodeId(77)));
    assert!(alert.is_open());
    assert!(alert.is_focused(NodeId(11)));

    // Mặc định: Escape và click ngoài (backdrop) ĐỀU BỊ TỪ CHỐI theo WAI-ARIA APG AlertDialog!
    assert!(alert.handle_event(&key_down(Key::Escape, false)).is_empty());
    assert!(
        alert
            .handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(999)),
            })
            .is_empty()
    );
    assert!(alert.is_open());

    // Tab vẫn bị nhốt giữa Cancel (11) và Confirm (12).
    alert.handle_event(&key_down(Key::Tab, false));
    assert!(alert.is_focused(NodeId(12)));

    // Nhưng nếu bật `with_allow_escape(true)` thì Escape được phép đóng + trả focus.
    let mut esc_alert =
        AlertDialog::new(NodeId(20), NodeId(21), NodeId(22)).with_allow_escape(true);
    esc_alert.open(Some(NodeId(88)));
    let e = esc_alert.handle_event(&key_down(Key::Escape, false));
    assert!(!esc_alert.is_open());
    assert!(e.contains(&Effect::SetFocus(NodeId(88))));
}

#[test]
fn apg_popover_tooltip_skip_delay_and_toast_queue_contracts() {
    // 1. Popover: inside click giữ mở, outside click đóng không cướp focus, Esc trả focus.
    let mut pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3)]);
    pop.open();
    assert!(pop.is_open());
    pop.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(3)),
    });
    assert!(pop.is_open());

    let esc = pop.handle_event(&key_down(Key::Escape, false));
    assert!(!pop.is_open());
    assert!(esc.contains(&Effect::SetFocus(NodeId(1))));

    // 2. Tooltip APG: focus vào trigger mở ngay, Escape đóng tức thì, SkipDelayGroup mở tooltip 2 trong 0ms!
    let mut group = SkipDelayGroup::new(400);
    let mut t1 = Tooltip::new(NodeId(10), NodeId(11), TimerId(1), 300, 0);
    let mut t2 = Tooltip::new(NodeId(20), NodeId(21), TimerId(2), 300, 0);

    // Focus trigger -> mở ngay không cần chờ delay (APG Tooltip keyboard accessibility!).
    t1.set_trigger_focused(true, Timestamp(10), Some(&mut group));
    assert!(t1.is_open());
    // Escape ẩn tooltip ngay cả khi trigger vẫn đang focus, rồi blur trigger.
    t1.handle_event(
        &key_down(Key::Escape, false),
        Timestamp(20),
        Some(&mut group),
    );
    assert!(!t1.is_open());
    t1.set_trigger_focused(false, Timestamp(30), Some(&mut group));

    // Hover t1 -> hết 300ms mở -> rời ra -> hover sang t2 trong cửa sổ 400ms -> t2 mở NGAY 0ms!
    t1.handle_event(
        &InputEvent::PointerMoved {
            position: Point::default(),
            target: Some(NodeId(10)),
        },
        Timestamp(100),
        Some(&mut group),
    );
    t1.handle_event(
        &InputEvent::TimerFired(TimerId(1)),
        Timestamp(400),
        Some(&mut group),
    );
    assert!(t1.is_open());
    t1.handle_event(
        &InputEvent::PointerMoved {
            position: Point::default(),
            target: None,
        },
        Timestamp(450),
        Some(&mut group),
    );
    assert!(!t1.is_open());
    t2.handle_event(
        &InputEvent::PointerMoved {
            position: Point::default(),
            target: Some(NodeId(20)),
        },
        Timestamp(500),
        Some(&mut group),
    );
    assert!(t2.is_open());

    // 3. ToastQueue: giới hạn max_visible=2 đẩy cái cũ nhất ra, pause/resume bảo toàn remaining_ms.
    let mut q = ToastQueue::new(2);
    q.push(NodeId(1), TimerId(101), "T1", 1000, Timestamp(0));
    q.push(NodeId(2), TimerId(102), "T2", 1000, Timestamp(100));
    let evict = q.push(NodeId(3), TimerId(103), "T3", 1000, Timestamp(200));
    assert_eq!(q.items().len(), 2);
    assert!(evict.contains(&Effect::CancelTimer(TimerId(101))));

    // Pause ở t=500ms (T2 còn 600ms, T3 còn 700ms) -> Resume ở t=2000ms -> đặt lại đúng 600ms & 700ms!
    q.pause(Timestamp(500));
    let res = q.resume(Timestamp(2000));
    assert!(res.contains(&Effect::ScheduleTimer {
        id: TimerId(102),
        delay_ms: 600,
    }));
    assert!(res.contains(&Effect::ScheduleTimer {
        id: TimerId(103),
        delay_ms: 700,
    }));
}
