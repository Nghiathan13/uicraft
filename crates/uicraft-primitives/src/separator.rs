//! Static horizontal or vertical divider (WAI-ARIA 1.2 `separator`).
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

    /// Provide an optional name for a structural separator. Decorative lines are omitted.
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> Option<SemanticsNode> {
        if self.decorative {
            None
        } else {
            Some(
                SemanticsNode::new(self.id, Role::Separator, label)
                    .with_orientation(self.orientation)
                    .with_bounds(bounds),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_separator_preserves_orientation_and_can_be_decorative() {
        for (separator, orientation) in [
            (Separator::horizontal(NodeId(1)), Orientation::Horizontal),
            (Separator::vertical(NodeId(2)), Orientation::Vertical),
        ] {
            let bounds = Rect {
                width: 10.0,
                height: 10.0,
                ..Rect::default()
            };
            let node = separator.semantics_node("", bounds).unwrap();
            assert_eq!(node.role, Role::Separator);
            assert_eq!(node.orientation, Some(orientation));
            assert_eq!(node.bounds, bounds);
            assert!(!node.focusable);
            assert!(
                separator
                    .with_decorative(true)
                    .semantics_node("", bounds)
                    .is_none()
            );
        }
    }
}
