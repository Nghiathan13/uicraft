//! Behavior `CanvasViewport`: Điều khiển trực tiếp **Pan & Zoom 2D** (kiểu Figma / tldraw / Node Editor)
//! — 0 deps, Sans-I/O, giữ cố định điểm thế giới ngay dưới con trỏ chuột khi zoom!
//!
//! Spec: Figma / tldraw 2D Direct Manipulation Viewport (cursor-anchored zoom, pan capture, fit-bounds)

use crate::{Effect, InputEvent, Key, NodeId, Point, PointerButton, Rect, Size};

/// Tùy chọn giới hạn tỷ lệ zoom và tốc độ thu phóng của [`CanvasViewport`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasOptions {
    pub min_zoom: f64,
    pub max_zoom: f64,
    /// Hệ số zoom cho mỗi bước cuộn chuột (vd `1.12`).
    pub wheel_zoom_step: f64,
    /// Nút chuột kích hoạt kéo pan (mặc định `PointerButton::Middle`, hoặc `Primary` khi ở chế độ Hand tool).
    pub pan_button: PointerButton,
}

impl Default for CanvasOptions {
    fn default() -> Self {
        Self {
            min_zoom: 0.1,
            max_zoom: 16.0,
            wheel_zoom_step: 1.12,
            pan_button: PointerButton::Primary,
        }
    }
}

/// Bộ điều khiển camera 2D (pan, zoom-around-cursor, fit-bounds, screen↔world transforms).
#[derive(Debug, Clone)]
pub struct CanvasViewport {
    id: NodeId,
    options: CanvasOptions,
    /// Tọa độ gốc thế giới `(0, 0)` quy đổi ra tọa độ màn hình (logical px).
    offset: Point,
    zoom: f64,
    panning: bool,
    last_pointer: Point,
}

impl CanvasViewport {
    pub fn new(id: NodeId, options: CanvasOptions) -> Self {
        Self {
            id,
            options,
            offset: Point::default(),
            zoom: 1.0_f64.clamp(options.min_zoom, options.max_zoom),
            panning: false,
            last_pointer: Point::default(),
        }
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn offset(&self) -> Point {
        self.offset
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn is_panning(&self) -> bool {
        self.panning
    }

    /// Đổi tọa độ màn hình (screen logical px) sang tọa độ thế giới (world).
    #[inline]
    pub fn screen_to_world(&self, screen: Point) -> Point {
        Point {
            x: (screen.x - self.offset.x) / self.zoom,
            y: (screen.y - self.offset.y) / self.zoom,
        }
    }

    /// Đổi tọa độ thế giới (world) sang tọa độ màn hình (screen logical px).
    #[inline]
    pub fn world_to_screen(&self, world: Point) -> Point {
        Point {
            x: world.x * self.zoom + self.offset.x,
            y: world.y * self.zoom + self.offset.y,
        }
    }

    /// Đổi hình chữ nhật thế giới sang tọa độ màn hình sau pan/zoom.
    #[inline]
    pub fn world_rect_to_screen(&self, rect: Rect) -> Rect {
        let tl = self.world_to_screen(Point {
            x: rect.x,
            y: rect.y,
        });
        Rect {
            x: tl.x,
            y: tl.y,
            width: rect.width * self.zoom,
            height: rect.height * self.zoom,
        }
    }

    /// Dịch camera thêm `(dx, dy)` theo đơn vị màn hình.
    pub fn pan_by(&mut self, dx: f64, dy: f64) -> Vec<Effect> {
        if dx == 0.0 && dy == 0.0 {
            return Vec::new();
        }
        self.offset.x += dx;
        self.offset.y += dy;
        vec![Effect::RequestRedraw]
    }

    /// Thu phóng theo hệ số `factor` tại tâm `screen_anchor` sao cho điểm thế giới dưới con trỏ
    /// giữ nguyên tuyệt đối tọa độ màn hình!
    pub fn zoom_at(&mut self, screen_anchor: Point, factor: f64) -> Vec<Effect> {
        if !factor.is_finite() || factor <= 0.0 {
            return Vec::new();
        }
        let next_zoom = (self.zoom * factor).clamp(self.options.min_zoom, self.options.max_zoom);
        if (next_zoom - self.zoom).abs() < 1e-9 {
            return Vec::new();
        }
        let world_before = self.screen_to_world(screen_anchor);
        self.zoom = next_zoom;
        self.offset.x = screen_anchor.x - world_before.x * self.zoom;
        self.offset.y = screen_anchor.y - world_before.y * self.zoom;
        vec![Effect::RequestRedraw]
    }

    /// Đặt lại camera về `(0, 0)` và `zoom = 1.0`.
    pub fn reset(&mut self) -> Vec<Effect> {
        self.offset = Point::default();
        self.zoom = 1.0_f64.clamp(self.options.min_zoom, self.options.max_zoom);
        self.panning = false;
        vec![Effect::RequestRedraw]
    }

    /// Tự động căn giữa và co giãn camera để chứa trọn `content_bounds` trong `viewport` với lề `padding`.
    pub fn fit_bounds(
        &mut self,
        content_bounds: Rect,
        viewport: Size,
        padding: f64,
    ) -> Vec<Effect> {
        if content_bounds.width <= 0.0 || content_bounds.height <= 0.0 {
            return Vec::new();
        }
        let avail_w = (viewport.width - padding * 2.0).max(1.0);
        let avail_h = (viewport.height - padding * 2.0).max(1.0);
        let scale = (avail_w / content_bounds.width)
            .min(avail_h / content_bounds.height)
            .clamp(self.options.min_zoom, self.options.max_zoom);

        self.zoom = scale;
        let cx_world = content_bounds.x + content_bounds.width * 0.5;
        let cy_world = content_bounds.y + content_bounds.height * 0.5;
        self.offset = Point {
            x: viewport.width * 0.5 - cx_world * scale,
            y: viewport.height * 0.5 - cy_world * scale,
        };
        vec![Effect::RequestRedraw]
    }

    /// Xử lý sự kiện chuột (kéo pan), con lăn (pan / zoom khi giữ `zoom_modifier`), và phím tắt (`+`/`-`/`0`).
    pub fn handle_event(&mut self, event: &InputEvent, zoom_modifier_active: bool) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *target == Some(self.id) && *button == self.options.pan_button => {
                self.panning = true;
                self.last_pointer = *position;
                vec![Effect::CapturePointer(self.id), Effect::RequestRedraw]
            }
            InputEvent::PointerMoved { position, .. } => {
                let prev = self.last_pointer;
                self.last_pointer = *position;
                if self.panning {
                    return self.pan_by(position.x - prev.x, position.y - prev.y);
                }
                Vec::new()
            }
            InputEvent::PointerUp { button, .. }
                if self.panning && *button == self.options.pan_button =>
            {
                self.panning = false;
                vec![Effect::ReleasePointer(self.id), Effect::RequestRedraw]
            }
            InputEvent::PointerWheel {
                delta_x,
                delta_y,
                target,
            } if *target == Some(self.id) => {
                if zoom_modifier_active {
                    let steps = (*delta_y / 40.0).clamp(-4.0, 4.0);
                    let factor = self.options.wheel_zoom_step.powf(steps);
                    self.zoom_at(self.last_pointer, factor)
                } else {
                    self.pan_by(*delta_x, *delta_y)
                }
            }
            InputEvent::KeyDown { key, modifiers, .. } if modifiers.ctrl || modifiers.meta => {
                match key {
                    Key::Character(s) if s == "+" || s == "=" => {
                        self.zoom_at(self.last_pointer, self.options.wheel_zoom_step)
                    }
                    Key::Character(s) if s == "-" => {
                        self.zoom_at(self.last_pointer, 1.0 / self.options.wheel_zoom_step)
                    }
                    Key::Character(s) if s == "0" => self.reset(),
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) if self.panning => {
                self.panning = false;
                vec![Effect::ReleasePointer(self.id)]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_at_keeps_world_point_under_cursor_invariant() {
        let mut cam = CanvasViewport::new(NodeId(1), CanvasOptions::default());
        let anchor = Point { x: 320.0, y: 180.0 };
        let world_before = cam.screen_to_world(anchor);

        let _ = cam.zoom_at(anchor, 2.5);
        assert!((cam.zoom() - 2.5).abs() < 1e-9);

        let screen_after = cam.world_to_screen(world_before);
        assert!((screen_after.x - anchor.x).abs() < 1e-9);
        assert!((screen_after.y - anchor.y).abs() < 1e-9);
    }

    #[test]
    fn fit_bounds_centers_content_within_viewport() {
        let mut cam = CanvasViewport::new(NodeId(1), CanvasOptions::default());
        let content = Rect {
            x: 100.0,
            y: 50.0,
            width: 400.0,
            height: 200.0,
        };
        let viewport = Size {
            width: 1000.0,
            height: 600.0,
        };
        let _ = cam.fit_bounds(content, viewport, 50.0);
        let screen = cam.world_rect_to_screen(content);
        assert!((screen.x + screen.width * 0.5 - 500.0).abs() < 1e-6);
        assert!((screen.y + screen.height * 0.5 - 300.0).abs() < 1e-6);
    }
}
