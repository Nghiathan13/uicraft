//! Primitive `Avatar` (Ảnh đại diện kèm fallback chữ viết tắt tự động — chuẩn Ark UI / UI SDK):
//! - Quản lý máy trạng thái tải ảnh (`Idle` → `Loading` → `Loaded` | `Fallback`).
//! - Tự rút gọn chữ viết tắt UTF-8 từ tên đầy đủ (vd `"Thân Minh Nghĩa"` → `"TN"`).
//! - Named image accessibility for an informative avatar, with a decorative opt-out.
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
    decorative: bool,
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
            decorative: false,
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

    pub const fn with_decorative(mut self, decorative: bool) -> Self {
        self.decorative = decorative;
        self
    }

    pub fn mark_loaded(&mut self) -> Vec<Effect> {
        if self.src.is_some() && self.status != AvatarStatus::Loaded {
            self.status = AvatarStatus::Loaded;
            return vec![Effect::RequestRedraw];
        }
        Vec::new()
    }

    /// Apply a load result only if the requested source is still current.
    pub fn mark_loaded_for(&mut self, source: &str) -> Vec<Effect> {
        if self.src() == Some(source) {
            self.mark_loaded()
        } else {
            Vec::new()
        }
    }

    pub fn mark_error(&mut self) -> Vec<Effect> {
        if self.status != AvatarStatus::Fallback {
            self.status = AvatarStatus::Fallback;
            return vec![Effect::RequestRedraw];
        }
        Vec::new()
    }

    pub fn mark_error_for(&mut self, source: &str) -> Vec<Effect> {
        if self.src() == Some(source) {
            self.mark_error()
        } else {
            Vec::new()
        }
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
        let name = if self.name.trim().is_empty() {
            "Unnamed profile"
        } else {
            self.name.trim()
        };
        SemanticsNode::new(self.id, Role::Image, name.to_owned()).with_bounds(bounds)
    }

    pub fn informative_semantics(&self, bounds: Rect) -> Option<SemanticsNode> {
        (!self.decorative).then(|| self.semantics_node(bounds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_ignores_stale_image_results_and_preserves_its_accessible_name() {
        let mut avatar = Avatar::new(NodeId(1), "  An Nguyễn  ", Some("first.rgba"));
        avatar.set_src(Some("second.rgba"));
        assert!(avatar.mark_loaded_for("first.rgba").is_empty());
        assert_eq!(avatar.status(), AvatarStatus::Loading);
        avatar.mark_loaded_for("second.rgba");
        assert!(avatar.shows_image());
        let loaded = avatar.informative_semantics(Rect::default()).unwrap();
        assert_eq!(loaded.role, Role::Image);
        assert_eq!(loaded.label, "An Nguyễn");
        assert!(avatar.mark_error_for("first.rgba").is_empty());
        avatar.mark_error_for("second.rgba");
        assert_eq!(
            avatar.informative_semantics(Rect::default()).unwrap().label,
            loaded.label
        );
        avatar.set_src(None::<String>);
        assert!(avatar.mark_loaded().is_empty());
        assert!(!avatar.shows_image());
        assert!(
            avatar
                .with_decorative(true)
                .informative_semantics(Rect::default())
                .is_none()
        );
    }
}
