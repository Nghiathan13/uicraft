//! Tiện ích dùng chung cho toàn bộ bộ Contract Tests của `uicraft-behaviors`.
#![allow(dead_code)]

use uicraft_behaviors::{Effect, Modifiers, SemanticsTree};

pub fn mods_none() -> Modifiers {
    Modifiers::default()
}

pub fn mods_shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Default::default()
    }
}

pub fn mods_ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Default::default()
    }
}

pub fn mods_meta() -> Modifiers {
    Modifiers {
        meta: true,
        ..Default::default()
    }
}

/// Kiểm chứng danh sách `effects` có chứa đúng `expected` ít nhất 1 lần.
pub fn assert_has_effect(effects: &[Effect], expected: &Effect) {
    assert!(
        effects.contains(expected),
        "Kỳ vọng tìm thấy effect {expected:?}, nhưng nhận được: {effects:?}"
    );
}

/// Kiểm chứng thao tác idempotent (không đổi trạng thái -> tuyệt đối không phát `Effect` gây redraw thừa).
pub fn assert_no_effects(effects: &[Effect]) {
    assert!(
        effects.is_empty(),
        "Kỳ vọng không phát Effect dư thừa, nhưng nhận được: {effects:?}"
    );
}

/// Kiểm duyệt toàn diện một `SemanticsTree` theo chuẩn WAI-ARIA 1.2 (`tree.audit()`).
pub fn assert_semantics_strict(tree: &SemanticsTree) {
    assert!(tree.is_valid(), "SemanticsTree không hợp lệ: {tree:?}");
    let violations = tree.audit();
    assert!(
        violations.is_empty(),
        "SemanticsTree vi phạm chuẩn WAI-ARIA 1.2: {violations:?}"
    );
}
