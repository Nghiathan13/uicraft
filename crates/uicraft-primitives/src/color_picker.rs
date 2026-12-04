//! Primitive `ColorPicker`: Ghép `Color2D` (vùng 2D Saturation × Value) + `Slider` (Hue `0..360`)
//! + `Slider` (Alpha `0..100`) thành bộ chọn màu hoàn chỉnh không style.
//!
//! Spec: React Aria Color + W3C CSS Color Module Level 4

use uicraft_behaviors::{
    Color2D, Effect, HsvColor, InputEvent, Key, NodeId, PointerButton, Rect, SemanticAction,
};

use crate::Slider;

#[derive(Debug, Clone)]
pub struct ColorPicker {
    area_id: NodeId,
    area: Color2D,
    hue: Slider,
    alpha: Slider,
    area_focused: bool,
    disabled: bool,
}

impl ColorPicker {
    pub fn new(
        area_id: NodeId,
        hue_slider_id: NodeId,
        alpha_slider_id: NodeId,
        initial: HsvColor,
    ) -> Self {
        Self {
            area_id,
            area: Color2D::new(area_id, initial),
            hue: Slider::new(hue_slider_id, 0.0, 360.0, 1.0, initial.h),
            alpha: Slider::new(alpha_slider_id, 0.0, 100.0, 1.0, initial.a * 100.0),
            area_focused: false,
            disabled: false,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            let _ = self.set_disabled(true);
        } else {
            self.disabled = false;
        }
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = Vec::new();
        if disabled {
            if self.area_focused {
                self.area_focused = false;
                effects.push(Effect::ClearFocus);
            }
            effects.extend(self.area.cancel());
            for eff in self
                .hue
                .set_disabled(true)
                .into_iter()
                .chain(self.alpha.set_disabled(true))
            {
                if matches!(eff, Effect::ClearFocus | Effect::RequestRedraw)
                    && effects.contains(&eff)
                {
                    continue;
                }
                effects.push(eff);
            }
        } else {
            self.disabled = false;
            let _ = self.hue.set_disabled(false);
            let _ = self.alpha.set_disabled(false);
        }
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn area_id(&self) -> NodeId {
        self.area_id
    }

    pub const fn hue_id(&self) -> NodeId {
        self.hue.id()
    }

    pub const fn alpha_id(&self) -> NodeId {
        self.alpha.id()
    }

    pub const fn is_area_focused(&self) -> bool {
        self.area_focused
    }

    pub fn is_area_dragging(&self) -> bool {
        self.area.is_dragging()
    }

    pub fn is_dragging(&self) -> bool {
        self.area.is_dragging() || self.hue.is_dragging() || self.alpha.is_dragging()
    }

    pub const fn is_focused(&self) -> bool {
        self.area_focused || self.hue.is_focused() || self.alpha.is_focused()
    }

    pub const fn contains(&self, id: NodeId) -> bool {
        id.0 == self.area_id.0 || id.0 == self.hue.id().0 || id.0 == self.alpha.id().0
    }

    pub const fn focus_order(&self) -> [NodeId; 3] {
        [self.area_id, self.hue.id(), self.alpha.id()]
    }

    /// Focus `area_id`, `hue_id`, or `alpha_id`, blurring the other two and cancelling any active drag on blur.
    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let target = target.filter(|&id| self.contains(id));
        let mut effects = Vec::new();

        match target {
            Some(id) if id == self.area_id => {
                for eff in self
                    .hue
                    .set_focused(false)
                    .into_iter()
                    .chain(self.alpha.set_focused(false))
                {
                    if !matches!(eff, Effect::ClearFocus | Effect::RequestRedraw) {
                        effects.push(eff);
                    }
                }
                if !self.area_focused {
                    self.area_focused = true;
                    effects.push(Effect::SetFocus(self.area_id));
                    effects.push(Effect::RequestRedraw);
                }
            }
            Some(id) if id == self.hue.id() => {
                self.area_focused = false;
                effects.extend(self.area.cancel());
                for eff in self.alpha.set_focused(false) {
                    if !matches!(eff, Effect::ClearFocus | Effect::RequestRedraw) {
                        effects.push(eff);
                    }
                }
                for eff in self.hue.set_focused(true) {
                    if !effects.contains(&eff) {
                        effects.push(eff);
                    }
                }
            }
            Some(id) if id == self.alpha.id() => {
                self.area_focused = false;
                effects.extend(self.area.cancel());
                for eff in self.hue.set_focused(false) {
                    if !matches!(eff, Effect::ClearFocus | Effect::RequestRedraw) {
                        effects.push(eff);
                    }
                }
                for eff in self.alpha.set_focused(true) {
                    if !effects.contains(&eff) {
                        effects.push(eff);
                    }
                }
            }
            _ => {
                let was_focused = self.is_focused();
                self.area_focused = false;
                effects.extend(self.area.cancel());
                for eff in self
                    .hue
                    .set_focused(false)
                    .into_iter()
                    .chain(self.alpha.set_focused(false))
                {
                    if matches!(eff, Effect::ClearFocus | Effect::RequestRedraw)
                        && effects.contains(&eff)
                    {
                        continue;
                    }
                    effects.push(eff);
                }
                if was_focused && !effects.contains(&Effect::ClearFocus) {
                    effects.push(Effect::ClearFocus);
                }
                if was_focused && !effects.contains(&Effect::RequestRedraw) {
                    effects.push(Effect::RequestRedraw);
                }
            }
        }

        effects
    }

    pub fn color(&self) -> HsvColor {
        let mut color = self.area.color();
        if self.hue.is_dragging() {
            color.h = self.hue.value();
        }
        if self.alpha.is_dragging() {
            color.a = self.alpha.value() / 100.0;
        }
        color
    }

    pub fn rgb8(&self) -> (u8, u8, u8) {
        self.color().to_rgb8()
    }

    pub fn hex(&self) -> String {
        self.color().to_hex()
    }

    /// Trả về tọa độ màu **HSL** `(h: 0..360, s: 0..=1, l: 0..=1)` chuẩn CSS Color 4.
    pub fn hsl(&self) -> (f64, f64, f64) {
        self.color().to_hsl()
    }

    /// Human-readable `aria-valuetext` for the 2D `ColorArea` (e.g. `"Saturation 78%, Brightness 96%, #367FF5"`).
    pub fn area_value_text(&self) -> String {
        let c = self.color();
        format!(
            "Saturation {:.0}%, Brightness {:.0}%, {}",
            (c.s * 100.0).round() + 0.0,
            (c.v * 100.0).round() + 0.0,
            self.hex()
        )
    }

    /// Human-readable `aria-valuetext` for the `Hue` slider (e.g. `"217°"`).
    pub fn hue_value_text(&self) -> String {
        format!("{:.0}°", self.hue.value().round() + 0.0)
    }

    /// Human-readable `aria-valuetext` for the `Alpha` slider (e.g. `"100%"`).
    pub fn alpha_value_text(&self) -> String {
        format!("{:.0}%", self.alpha.value().round() + 0.0)
    }

    /// Đặt màu mới đồng bộ trọn vẹn vùng 2D, thanh trượt Hue và thanh trượt Alpha.
    pub fn set_color(&mut self, color: HsvColor) -> Vec<Effect> {
        let mut effects = self.area.set_color(color);
        effects.extend(self.hue.set_value(color.h));
        effects.extend(self.alpha.set_value(color.a * 100.0));
        effects
    }

    /// Phân tích chuỗi `#RGB` / `#RGBA` / `#RRGGBB` / `#RRGGBBAA` và cập nhật màu hiện tại.
    pub fn set_from_hex(&mut self, hex: &str) -> Option<Vec<Effect>> {
        let parsed = HsvColor::from_hex(hex)?;
        Some(self.set_color(parsed))
    }

    pub fn hue_slider(&self) -> &Slider {
        &self.hue
    }

    pub fn alpha_slider(&self) -> &Slider {
        &self.alpha
    }

    fn apply_hex_update(&mut self, hex: &str) -> Vec<Effect> {
        let Some(mut eff) = self.set_from_hex(hex) else {
            return Vec::new();
        };
        eff.push(Effect::TextChanged {
            target: self.area_id,
            text: self.hex(),
        });
        if !eff.contains(&Effect::RequestRedraw) {
            eff.push(Effect::RequestRedraw);
        }
        eff
    }

    fn sync_hue_into_area(&mut self, hue_eff: Vec<Effect>, force: bool, out: &mut Vec<Effect>) {
        let changed = force
            || hue_eff
                .iter()
                .any(|e| matches!(e, Effect::ValueChanged { .. }));
        out.extend(hue_eff);
        if changed {
            out.extend(self.area.set_hue(self.hue.value()));
        }
    }

    fn sync_alpha_into_area(&mut self, alpha_eff: Vec<Effect>, force: bool, out: &mut Vec<Effect>) {
        let changed = force
            || alpha_eff
                .iter()
                .any(|e| matches!(e, Effect::ValueChanged { .. }));
        out.extend(alpha_eff);
        if changed {
            out.extend(self.area.set_alpha(self.alpha.value() / 100.0));
        }
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        area_rect: Rect,
        hue_rect: Rect,
        alpha_rect: Rect,
    ) -> Vec<Effect> {
        self.handle_event_with_slider_bounds(
            event, area_rect, hue_rect, alpha_rect, hue_rect, alpha_rect,
        )
    }

    /// Handle events when the hue and alpha pointer targets extend beyond their painted tracks.
    pub fn handle_event_with_slider_bounds(
        &mut self,
        event: &InputEvent,
        area_rect: Rect,
        hue_rect: Rect,
        alpha_rect: Rect,
        hue_bounds: Rect,
        alpha_bounds: Rect,
    ) -> Vec<Effect> {
        if let InputEvent::WindowFocused(false) = event {
            let mut effects = self.area.cancel();
            effects.extend(
                self.hue
                    .handle_event_with_bounds(event, hue_rect, hue_bounds),
            );
            effects.extend(
                self.alpha
                    .handle_event_with_bounds(event, alpha_rect, alpha_bounds),
            );
            return effects;
        }
        if self.disabled {
            return Vec::new();
        }

        // Hỗ trợ dán trực tiếp mã màu `#RGB` / `#RRGGBB` / `#RRGGBBAA` khi bất kỳ phần nào của ColorPicker đang focus.
        if let InputEvent::ClipboardPaste(text) = event {
            return if self.is_focused() {
                self.apply_hex_update(text)
            } else {
                Vec::new()
            };
        }

        // Primary+C sao chép mã HEX hiện tại khi bất kỳ phần nào đang focus.
        if let InputEvent::KeyDown { key, modifiers, .. } = event
            && self.is_focused()
            && (modifiers.ctrl || modifiers.meta)
            && !modifiers.alt
            && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("c"))
        {
            return vec![Effect::CopyToClipboard(self.hex())];
        }

        if let InputEvent::SemanticAction { target, action } = event {
            if *target == self.area_id {
                return match action {
                    SemanticAction::Focus => self.set_focused(Some(self.area_id)),
                    SemanticAction::Increment => self.area.handle_key_down(&Key::ArrowRight, false),
                    SemanticAction::Decrement => self.area.handle_key_down(&Key::ArrowLeft, false),
                    SemanticAction::SetText(text) => self.apply_hex_update(text),
                    _ => Vec::new(),
                };
            }
            if *target == self.hue.id() {
                if matches!(action, SemanticAction::Focus) {
                    return self.set_focused(Some(self.hue.id()));
                }
                let mut effects = Vec::new();
                let hue_eff = self
                    .hue
                    .handle_event_with_bounds(event, hue_rect, hue_bounds);
                self.sync_hue_into_area(
                    hue_eff,
                    matches!(action, SemanticAction::SetValue(_)),
                    &mut effects,
                );
                return effects;
            }
            if *target == self.alpha.id() {
                if matches!(action, SemanticAction::Focus) {
                    return self.set_focused(Some(self.alpha.id()));
                }
                let mut effects = Vec::new();
                let alpha_eff =
                    self.alpha
                        .handle_event_with_bounds(event, alpha_rect, alpha_bounds);
                self.sync_alpha_into_area(
                    alpha_eff,
                    matches!(action, SemanticAction::SetValue(_)),
                    &mut effects,
                );
                return effects;
            }
            return Vec::new();
        }

        let mut effects = Vec::new();

        // 1. Vùng chọn màu 2D (Saturation x Value) & đồng bộ focus chéo.
        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.area_id) {
                    effects.extend(self.set_focused(Some(self.area_id)));
                    effects.extend(self.area.pointer_down(*button, *position, area_rect));
                    return effects;
                }
                if *target == Some(self.hue.id()) {
                    self.area_focused = false;
                    effects.extend(self.area.cancel());
                    for eff in self.alpha.set_focused(false) {
                        if !matches!(eff, Effect::ClearFocus | Effect::RequestRedraw) {
                            effects.push(eff);
                        }
                    }
                    let hue_eff = self
                        .hue
                        .handle_event_with_bounds(event, hue_rect, hue_bounds);
                    self.sync_hue_into_area(hue_eff, false, &mut effects);
                    return effects;
                }
                if *target == Some(self.alpha.id()) {
                    self.area_focused = false;
                    effects.extend(self.area.cancel());
                    for eff in self.hue.set_focused(false) {
                        if !matches!(eff, Effect::ClearFocus | Effect::RequestRedraw) {
                            effects.push(eff);
                        }
                    }
                    let alpha_eff =
                        self.alpha
                            .handle_event_with_bounds(event, alpha_rect, alpha_bounds);
                    self.sync_alpha_into_area(alpha_eff, false, &mut effects);
                    return effects;
                }
                return self.set_focused(None);
            }
            InputEvent::PointerMoved { position, .. } => {
                effects.extend(self.area.pointer_move(*position, area_rect));
            }
            InputEvent::PointerUp { button, .. } => {
                effects.extend(self.area.pointer_up(*button));
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if self.area_focused && !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
            {
                effects.extend(self.area.handle_key_down(key, modifiers.shift));
            }
            _ => {}
        }

        // 2. Thanh trượt Hue & Alpha (tự đồng bộ vào HsvColor).
        let hue_eff = self
            .hue
            .handle_event_with_bounds(event, hue_rect, hue_bounds);
        self.sync_hue_into_area(hue_eff, false, &mut effects);

        let alpha_eff = self
            .alpha
            .handle_event_with_bounds(event, alpha_rect, alpha_bounds);
        self.sync_alpha_into_area(alpha_eff, false, &mut effects);

        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Point;

    #[test]
    fn color_picker_combines_2d_area_hue_and_alpha_sliders() {
        let area_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let hue_rect = Rect {
            x: 0.0,
            y: 210.0,
            width: 360.0,
            height: 20.0,
        };
        let alpha_rect = Rect {
            x: 0.0,
            y: 240.0,
            width: 100.0,
            height: 20.0,
        };

        let mut cp = ColorPicker::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            HsvColor::new(0.0, 1.0, 1.0, 1.0),
        );
        assert_eq!(cp.hex(), "#FF0000");

        // Kéo thanh Hue sang x=120 (120 độ = xanh lá thuần #00FF00!).
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 120.0, y: 220.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            area_rect,
            hue_rect,
            alpha_rect,
        );
        assert_eq!(cp.hex(), "#00FF00");
        assert_eq!(cp.hue_slider().committed_value(), 0.0);
        cp.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 120.0, y: 220.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            area_rect,
            hue_rect,
            alpha_rect,
        );
        assert_eq!(cp.hue_slider().committed_value(), 120.0);

        // Kéo thanh Alpha xuống 50%.
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 50.0, y: 250.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(3)),
            },
            area_rect,
            hue_rect,
            alpha_rect,
        );
        assert!((cp.color().a - 0.5).abs() < 0.01);
        cp.handle_event(
            &InputEvent::WindowFocused(false),
            area_rect,
            hue_rect,
            alpha_rect,
        );
        assert_eq!(cp.color().a, 1.0);
        assert_eq!(cp.hex(), "#00FF00");
    }

    #[test]
    fn color_picker_supports_hsl_and_clipboard_hex_paste() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let mut cp = ColorPicker::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            HsvColor::new(0.0, 1.0, 1.0, 1.0),
        );
        // Chưa focus -> bỏ qua paste.
        assert!(
            cp.handle_event(&InputEvent::ClipboardPaste("#00FF00".into()), r, r, r)
                .is_empty()
        );
        assert_eq!(cp.hex(), "#FF0000");

        // Focus vào vùng 2D rồi dán #3B82F6 -> đồng bộ màu, HSL và sliders!
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 100.0, y: 100.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            r,
            r,
            r,
        );
        let eff = cp.handle_event(&InputEvent::ClipboardPaste(" #3b82f6 ".into()), r, r, r);
        assert_eq!(cp.hex(), "#3B82F6");
        assert!(eff.contains(&Effect::TextChanged {
            target: NodeId(1),
            text: "#3B82F6".into(),
        }));
        let (h, s, l) = cp.hsl();
        assert!((h - 217.2).abs() < 1.0 && s > 0.85 && l > 0.5 && l < 0.7);
        assert!((cp.hue_slider().value() - 217.0).abs() <= 1.0);

        // Dán mã rút gọn #0f88 có alpha -> cập nhật alpha slider ~53%.
        let _ = cp.handle_event(&InputEvent::ClipboardPaste("#0f88".into()), r, r, r);
        assert_eq!(cp.hex(), "#00FF88");
        assert!((cp.alpha_slider().value() - 53.0).abs() <= 1.0);
    }

    #[test]
    fn color_picker_2d_keyboard_navigation_and_modifier_guard() {
        use uicraft_behaviors::Modifiers;

        let r = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let mut cp = ColorPicker::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            HsvColor::new(217.0, 0.5, 0.5, 1.0),
        );
        cp.set_focused(Some(NodeId(1)));
        assert!(cp.is_area_focused());

        let key = |k: Key, modifiers: Modifiers| InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers,
        };
        let plain = Modifiers::default();
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };

        cp.handle_event(&key(Key::ArrowRight, plain), r, r, r);
        assert!((cp.color().s - 0.55).abs() < 1e-6);
        cp.handle_event(&key(Key::ArrowLeft, shift), r, r, r);
        assert!((cp.color().s - 0.45).abs() < 1e-6);

        cp.handle_event(&key(Key::ArrowUp, plain), r, r, r);
        assert!((cp.color().v - 0.55).abs() < 1e-6);
        cp.handle_event(&key(Key::ArrowDown, shift), r, r, r);
        assert!((cp.color().v - 0.45).abs() < 1e-6);

        cp.handle_event(&key(Key::PageUp, plain), r, r, r);
        assert!((cp.color().v - 0.55).abs() < 1e-6);
        cp.handle_event(&key(Key::PageDown, plain), r, r, r);
        assert!((cp.color().v - 0.45).abs() < 1e-6);

        cp.handle_event(&key(Key::Home, plain), r, r, r);
        assert_eq!(cp.color().s, 0.0);
        cp.handle_event(&key(Key::End, plain), r, r, r);
        assert_eq!(cp.color().s, 1.0);

        // Modifier chords (ctrl / alt / meta) must be ignored on ColorArea.
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            let eff = cp.handle_event(&key(Key::ArrowLeft, modifiers), r, r, r);
            assert!(eff.is_empty());
            assert_eq!(cp.color().s, 1.0);
        }
    }

    #[test]
    fn color_picker_copy_shortcut_focus_exclusivity_and_disabled_guard() {
        use uicraft_behaviors::Modifiers;

        let area_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let slider_rect = Rect {
            x: 0.0,
            y: 210.0,
            width: 200.0,
            height: 20.0,
        };
        let mut cp = ColorPicker::new(
            NodeId(10),
            NodeId(11),
            NodeId(12),
            HsvColor::new(217.0, 0.78, 0.96, 1.0),
        );
        assert_eq!(cp.area_id(), NodeId(10));
        assert_eq!(cp.hue_id(), NodeId(11));
        assert_eq!(cp.alpha_id(), NodeId(12));
        assert_eq!(cp.focus_order(), [NodeId(10), NodeId(11), NodeId(12)]);
        assert!(cp.contains(NodeId(10)));
        assert!(cp.contains(NodeId(11)));
        assert!(cp.contains(NodeId(12)));
        assert!(!cp.contains(NodeId(99)));

        // Unfocused Primary+C does nothing.
        let ctrl_c = InputEvent::KeyDown {
            key: Key::Character("c".into()),
            repeat: false,
            modifiers: Modifiers {
                ctrl: true,
                ..Default::default()
            },
        };
        assert!(
            cp.handle_event(&ctrl_c, area_rect, slider_rect, slider_rect)
                .is_empty()
        );

        // Mutual focus exclusion across area / hue / alpha + Primary+C from any part.
        let expected_hex = cp.hex();
        for id in [NodeId(10), NodeId(11), NodeId(12)] {
            let eff = cp.set_focused(Some(id));
            assert!(eff.contains(&Effect::SetFocus(id)));
            assert_eq!(cp.is_area_focused(), id == NodeId(10));
            assert_eq!(cp.hue_slider().is_focused(), id == NodeId(11));
            assert_eq!(cp.alpha_slider().is_focused(), id == NodeId(12));

            let copy = cp.handle_event(&ctrl_c, area_rect, slider_rect, slider_rect);
            assert_eq!(copy, vec![Effect::CopyToClipboard(expected_hex.clone())]);
        }

        let meta_c = InputEvent::KeyDown {
            key: Key::Character("C".into()),
            repeat: false,
            modifiers: Modifiers {
                meta: true,
                ..Default::default()
            },
        };
        assert_eq!(
            cp.handle_event(&meta_c, area_rect, slider_rect, slider_rect),
            vec![Effect::CopyToClipboard(expected_hex.clone())]
        );

        // Start drag on area, then set_disabled(true) cancels drag & clears focus.
        let down = cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 100.0, y: 100.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(10)),
            },
            area_rect,
            slider_rect,
            slider_rect,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(10))));
        assert!(cp.is_area_dragging());
        assert!(cp.is_dragging());
        let hex_before_disable = cp.hex();

        let dis = cp.set_disabled(true);
        assert!(cp.is_disabled());
        assert!(cp.hue_slider().is_disabled());
        assert!(cp.alpha_slider().is_disabled());
        assert!(!cp.is_dragging());
        assert!(!cp.is_focused());
        assert!(dis.contains(&Effect::ReleasePointer(NodeId(10))));
        assert!(dis.contains(&Effect::ClearFocus));
        assert!(dis.contains(&Effect::RequestRedraw));

        // Disabled blocks set_focused, keys, pointer, paste, copy, and SemanticActions.
        assert!(cp.set_focused(Some(NodeId(10))).is_empty());
        assert!(
            cp.handle_event(&ctrl_c, area_rect, slider_rect, slider_rect)
                .is_empty()
        );
        assert!(
            cp.handle_event(
                &InputEvent::ClipboardPaste("#FF0000".into()),
                area_rect,
                slider_rect,
                slider_rect
            )
            .is_empty()
        );
        assert!(
            cp.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(10),
                    action: SemanticAction::SetText("#FF0000".into()),
                },
                area_rect,
                slider_rect,
                slider_rect
            )
            .is_empty()
        );
        assert!(
            cp.handle_event(
                &InputEvent::PointerDown {
                    position: Point { x: 50.0, y: 220.0 },
                    button: PointerButton::Primary,
                    target: Some(NodeId(11)),
                },
                area_rect,
                slider_rect,
                slider_rect
            )
            .is_empty()
        );
        assert_eq!(cp.hex(), hex_before_disable);
    }

    #[test]
    fn color_picker_semantic_actions_and_semantics_tree_audit() {
        use uicraft_behaviors::{
            NumericRange, Orientation, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
        };

        let r = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let mut cp = ColorPicker::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            HsvColor::new(217.0, 0.78, 0.96, 1.0),
        );

        let f_area = cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Focus,
            },
            r,
            r,
            r,
        );
        assert!(f_area.contains(&Effect::SetFocus(NodeId(1))));
        assert!(cp.is_area_focused());

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Increment,
            },
            r,
            r,
            r,
        );
        assert!((cp.color().s - 0.83).abs() < 1e-6);

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Decrement,
            },
            r,
            r,
            r,
        );
        assert!((cp.color().s - 0.78).abs() < 1e-6);

        let set_hex = cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::SetText("#10B981".into()),
            },
            r,
            r,
            r,
        );
        assert_eq!(cp.hex(), "#10B981");
        assert!(set_hex.contains(&Effect::TextChanged {
            target: NodeId(1),
            text: "#10B981".into(),
        }));

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Focus,
            },
            r,
            r,
            r,
        );
        assert!(cp.hue_slider().is_focused());
        assert!(!cp.is_area_focused());

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::SetValue(217.0),
            },
            r,
            r,
            r,
        );
        assert_eq!(cp.hue_value_text(), "217°");
        assert!((cp.color().h - 217.0).abs() < 1e-6);

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Increment,
            },
            r,
            r,
            r,
        );
        assert_eq!(cp.hue_value_text(), "218°");

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(3),
                action: SemanticAction::SetValue(75.0),
            },
            r,
            r,
            r,
        );
        assert_eq!(cp.alpha_value_text(), "75%");
        assert!((cp.color().a - 0.75).abs() < 1e-6);

        cp.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(3),
                action: SemanticAction::Decrement,
            },
            r,
            r,
            r,
        );
        assert_eq!(cp.alpha_value_text(), "74%");

        let nodes = cp.semantics_nodes(NodeId(100), "Accent color", |_| r);
        assert_eq!(nodes.len(), 4);
        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(2)));
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([NodeId(100)]));
        for node in nodes {
            tree.push(node);
        }
        assert!(audit_semantics_tree(&tree).is_empty());

        let grp = tree.find(NodeId(100)).unwrap();
        assert_eq!(grp.role, Role::Group);
        assert_eq!(grp.children, [NodeId(1), NodeId(2), NodeId(3)]);
        assert_eq!(grp.value_text.as_deref(), Some(cp.hex().as_str()));

        let area = tree.find(NodeId(1)).unwrap();
        assert_eq!(area.role, Role::Slider);
        assert_eq!(area.label, "Color saturation and brightness");
        assert_eq!(
            area.range,
            Some(NumericRange {
                min: 0.0,
                max: 100.0,
                step: 5.0
            })
        );
        assert_eq!(
            area.value_text.as_deref(),
            Some(cp.area_value_text().as_str())
        );

        let hue = tree.find(NodeId(2)).unwrap();
        assert_eq!(hue.role, Role::Slider);
        assert_eq!(hue.label, "Hue");
        assert_eq!(hue.orientation, Some(Orientation::Horizontal));
        assert_eq!(hue.value_text.as_deref(), Some("218°"));

        let alpha = tree.find(NodeId(3)).unwrap();
        assert_eq!(alpha.role, Role::Slider);
        assert_eq!(alpha.label, "Alpha");
        assert_eq!(alpha.orientation, Some(Orientation::Horizontal));
        assert_eq!(alpha.value_text.as_deref(), Some("74%"));
    }
}
