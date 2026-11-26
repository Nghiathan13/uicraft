//! Behavior `FormField`: Quản lý vòng đời kiểm tra hợp lệ (`dirty`, `touched`, `submitted`, `error`)
//! cho các trường nhập liệu trong Form mà không làm phiền người dùng trước khi họ nhập xong.
//!
//! Spec: React Aria / Zag.js Form Validation Lifecycle (`dirty`, `touched`, `submitted`)

use crate::{Effect, NodeId};

#[derive(Debug, Clone)]
pub struct FormField {
    id: NodeId,
    required: bool,
    dirty: bool,
    touched: bool,
    submitted: bool,
    error: Option<String>,
}

impl FormField {
    pub fn new(id: NodeId, required: bool) -> Self {
        Self {
            id,
            required,
            dirty: false,
            touched: false,
            submitted: false,
            error: None,
        }
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn is_required(&self) -> bool {
        self.required
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn is_touched(&self) -> bool {
        self.touched
    }

    pub fn is_valid(&self) -> bool {
        self.error.is_none()
    }

    /// Chỉ hiển thị thông báo lỗi sau khi người dùng đã rời trường (`touched`) hoặc bấm Submit!
    pub fn visible_error(&self) -> Option<&str> {
        if self.touched || self.submitted {
            self.error.as_deref()
        } else {
            None
        }
    }

    pub fn mark_changed(&mut self) -> Vec<Effect> {
        self.dirty = true;
        vec![Effect::RequestRedraw]
    }

    pub fn mark_blurred(&mut self) -> Vec<Effect> {
        if !self.touched {
            self.touched = true;
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    pub fn mark_submitted(&mut self) -> Vec<Effect> {
        self.submitted = true;
        vec![Effect::RequestRedraw]
    }

    pub fn set_error(&mut self, error: Option<String>) -> Vec<Effect> {
        if self.error != error {
            self.error = error;
            return vec![Effect::RequestRedraw];
        }
        Vec::new()
    }

    /// Chạy hàm kiểm tra tùy biến; tự kiểm tra `required` nếu chuỗi rỗng.
    pub fn validate<F>(&mut self, value: &str, validator: F) -> bool
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        if self.required && value.trim().is_empty() {
            self.error = Some("Trường này là bắt buộc".to_string());
            return false;
        }
        match validator(value) {
            Ok(()) => {
                self.error = None;
                true
            }
            Err(msg) => {
                self.error = Some(msg);
                false
            }
        }
    }

    pub fn reset(&mut self) -> Vec<Effect> {
        self.dirty = false;
        self.touched = false;
        self.submitted = false;
        self.error = None;
        vec![Effect::RequestRedraw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_error_until_blurred_or_submitted() {
        let mut field = FormField::new(NodeId(1), true);
        let ok = field.validate("abc", |v| {
            if v.contains('@') {
                Ok(())
            } else {
                Err("Email không hợp lệ".into())
            }
        });
        assert!(!ok);
        // Chưa blur/submit -> không làm phiền người dùng đang gõ dở!
        assert_eq!(field.visible_error(), None);

        field.mark_blurred();
        assert_eq!(field.visible_error(), Some("Email không hợp lệ"));

        assert!(field.validate("a@b.com", |v| {
            if v.contains('@') {
                Ok(())
            } else {
                Err("Email không hợp lệ".into())
            }
        }));
        assert_eq!(field.visible_error(), None);
    }
}
