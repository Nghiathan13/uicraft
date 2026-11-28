//! Quản lý đa cửa sổ (Multi-Window) độc lập hệ điều hành cho `uicraft-runtime`.
//!
//! [`WindowId`] hoàn toàn tách biệt khỏi `winit::window::WindowId` để giữ API sạch,
//! deterministic trong [`crate::TestHarness`] và không làm rò rỉ kiểu backend ra ngoài.

use std::collections::HashMap;

use uicraft_behaviors::{ColorScheme, Size};

use crate::scene::Color;

/// Màu nền mặc định của cửa sổ trống theo giao diện hệ điều hành (OS Dark/Light theme):
/// - `ColorScheme::Light` → `#ffffff` (`rgb(255, 255, 255)`)
/// - `ColorScheme::Dark` / `NoPreference` → `#09090b` (`rgb(9, 9, 11)`)
#[inline]
pub const fn default_canvas_color(scheme: ColorScheme) -> Color {
    match scheme {
        ColorScheme::Light => Color::from_rgb8(255, 255, 255),
        ColorScheme::Dark | ColorScheme::NoPreference => Color::from_rgb8(9, 9, 11),
    }
}

/// Định danh cửa sổ độc lập backend trong UICraft.
///
/// Cửa sổ chính khởi tạo bởi `uicraft::run(...)` luôn mang [`WindowId::PRIMARY`] (`WindowId(0)`).
/// Các cửa sổ phụ (Inspector, Settings, Palette, Tool Window, Detached Tab) sử dụng ID `>= 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct WindowId(pub u64);

impl WindowId {
    /// Cửa sổ chính mặc định của ứng dụng.
    pub const PRIMARY: Self = Self(0);

    /// Trả về `true` nếu đây là cửa sổ chính (`WindowId::PRIMARY`).
    #[inline]
    pub const fn is_primary(self) -> bool {
        self.0 == 0
    }
}

/// Siêu dữ liệu trạng thái của một cửa sổ đang mở.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub viewport: Size,
    pub focused: bool,
}

impl WindowInfo {
    pub fn new(id: WindowId, title: impl Into<String>, viewport: Size) -> Self {
        Self {
            id,
            title: title.into(),
            viewport,
            focused: false,
        }
    }
}

/// Bộ quản lý danh sách cửa sổ logic (dùng được ở cả OS Runtime lẫn Headless `TestHarness`).
#[derive(Debug, Clone, Default)]
pub struct WindowManager {
    windows: HashMap<WindowId, WindowInfo>,
    focused: Option<WindowId>,
    next_id: u64,
}

impl WindowManager {
    pub fn new() -> Self {
        Self {
            windows: HashMap::new(),
            focused: None,
            next_id: 1,
        }
    }

    /// Cấp phát một [`WindowId`] phụ mới duy nhất (`>= 1`).
    pub fn allocate_id(&mut self) -> WindowId {
        let mut candidate = self.next_id.max(1);
        while self.windows.contains_key(&WindowId(candidate)) {
            candidate = candidate.saturating_add(1);
        }
        self.next_id = candidate.saturating_add(1);
        WindowId(candidate)
    }

    /// Đăng ký hoặc cập nhật thông tin một cửa sổ đang mở.
    pub fn register(&mut self, mut info: WindowInfo) {
        if info.id.0 >= self.next_id {
            self.next_id = info.id.0.saturating_add(1);
        }
        if info.focused {
            for existing in self.windows.values_mut() {
                existing.focused = false;
            }
            self.focused = Some(info.id);
        } else if self.focused.is_none() {
            info.focused = true;
            self.focused = Some(info.id);
        }
        self.windows.insert(info.id, info);
    }

    /// Gỡ cửa sổ đã đóng khỏi danh sách quản lý.
    pub fn remove(&mut self, id: WindowId) -> Option<WindowInfo> {
        let removed = self.windows.remove(&id);
        if self.focused == Some(id) {
            self.focused = self.ids().into_iter().next();
            if let Some(next) = self.focused
                && let Some(info) = self.windows.get_mut(&next)
            {
                info.focused = true;
            }
        }
        removed
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.windows.contains_key(&id)
    }

    pub fn get(&self, id: WindowId) -> Option<&WindowInfo> {
        self.windows.get(&id)
    }

    pub fn get_mut(&mut self, id: WindowId) -> Option<&mut WindowInfo> {
        self.windows.get_mut(&id)
    }

    /// Cập nhật trạng thái focus của cửa sổ `id`.
    pub fn set_focused(&mut self, id: WindowId, focused: bool) {
        if focused {
            for (win_id, info) in &mut self.windows {
                info.focused = *win_id == id;
            }
            if self.windows.contains_key(&id) {
                self.focused = Some(id);
            }
        } else {
            if let Some(info) = self.windows.get_mut(&id) {
                info.focused = false;
            }
            if self.focused == Some(id) {
                self.focused = None;
            }
        }
    }

    pub fn focused(&self) -> Option<WindowId> {
        self.focused
    }

    /// Danh sách [`WindowId`] đang mở theo thứ tự tăng dần deterministic.
    pub fn ids(&self) -> Vec<WindowId> {
        let mut ids: Vec<WindowId> = self.windows.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_manager_tracks_allocation_focus_and_removal() {
        let mut mgr = WindowManager::new();
        assert!(mgr.is_empty());

        mgr.register(WindowInfo::new(
            WindowId::PRIMARY,
            "Main",
            Size {
                width: 1200.0,
                height: 800.0,
            },
        ));
        assert_eq!(mgr.focused(), Some(WindowId::PRIMARY));

        let inspector = mgr.allocate_id();
        assert_eq!(inspector, WindowId(1));
        assert!(!inspector.is_primary());

        let mut info = WindowInfo::new(
            inspector,
            "Inspector",
            Size {
                width: 400.0,
                height: 600.0,
            },
        );
        info.focused = true;
        mgr.register(info);

        assert_eq!(mgr.ids(), vec![WindowId::PRIMARY, WindowId(1)]);
        assert_eq!(mgr.focused(), Some(WindowId(1)));
        assert!(!mgr.get(WindowId::PRIMARY).unwrap().focused);

        mgr.remove(WindowId(1));
        assert_eq!(mgr.ids(), vec![WindowId::PRIMARY]);
        assert_eq!(mgr.focused(), Some(WindowId::PRIMARY));
        assert!(mgr.get(WindowId::PRIMARY).unwrap().focused);
    }

    #[test]
    fn default_canvas_color_tracks_os_color_scheme() {
        assert_eq!(
            default_canvas_color(ColorScheme::Dark),
            Color::from_rgb8(9, 9, 11)
        );
        assert_eq!(
            default_canvas_color(ColorScheme::NoPreference),
            Color::from_rgb8(9, 9, 11)
        );
        assert_eq!(
            default_canvas_color(ColorScheme::Light),
            Color::from_rgb8(255, 255, 255)
        );
    }
}
