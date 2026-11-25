//! Minimal headless core binary (`uicraft-behaviors` + `uicraft-primitives` only — 0 external runtime deps).
use uicraft_behaviors::{InputEvent, Key, Modifiers, NodeId, PlatformProfile, Rect, Timestamp};
use uicraft_primitives::{Slider, TextInput};

fn main() {
    let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 1.0, 50.0);
    slider.set_focused(true);
    let track = Rect {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 20.0,
    };
    slider.handle_event(
        &InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        track,
    );
    let mut input = TextInput::single_line(NodeId(2), "Xin chào", PlatformProfile::WindowsLinux);
    input.set_focused(true);
    input.handle_event(&InputEvent::ImeCommit(" Rust".into()), Timestamp(10));
    println!("ui-core: slider={} text={}", slider.value(), input.text());
}
