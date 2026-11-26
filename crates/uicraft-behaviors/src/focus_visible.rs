//! Hành vi `FocusVisible` chuẩn W3C `:focus-visible` / React Aria / Radix (0 dependencies).
//!
//! Spec: W3C CSS Selectors Level 4 (`:focus-visible`) + React Aria Focus Modality
//!
//! Phân biệt nguồn gốc tương tác (`Keyboard` vs `Pointer` vs `Programmatic`) để quyết định
//! khi nào nên vẽ viền tiêu điểm (focus ring):
//! - Nhấn phím điều hướng/kích hoạt (`Tab`, mũi tên, `Enter`, `Space`, ký tự...) → hiện focus ring.
//! - Nhấn chuột (`PointerDown`) → ẩn focus ring cho nút bấm thông thường, nhưng **vẫn hiện** cho
//!   các ô nhập văn bản (`is_focus_visible_for(true)` theo đúng chuẩn W3C `:focus-visible`).
//! - Khi cửa sổ mất tiêu điểm (`WindowFocused(false)`) rồi quay lại (`WindowFocused(true)`),
//!   giữ nguyên modality trước đó để người dùng dùng Alt+Tab quay lại không bị mất dấu focus ring.

use crate::{Effect, InputEvent, Key};

/// Phương thức tương tác gần nhất của người dùng.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InteractionModality {
    #[default]
    Keyboard,
    Pointer,
    Programmatic,
}

/// Theo dõi trạng thái hiển thị focus ring toàn cục trong ứng dụng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusVisible {
    modality: InteractionModality,
    window_focused: bool,
    had_keyboard_event_recently: bool,
}

impl Default for FocusVisible {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusVisible {
    pub const fn new() -> Self {
        Self {
            modality: InteractionModality::Pointer,
            window_focused: true,
            had_keyboard_event_recently: false,
        }
    }

    pub const fn modality(&self) -> InteractionModality {
        self.modality
    }

    /// Trả `true` nếu nên hiện focus ring cho các phần tử thông thường (nút, tab, checkbox...).
    pub const fn is_focus_visible(&self) -> bool {
        self.window_focused && matches!(self.modality, InteractionModality::Keyboard)
    }

    /// Kiểm tra focus ring có nên hiển thị cho 1 widget cụ thể không:
    /// - `always_for_text_input = true` cho `TextInput`, `TextArea`, `SearchBox`, `ComboBox`, `NumberInput`
    ///   (theo chuẩn W3C `:focus-visible`, ô nhập chữ luôn hiện dấu tiêu điểm kể cả khi click chuột).
    pub const fn is_focus_visible_for(&self, always_for_text_input: bool) -> bool {
        if !self.window_focused {
            return false;
        }
        if always_for_text_input {
            true
        } else {
            matches!(self.modality, InteractionModality::Keyboard)
        }
    }

    /// Chuyển modality khi code chủ động gọi `SetFocus` (nếu người dùng vừa dùng bàn phím thì giữ `Keyboard`).
    pub fn on_programmatic_focus(&mut self) -> Vec<Effect> {
        let before = self.is_focus_visible();
        if !self.had_keyboard_event_recently {
            self.modality = InteractionModality::Programmatic;
        }
        if self.is_focus_visible() != before {
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    /// Xử lý sự kiện chuẩn hóa từ Runtime. Chỉ phát `Effect::RequestRedraw` khi trạng thái
    /// `is_focus_visible()` thực sự thay đổi (giảm vẽ thừa tối đa).
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let before = self.is_focus_visible();

        match event {
            InputEvent::KeyDown { key, modifiers, .. } => {
                // Bỏ qua các phím không rõ khi giữ tổ hợp Ctrl/Alt/Meta đơn thuần nếu muốn,
                // nhưng mọi phím điều hướng/kích hoạt/ký tự (không có Ctrl/Alt/Meta hoặc là Tab/Escape/mũi tên)
                // đều chuyển sang Keyboard modality.
                let is_nav_key = matches!(
                    key,
                    Key::Tab
                        | Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::Home
                        | Key::End
                        | Key::PageUp
                        | Key::PageDown
                        | Key::Enter
                        | Key::Space
                        | Key::Escape
                        | Key::Backspace
                        | Key::Delete
                );
                let is_plain_typing = matches!(key, Key::Character(_))
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && !modifiers.meta;

                if is_nav_key || is_plain_typing {
                    self.modality = InteractionModality::Keyboard;
                    self.had_keyboard_event_recently = true;
                }
            }
            InputEvent::PointerDown { .. } => {
                self.modality = InteractionModality::Pointer;
                self.had_keyboard_event_recently = false;
            }
            InputEvent::SemanticAction { .. } => {
                // Lệnh từ Screen Reader / AI Agent luôn cần dấu tiêu điểm rõ ràng!
                self.modality = InteractionModality::Keyboard;
                self.had_keyboard_event_recently = true;
            }
            InputEvent::WindowFocused(focused) => {
                self.window_focused = *focused;
            }
            _ => {}
        }

        if self.is_focus_visible() != before {
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Modifiers, NodeId, Point, PointerButton, SemanticAction};

    #[test]
    fn switches_cleanly_between_keyboard_and_pointer_modalities() {
        let mut fv = FocusVisible::new();
        assert!(!fv.is_focus_visible());
        assert!(fv.is_focus_visible_for(true));

        // Bấm Tab -> hiện focus ring & yêu cầu redraw
        let eff = fv.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(eff, vec![Effect::RequestRedraw]);
        assert!(fv.is_focus_visible());
        assert_eq!(fv.modality(), InteractionModality::Keyboard);

        // Bấm phím tiếp theo không phát thừa RequestRedraw
        let eff2 = fv.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(eff2.is_empty());

        // Click chuột -> ẩn focus ring cho nút thường, vẫn hiện cho TextInput
        let eff3 = fv.handle_event(&InputEvent::PointerDown {
            position: Point { x: 10.0, y: 10.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert_eq!(eff3, vec![Effect::RequestRedraw]);
        assert!(!fv.is_focus_visible());
        assert!(fv.is_focus_visible_for(true));
    }

    #[test]
    fn preserves_modality_across_window_blur_and_semantic_action() {
        let mut fv = FocusVisible::new();
        let _ = fv.handle_event(&InputEvent::SemanticAction {
            target: NodeId(2),
            action: SemanticAction::Focus,
        });
        assert!(fv.is_focus_visible());

        // Mất focus cửa sổ -> tạm ẩn ring
        let _ = fv.handle_event(&InputEvent::WindowFocused(false));
        assert!(!fv.is_focus_visible());
        assert!(!fv.is_focus_visible_for(true));

        // Quay lại cửa sổ -> khôi phục đúng Keyboard focus ring!
        let eff = fv.handle_event(&InputEvent::WindowFocused(true));
        assert_eq!(eff, vec![Effect::RequestRedraw]);
        assert!(fv.is_focus_visible());
    }
}
