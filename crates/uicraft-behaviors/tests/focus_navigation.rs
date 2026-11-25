//! Contract Tests: Focus & Navigation (`RovingFocus`, `GridFocus`, `FocusTrap`, `FocusRecovery`).

mod common;

use common::{assert_has_effect, assert_no_effects, mods_ctrl, mods_none};
use uicraft_behaviors::{
    Effect, FocusItem, FocusRecovery, FocusTrap, GridCell, GridFocus, Key, NodeId, Orientation,
    RovingFocus, RovingFocusOptions,
};

#[test]
fn roving_focus_horizontal_and_vertical_contracts() {
    let mut h = RovingFocus::new(
        vec![
            FocusItem::disabled(NodeId(1)),
            FocusItem::enabled(NodeId(2)),
            FocusItem::disabled(NodeId(3)),
            FocusItem::enabled(NodeId(4)),
            FocusItem::disabled(NodeId(5)),
        ],
        RovingFocusOptions {
            orientation: Orientation::Horizontal,
            loop_navigation: true,
        },
    );

    // Chưa focus -> ArrowLeft phải nhảy vào mục enabled cuối cùng (NodeId 4).
    let e = h.handle_key_down(&Key::ArrowLeft);
    assert_has_effect(&e, &Effect::SetFocus(NodeId(4)));
    assert_eq!(h.focused(), Some(NodeId(4)));

    // ArrowRight vòng sang mục enabled đầu tiên (NodeId 2).
    h.handle_key_down(&Key::ArrowRight);
    assert_eq!(h.focused(), Some(NodeId(2)));

    // Idempotent: set_focused vào cùng mục hoặc mục disabled -> không phát Effect!
    assert_no_effects(&h.set_focused(Some(NodeId(2))));
    assert_no_effects(&h.handle_key_down(&Key::ArrowDown)); // sai trục
    assert_no_effects(&h.handle_key_down(&Key::ArrowUp));

    // Xóa focus -> ClearFocus; xóa tiếp -> idempotent.
    let cleared = h.set_focused(None);
    assert_has_effect(&cleared, &Effect::ClearFocus);
    assert_no_effects(&h.set_focused(None));
}

#[test]
fn roving_focus_no_loop_stops_at_boundaries() {
    let mut v = RovingFocus::new(
        vec![
            FocusItem::enabled(NodeId(10)),
            FocusItem::enabled(NodeId(20)),
        ],
        RovingFocusOptions {
            orientation: Orientation::Vertical,
            loop_navigation: false,
        },
    );

    v.set_focused(Some(NodeId(10)));
    assert_no_effects(&v.handle_key_down(&Key::ArrowUp));
    assert_eq!(v.focused(), Some(NodeId(10)));

    v.handle_key_down(&Key::ArrowDown);
    assert_eq!(v.focused(), Some(NodeId(20)));
    assert_no_effects(&v.handle_key_down(&Key::ArrowDown));
    assert_eq!(v.focused(), Some(NodeId(20)));
}

#[test]
fn grid_focus_2d_page_jumps_and_dynamic_cell_updates() {
    // Lưới 5x3 (15 ô), hàng 2 bị disabled toàn bộ.
    let mut cells = Vec::new();
    let mut id = 1;
    for row in 0..5 {
        for col in 0..3 {
            cells.push(GridCell {
                id: NodeId(id),
                row,
                col,
                disabled: row == 2,
            });
            id += 1;
        }
    }
    let mut grid = GridFocus::new(cells.clone(), 2);

    // Chưa focus -> End nhảy vào cuối lưới (row 4, col 2 = NodeId 15).
    grid.handle_key_down(&Key::End, mods_none());
    assert_eq!(grid.focused(), Some(NodeId(15)));

    // Ctrl+Home -> đầu lưới (0,0 = NodeId 1).
    grid.handle_key_down(&Key::Home, mods_ctrl());
    assert_eq!(grid.focused(), Some(NodeId(1)));

    // PageDown (+2 hàng) trúng hàng 2 bị disabled -> tự nhảy tiếp xuống hàng 3, cột 0 (NodeId 10)!
    grid.handle_key_down(&Key::PageDown, mods_none());
    assert_eq!(grid.focused(), Some(NodeId(10)));

    // Ctrl+End -> cuối lưới (NodeId 15).
    grid.handle_key_down(&Key::End, mods_ctrl());
    assert_eq!(grid.focused(), Some(NodeId(15)));

    // Cập nhật cells mới làm NodeId(15) bị disabled -> tự chuyển focus sang ô enabled đầu tiên.
    cells[14].disabled = true;
    grid.set_cells(cells);
    assert_eq!(grid.focused(), Some(NodeId(1)));
}

#[test]
fn focus_trap_and_focus_recovery_contracts() {
    let mut trap = FocusTrap::new(vec![
        FocusItem::disabled(NodeId(1)),
        FocusItem::enabled(NodeId(2)),
        FocusItem::enabled(NodeId(3)),
    ]);

    // Chưa activate -> bỏ qua mọi thao tác.
    assert_no_effects(&trap.handle_tab(false));
    assert_no_effects(&trap.set_focused(Some(NodeId(2))));

    // Activate -> tự focus ô enabled đầu tiên (2).
    let act = trap.activate();
    assert_has_effect(&act, &Effect::SetFocus(NodeId(2)));
    assert!(trap.is_active());

    // Shift+Tab từ phần tử đầu -> vòng ngược về cuối (3).
    let back = trap.handle_tab(true);
    assert_has_effect(&back, &Effect::SetFocus(NodeId(3)));

    // Không cho focus node bên ngoài hoặc disabled.
    assert_no_effects(&trap.set_focused(Some(NodeId(99))));
    assert_no_effects(&trap.set_focused(Some(NodeId(1))));
    assert_eq!(trap.focused(), Some(NodeId(3)));

    // FocusRecovery: capture -> clear -> restore không phát gì; capture lại -> restore đúng 1 lần.
    let mut rec = FocusRecovery::new();
    rec.capture(Some(NodeId(50)));
    rec.clear();
    assert_no_effects(&rec.restore());

    rec.capture(Some(NodeId(60)));
    assert_has_effect(&rec.restore(), &Effect::SetFocus(NodeId(60)));
    assert_no_effects(&rec.restore());
}
