//! Primitive `Avatar` (Ảnh đại diện kèm fallback chữ viết tắt tự động — chuẩn Ark UI / UI SDK):
//! - Quản lý máy trạng thái tải ảnh (`Idle` → `Loading` → `Loaded` | `Fallback`).
//! - Tự rút gọn chữ viết tắt UTF-8 từ tên đầy đủ (vd `"Thân Minh Nghĩa"` → `"TN"`).
//! - Auto-Semantics WAI-ARIA 1.2 (`Role::Label` với mô tả `alt`).
//!
//! Spec: Ark UI / Radix / Vercel UI SDK Avatar

use uicraft_behaviors::{Effect, NodeId, Rect, Role, SemanticsNode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarStatus {
    Idle,
    Loading,
    Loaded,
    Fallback,
}

#[derive(Debug, Clone)]
pub struct Avatar {
    id: NodeId,
    name: String,
    src: Option<String>,
    status: AvatarStatus,
}

impl Avatar {
    pub fn new(id: NodeId, name: impl Into<String>, src: Option<impl Into<String>>) -> Self {
        let src = src.map(Into::into).filter(|s| !s.trim().is_empty());
        let status = if src.is_some() {
            AvatarStatus::Loading
        } else {
            AvatarStatus::Fallback
        };
        Self {
            id,
            name: name.into(),
            src,
            status,
        }
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn src(&self) -> Option<&str> {
        self.src.as_deref()
    }

    pub fn status(&self) -> AvatarStatus {
        self.status
    }

    pub fn shows_image(&self) -> bool {
        self.status == AvatarStatus::Loaded
    }

    pub fn mark_loaded(&mut self) -> Vec<Effect> {
        if self.status != AvatarStatus::Loaded {
            self.status = AvatarStatus::Loaded;
            return vec![Effect::RequestRedraw];
        }
        Vec::new()
    }

    pub fn mark_error(&mut self) -> Vec<Effect> {
        if self.status != AvatarStatus::Fallback {
            self.status = AvatarStatus::Fallback;
            return vec![Effect::RequestRedraw];
        }
        Vec::new()
    }

    pub fn set_src(&mut self, src: Option<impl Into<String>>) -> Vec<Effect> {
        self.src = src.map(Into::into).filter(|s| !s.trim().is_empty());
        self.status = if self.src.is_some() {
            AvatarStatus::Loading
        } else {
            AvatarStatus::Fallback
        };
        vec![Effect::RequestRedraw]
    }

    /// Tự trích xuất tối đa 2 chữ cái viết tắt (hỗ trợ đầy đủ Unicode / tiếng Việt).
    pub fn initials(&self) -> String {
        let words: Vec<&str> = self.name.split_whitespace().collect();
        match words.as_slice() {
            [] => "?".to_string(),
            [single] => single
                .chars()
                .take(2)
                .flat_map(char::to_uppercase)
                .collect(),
            [first, .., last] => {
                let mut out = String::new();
                if let Some(c) = first.chars().next() {
                    out.extend(c.to_uppercase());
                }
                if let Some(c) = last.chars().next() {
                    out.extend(c.to_uppercase());
                }
                out
            }
        }
    }

    pub fn semantics_node(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::Label, self.name.clone()).with_bounds(bounds)
    }
}
