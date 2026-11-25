//! WAI-ARIA APG Conformance Matrix — Nhóm Text, Secret, Range & Scroll:
//! `TextInput` / `TextArea`, `PasswordInput`, `OtpInput`, `Slider`, `ColorPicker`, `ScrollArea`.

use uicraft_behaviors::{
    Effect, HsvColor, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, PointerButton,
    Rect, Role, SemanticAction, SemanticsNode, SemanticsTree, Size, Timestamp,
};
use uicraft_primitives::{
    ColorPicker, OtpInput, PasswordInput, ScrollArea, Slider, TextArea, TextInput,
};

fn key_down(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn apg_text_input_readonly_disabled_ime_and_multiline_textarea() {
    // 1. Read-only chặn sửa nội dung nhưng vẫn cho focus & chọn chữ!
    let mut ro = TextInput::single_line(NodeId(1), "Fixed", PlatformProfile::WindowsLinux)
        .with_readonly(true);
    ro.set_focused(true);
    ro.handle_event(&key_down(Key::Character("X".into())), Timestamp(10));
    ro.handle_event(&InputEvent::ImeCommit("Y".into()), Timestamp(20));
    assert_eq!(ro.text(), "Fixed");

    // 2. Disabled bỏ qua toàn bộ event.
    let mut dis = TextInput::single_line(NodeId(2), "Locked", PlatformProfile::WindowsLinux)
        .with_disabled(true);
    dis.set_focused(true);
    assert!(!dis.is_focused());

    // 3. TextArea multiline giữ dấu xuống dòng khi bấm Enter và hỗ trợ SemanticAction::SetText.
    let mut area = TextArea::multiline(NodeId(3), "Line 1", PlatformProfile::WindowsLinux);
    area.set_focused(true);
    area.handle_event(&key_down(Key::Enter), Timestamp(10));
    area.handle_event(&InputEvent::ImeCommit("Line 2".into()), Timestamp(20));
    assert_eq!(area.text(), "Line 1\nLine 2");

    area.handle_event(
        &InputEvent::SemanticAction {
            target: NodeId(3),
            action: SemanticAction::SetText("Replaced".into()),
        },
        Timestamp(30),
    );
    assert_eq!(area.text(), "Replaced");
}

#[test]
fn apg_password_input_secret_guardrail_and_aria_audit() {
    let mut pw = PasswordInput::new(NodeId(10), NodeId(11), PlatformProfile::WindowsLinux);
    pw.handle_event(
        &InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(10)),
        },
        Timestamp(10),
    );
    pw.handle_event(&InputEvent::ImeCommit("S3cr3t!".into()), Timestamp(20));
    assert_eq!(pw.value(), "S3cr3t!");
    assert_eq!(pw.display_text(), "•••••••");

    // Kiểm tra SemanticsNode xuất ra đạt chuẩn WAI-ARIA 1.2 + gắn `secret = true`.
    let node = pw.semantics_node("Mật khẩu", Rect::default());
    assert_eq!(node.role, Role::PasswordInput);
    assert!(node.agent.secret);

    let mut tree = SemanticsTree::new(NodeId(0));
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Login").with_children([NodeId(10)]));
    tree.push(node);
    assert!(
        tree.audit().is_empty(),
        "Password node phải sạch ARIA audit"
    );
}

#[test]
fn apg_otp_input_slider_color_picker_and_scroll_area_contracts() {
    // 1. OtpInput: lọc ký tự không phải số, dán cả chuỗi phát Activated.
    let mut otp = OtpInput::new(
        NodeId(100),
        vec![NodeId(101), NodeId(102), NodeId(103), NodeId(104)],
        true,
    );
    otp.handle_event(&InputEvent::PointerDown {
        position: Point::default(),
        button: PointerButton::Primary,
        target: Some(NodeId(101)),
    });
    otp.handle_event(&key_down(Key::Character("a".into()))); // bị bỏ qua do numeric_only=true
    assert_eq!(otp.code(), "");
    let paste = otp.handle_event(&InputEvent::ClipboardPaste("98-76".into()));
    assert_eq!(otp.code(), "9876");
    assert!(otp.is_complete());
    assert!(paste.contains(&Effect::Activated(NodeId(100))));

    // 2. Slider APG: ArrowRight/Left, PageUp/PageDown (bước lớn), Home (min), End (max).
    let track = Rect {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 24.0,
    };
    let mut slider = Slider::new(NodeId(200), 0.0, 100.0, 5.0, 50.0);
    slider.set_focused(true);
    slider.handle_event(&key_down(Key::ArrowRight), track);
    assert_eq!(slider.value(), 55.0);
    slider.handle_event(&key_down(Key::PageUp), track);
    assert!(slider.value() > 55.0);
    slider.handle_event(&key_down(Key::Home), track);
    assert_eq!(slider.value(), 0.0);
    slider.handle_event(&key_down(Key::End), track);
    assert_eq!(slider.value(), 100.0);

    // 3. ColorPicker: kéo 2D + Hue slider cập nhật HEX chính xác.
    let area = Rect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };
    let hue = Rect {
        x: 0.0,
        y: 120.0,
        width: 360.0,
        height: 20.0,
    };
    let alpha = Rect {
        x: 0.0,
        y: 150.0,
        width: 100.0,
        height: 20.0,
    };
    let mut cp = ColorPicker::new(
        NodeId(300),
        NodeId(301),
        NodeId(302),
        HsvColor::new(0.0, 1.0, 1.0, 1.0),
    );
    assert_eq!(cp.hex(), "#FF0000");
    cp.handle_event(
        &InputEvent::PointerDown {
            position: Point { x: 120.0, y: 130.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(301)),
        },
        area,
        hue,
        alpha,
    );
    assert_eq!(cp.hex(), "#00FF00");

    // 4. ScrollArea: cuộn wheel + visible_range không vượt biên.
    let mut sa = ScrollArea::new(
        NodeId(400),
        NodeId(401),
        Size {
            width: 300.0,
            height: 200.0,
        },
        Size {
            width: 300.0,
            height: 20_000.0,
        },
    );
    sa.handle_event(
        &InputEvent::PointerWheel {
            delta_x: 0.0,
            delta_y: -300.0,
            target: Some(NodeId(400)),
        },
        200.0,
    );
    assert!(sa.offset_y() > 0.0);
    let vis = sa.visible_range(1000, 20.0, 200.0, 2);
    assert!(vis.start < vis.end && vis.end <= 1000);
}
