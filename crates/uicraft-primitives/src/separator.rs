//! Primitive `Separator` (Đường ngăn cách ngang/dọc chuẩn WAI-ARIA — tương đương Radix / UI SDK):
//! - Hỗ trợ `Orientation::Horizontal` / `Vertical`.
//! - Khi `decorative == true`, tự động trả về `None` từ `semantics_node` (không gây nhiễu Screen Reader).
//!
//! Spec: W3C WAI-ARIA 1.2 `separator` + Radix `Separator`

use std::borrow::Cow;

use uicraft_behaviors::{NodeId, Orientation, Rect, Role, SemanticsNode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Separator {
    id: NodeId,
    orientation: Orientation,
    decorative: bool,
}

impl Separator {
    pub const fn horizontal(id: NodeId) -> Self {
        Self {
            id,
            orientation: Orientation::Horizontal,
            decorative: false,
        }
    }

    pub const fn vertical(id: NodeId) -> Self {
        Self {
            id,
            orientation: Orientation::Vertical,
            decorative: false,
        }
    }

    pub const fn with_decorative(mut self, decorative: bool) -> Self {
        self.decorative = decorative;
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub const fn is_decorative(&self) -> bool {
        self.decorative
    }

    /// Trả về `None` nếu `decorative == true` (ẩn khỏi cây Accessibility), ngược lại xuất `SemanticsNode`.
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        if self.decorative {
            None
        } else {
            Some(
                SemanticsNode::new(self.id, Role::Group, label)
                    .with_orientation(self.orientation)
                    .with_bounds(bounds),
            )
        }
    }
}
