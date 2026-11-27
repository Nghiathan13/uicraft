//! Khay hệ thống (System Tray) và thanh thực đơn gốc (Native Menubar) cho ứng dụng desktop.
//!
//! - Các kiểu mô tả (`NativeMenuId`, `NativeMenuItem`, `NativeMenuBar`, `TraySpec`) và
//!   [`TrayController`] luôn khả dụng với 0 dependency bổ sung, cho phép kiểm thử đầy đủ
//!   trên `TestHarness` headless kèm đồng bộ qua [`crate::EventProxy`].
//! - Bật feature opt-in `tray` để gắn trực tiếp khay hệ thống thật qua `tray-icon`
//!   (backend KSNI thuần Rust D-Bus trên Linux — không cần GTK/libxdo; Cocoa trên macOS; Win32 trên Windows).

use crate::{EventProxy, ImageData};

/// Định danh duy nhất cho một mục trong Native Menubar hoặc System Tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NativeMenuId(pub u64);

/// Một mục trong thanh thực đơn gốc hoặc thực đơn ngữ cảnh của System Tray.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeMenuItem {
    Action {
        id: NativeMenuId,
        label: String,
        enabled: bool,
    },
    Checkbox {
        id: NativeMenuId,
        label: String,
        checked: bool,
        enabled: bool,
    },
    Separator,
    Submenu {
        label: String,
        items: Vec<NativeMenuItem>,
    },
}

impl NativeMenuItem {
    pub fn action(id: NativeMenuId, label: impl Into<String>) -> Self {
        Self::Action {
            id,
            label: label.into(),
            enabled: true,
        }
    }

    pub fn checkbox(id: NativeMenuId, label: impl Into<String>, checked: bool) -> Self {
        Self::Checkbox {
            id,
            label: label.into(),
            checked,
            enabled: true,
        }
    }

    pub fn separator() -> Self {
        Self::Separator
    }

    pub fn submenu(label: impl Into<String>, items: Vec<NativeMenuItem>) -> Self {
        Self::Submenu {
            label: label.into(),
            items,
        }
    }
}

/// Mô hình thanh thực đơn gốc cấp ứng dụng (`File`, `Edit`, `View`, `Help`...).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NativeMenuBar {
    pub menus: Vec<NativeMenuItem>,
}

impl NativeMenuBar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_submenu(mut self, label: impl Into<String>, items: Vec<NativeMenuItem>) -> Self {
        self.menus.push(NativeMenuItem::submenu(label, items));
        self
    }

    pub fn find_item(&self, id: NativeMenuId) -> Option<&NativeMenuItem> {
        find_item_in(&self.menus, id)
    }

    pub fn set_checked(&mut self, id: NativeMenuId, checked: bool) -> bool {
        set_checked_in(&mut self.menus, id, checked)
    }

    pub fn set_enabled(&mut self, id: NativeMenuId, enabled: bool) -> bool {
        set_enabled_in(&mut self.menus, id, enabled)
    }

    pub fn action_count(&self) -> usize {
        count_actions(&self.menus)
    }
}

/// Cấu hình khai báo biểu tượng & thực đơn khay hệ thống (System Tray).
#[derive(Debug, Clone)]
pub struct TraySpec {
    pub tooltip: String,
    pub icon: Option<ImageData>,
    pub menu: Vec<NativeMenuItem>,
}

impl TraySpec {
    pub fn new(tooltip: impl Into<String>) -> Self {
        Self {
            tooltip: tooltip.into(),
            icon: None,
            menu: Vec::new(),
        }
    }

    pub fn with_icon(mut self, icon: ImageData) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn with_menu(mut self, menu: Vec<NativeMenuItem>) -> Self {
        self.menu = menu;
        self
    }
}

/// Bộ điều khiển trạng thái khay hệ thống độc lập OS (hoạt động cả headless lẫn OS backend).
pub struct TrayController {
    spec: TraySpec,
    visible: bool,
    proxy: Option<EventProxy>,
    action_history: Vec<NativeMenuId>,
}

impl TrayController {
    pub fn new(spec: TraySpec) -> Self {
        Self {
            spec,
            visible: true,
            proxy: None,
            action_history: Vec::new(),
        }
    }

    /// Gắn [`EventProxy`] để mỗi khi người dùng bấm mục trong khay hệ thống, UI thread
    /// được đánh thức ngay bằng `InputEvent::UserWakeup(id.0)`.
    pub fn with_event_proxy(mut self, proxy: EventProxy) -> Self {
        self.proxy = Some(proxy);
        self
    }

    pub fn set_event_proxy(&mut self, proxy: EventProxy) {
        self.proxy = Some(proxy);
    }

    pub fn tooltip(&self) -> &str {
        &self.spec.tooltip
    }

    pub fn set_tooltip(&mut self, tooltip: impl Into<String>) {
        self.spec.tooltip = tooltip.into();
    }

    pub fn menu(&self) -> &[NativeMenuItem] {
        &self.spec.menu
    }

    pub fn set_menu(&mut self, menu: Vec<NativeMenuItem>) {
        self.spec.menu = menu;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn action_history(&self) -> &[NativeMenuId] {
        &self.action_history
    }

    pub fn clear_history(&mut self) {
        self.action_history.clear();
    }

    pub fn find_item(&self, id: NativeMenuId) -> Option<&NativeMenuItem> {
        find_item_in(&self.spec.menu, id)
    }

    pub fn set_enabled(&mut self, id: NativeMenuId, enabled: bool) -> bool {
        set_enabled_in(&mut self.spec.menu, id, enabled)
    }

    /// Kích hoạt một mục menu (cập nhật checkbox nếu có, ghi lịch sử và gọi `EventProxy::wake`).
    /// Trả về `false` nếu mục không tồn tại hoặc đang bị tắt (`enabled == false`).
    pub fn trigger_action(&mut self, id: NativeMenuId) -> bool {
        let Some(activated) = activate_item_in(&mut self.spec.menu, id) else {
            return false;
        };
        if !activated {
            return false;
        }
        self.action_history.push(id);
        if let Some(proxy) = &self.proxy {
            let _ = proxy.wake(id.0);
        }
        true
    }

    /// Khởi tạo biểu tượng khay hệ thống thật trên OS (yêu cầu feature `tray`).
    #[cfg(feature = "tray")]
    pub fn build_os_tray(&self) -> Result<OsTrayHandle, String> {
        OsTrayHandle::from_spec(&self.spec)
    }

    /// Thu thập toàn bộ sự kiện bấm menu từ khay hệ thống OS (yêu cầu feature `tray`) và
    /// đẩy qua [`Self::trigger_action`].
    #[cfg(feature = "tray")]
    pub fn poll_os_menu_events(&mut self) -> Vec<NativeMenuId> {
        let mut triggered = Vec::new();
        while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            if let Ok(raw) = event.id.0.parse::<u64>() {
                let id = NativeMenuId(raw);
                if self.trigger_action(id) {
                    triggered.push(id);
                }
            }
        }
        triggered
    }
}

/// Tay cầm giữ sống biểu tượng khay hệ thống OS (khi bật feature `tray`).
#[cfg(feature = "tray")]
pub struct OsTrayHandle {
    tray: tray_icon::TrayIcon,
}

#[cfg(feature = "tray")]
impl OsTrayHandle {
    pub fn from_spec(spec: &TraySpec) -> Result<Self, String> {
        let mut builder = tray_icon::TrayIconBuilder::new().with_tooltip(&spec.tooltip);
        if let Some(img) = &spec.icon {
            let icon = tray_icon::Icon::from_rgba(img.rgba().to_vec(), img.width(), img.height())
                .map_err(|e| format!("tray Icon::from_rgba: {e}"))?;
            builder = builder.with_icon(icon);
        }
        if !spec.menu.is_empty() {
            let menu = build_os_menu(&spec.menu)?;
            builder = builder.with_menu(Box::new(menu));
        }
        let tray = builder
            .build()
            .map_err(|e| format!("TrayIconBuilder::build: {e}"))?;
        Ok(Self { tray })
    }

    pub fn set_tooltip(&self, tooltip: &str) -> Result<(), String> {
        self.tray
            .set_tooltip(Some(tooltip))
            .map_err(|e| format!("TrayIcon::set_tooltip: {e}"))
    }
}

#[cfg(feature = "tray")]
enum OsMenuTarget<'a> {
    Menu(&'a tray_icon::menu::Menu),
    Submenu(&'a tray_icon::menu::Submenu),
}

#[cfg(feature = "tray")]
impl OsMenuTarget<'_> {
    fn append(&self, item: &dyn tray_icon::menu::IsMenuItem) -> Result<(), String> {
        let res = match self {
            Self::Menu(m) => m.append(item),
            Self::Submenu(s) => s.append(item),
        };
        res.map_err(|e| format!("menu append: {e}"))
    }
}

#[cfg(feature = "tray")]
fn build_os_menu(items: &[NativeMenuItem]) -> Result<tray_icon::menu::Menu, String> {
    let menu = tray_icon::menu::Menu::new();
    for item in items {
        append_os_item(&OsMenuTarget::Menu(&menu), item)?;
    }
    Ok(menu)
}

#[cfg(feature = "tray")]
fn append_os_item(parent: &OsMenuTarget<'_>, item: &NativeMenuItem) -> Result<(), String> {
    use tray_icon::menu::{CheckMenuItem, MenuId, MenuItem, PredefinedMenuItem, Submenu};
    match item {
        NativeMenuItem::Action { id, label, enabled } => {
            let mi = MenuItem::with_id(MenuId::new(id.0.to_string()), label, *enabled, None);
            parent.append(&mi)?;
        }
        NativeMenuItem::Checkbox {
            id,
            label,
            checked,
            enabled,
        } => {
            let mi = CheckMenuItem::with_id(
                MenuId::new(id.0.to_string()),
                label,
                *enabled,
                *checked,
                None,
            );
            parent.append(&mi)?;
        }
        NativeMenuItem::Separator => {
            let sep = PredefinedMenuItem::separator();
            parent.append(&sep)?;
        }
        NativeMenuItem::Submenu { label, items } => {
            let sub = Submenu::new(label, true);
            for child in items {
                append_os_item(&OsMenuTarget::Submenu(&sub), child)?;
            }
            parent.append(&sub)?;
        }
    }
    Ok(())
}

fn find_item_in(items: &[NativeMenuItem], id: NativeMenuId) -> Option<&NativeMenuItem> {
    for item in items {
        match item {
            NativeMenuItem::Action { id: item_id, .. }
            | NativeMenuItem::Checkbox { id: item_id, .. }
                if *item_id == id =>
            {
                return Some(item);
            }
            NativeMenuItem::Submenu {
                items: children, ..
            } => {
                if let Some(found) = find_item_in(children, id) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

fn set_checked_in(items: &mut [NativeMenuItem], id: NativeMenuId, checked: bool) -> bool {
    for item in items {
        match item {
            NativeMenuItem::Checkbox {
                id: item_id,
                checked: state,
                ..
            } if *item_id == id => {
                *state = checked;
                return true;
            }
            NativeMenuItem::Submenu {
                items: children, ..
            } => {
                if set_checked_in(children, id, checked) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn set_enabled_in(items: &mut [NativeMenuItem], id: NativeMenuId, enabled: bool) -> bool {
    for item in items {
        match item {
            NativeMenuItem::Action {
                id: item_id,
                enabled: state,
                ..
            }
            | NativeMenuItem::Checkbox {
                id: item_id,
                enabled: state,
                ..
            } if *item_id == id => {
                *state = enabled;
                return true;
            }
            NativeMenuItem::Submenu {
                items: children, ..
            } => {
                if set_enabled_in(children, id, enabled) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn activate_item_in(items: &mut [NativeMenuItem], id: NativeMenuId) -> Option<bool> {
    for item in items {
        match item {
            NativeMenuItem::Action {
                id: item_id,
                enabled,
                ..
            } if *item_id == id => {
                return Some(*enabled);
            }
            NativeMenuItem::Checkbox {
                id: item_id,
                checked,
                enabled,
                ..
            } if *item_id == id => {
                if *enabled {
                    *checked = !*checked;
                    return Some(true);
                }
                return Some(false);
            }
            NativeMenuItem::Submenu {
                items: children, ..
            } => {
                if let Some(res) = activate_item_in(children, id) {
                    return Some(res);
                }
            }
            _ => {}
        }
    }
    None
}

fn count_actions(items: &[NativeMenuItem]) -> usize {
    items
        .iter()
        .map(|item| match item {
            NativeMenuItem::Action { .. } | NativeMenuItem::Checkbox { .. } => 1,
            NativeMenuItem::Separator => 0,
            NativeMenuItem::Submenu {
                items: children, ..
            } => count_actions(children),
        })
        .sum()
}
