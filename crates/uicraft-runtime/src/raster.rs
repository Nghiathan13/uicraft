use uicraft_behaviors::Rect;

use crate::scene::intersect_clip;

/// Text clips are half-open on the device grid, including at half-pixel ties.
pub(crate) fn snap_text_clip(clip: [f32; 4]) -> [f32; 4] {
    clip.map(f32::round)
}

#[derive(Clone, Copy)]
pub(crate) struct RasterClip {
    pub(crate) bounds: [f32; 4],
    pub(crate) rounded_bounds: [f32; 4],
    pub(crate) radius: f32,
}

impl RasterClip {
    pub(crate) const fn root(bounds: [f32; 4]) -> Self {
        Self {
            bounds,
            rounded_bounds: [0.0; 4],
            radius: 0.0,
        }
    }

    pub(crate) fn push(self, rect: Rect, radius: f32, scale: f32) -> Self {
        let next = [
            rect.x as f32 * scale,
            rect.y as f32 * scale,
            (rect.x + rect.width) as f32 * scale,
            (rect.y + rect.height) as f32 * scale,
        ];
        let bounds = intersect_clip(self.bounds, next);
        // A rectangular child restricts the visible area without moving or
        // removing the rounded mask of its ancestor.
        if radius > 0.0 {
            Self {
                bounds,
                rounded_bounds: next,
                radius: radius * scale,
            }
        } else {
            Self { bounds, ..self }
        }
    }
}

/// Rounded shape geometry in physical pixels, shared by painting and damage tracking.
pub(crate) struct RasterRoundedRect {
    pub(crate) outer: Rect,
    pub(crate) radius: f32,
    pub(crate) width: f32,
    pub(crate) aa_outset: f32,
}

impl RasterRoundedRect {
    pub(crate) fn filled_circle(rect: Rect, radius: f32, scale: f32) -> Option<Self> {
        if rect.width <= 0.0
            || rect.width != rect.height
            || radius < rect.width as f32 * 0.5
            || !radius.is_finite()
            || scale <= 0.0
        {
            return None;
        }
        let scale = f64::from(scale);
        let diameter = rect.width * scale;
        let outer = Rect {
            x: rect.x * scale,
            y: rect.y * scale,
            width: diameter,
            height: diameter,
        };
        [outer.x, outer.y, diameter]
            .into_iter()
            .all(f64::is_finite)
            .then_some(Self {
                outer,
                radius: (diameter * 0.5) as f32,
                width: 0.0,
                aa_outset: 0.5,
            })
    }

    pub(crate) fn stroke(rect: Rect, radius: f32, width: f32, scale: f32) -> Option<Self> {
        if rect.width <= 0.0 || rect.height <= 0.0 || width <= 0.0 || scale <= 0.0 {
            return None;
        }
        // Snap the thickness of a border to physical pixels.
        let width = (width * scale).floor().max(1.0);
        if let Some(mut circle) = Self::filled_circle(rect, radius, scale) {
            // Independent edge snapping can stretch a circle along one axis.
            // Preserve the same center and radius as a filled circle.
            circle.width = width;
            return Some(circle);
        }
        let snap = |edge: f64| (edge * f64::from(scale)).round();
        let x = snap(rect.x);
        let y = snap(rect.y);
        let right = snap(rect.x + rect.width);
        let bottom = snap(rect.y + rect.height);
        if ![x, y, right, bottom].into_iter().all(f64::is_finite) {
            return None;
        }
        let outer = Rect {
            x,
            y,
            width: (right - x).max(1.0),
            height: (bottom - y).max(1.0),
        };
        let half_short_side = outer.width.min(outer.height) as f32 * 0.5;
        let radius = (radius * scale).clamp(0.0, half_short_side);
        Some(Self {
            outer,
            radius,
            width,
            aa_outset: 0.0,
        })
    }

    pub(crate) fn paint_bounds(&self) -> [f32; 4] {
        let outer = self.outer;
        let pad = self.aa_outset;
        [
            outer.x as f32 - pad,
            outer.y as f32 - pad,
            (outer.x + outer.width) as f32 + pad,
            (outer.y + outer.height) as f32 + pad,
        ]
    }

    /// A fill or a stroke reaching the center has no hole.
    pub(crate) fn inner(&self) -> Option<Rect> {
        let inset = f64::from(self.width);
        let width = self.outer.width - 2.0 * inset;
        let height = self.outer.height - 2.0 * inset;
        (inset > 0.0 && width > 0.0 && height > 0.0).then_some(Rect {
            x: self.outer.x + inset,
            y: self.outer.y + inset,
            width,
            height,
        })
    }

    pub(crate) fn inner_radius(&self) -> f32 {
        (self.radius - self.width).max(0.0)
    }
}
