//! **Declarative Primitive Composition (`define_primitive!` + [`ComposedPrimitive`])** —
//! tương đương `definePrimitive(...)` của `vercel-labs/ui`, thuần Sans-I/O & 0 runtime deps.
//!
//! Spec: Vercel UI SDK `definePrimitive` + Reka UI Parts Composition
//!
//! Mục tiêu: Cho phép cả người lẫn AI Agent lắp ghép nhanh một custom primitive mới từ 30
//! behaviors nguyên tử (vd `SearchField` = `TextInput` + `Button` + `FocusRecovery`) với:
//! - Cấp phát [`NodeId`] tất định theo slot qua [`SlotIds`] (không phải tự đặt hàng loạt hằng số).
//! - Khai báo điều kiện hiển thị từng slot (`.present(bool)` — ẩn/hiện tự động không boilerplate).
//! - Auto-Semantics WAI-ARIA 1.2 & cờ trạng thái [`SlotFlags`] đồng bộ 1-1 với `PartStateFlags`.
//! - Gắn trực tiếp vào `UnstyledTree::mount_primitive(...)` ở `uicraft-runtime` (tương đương `createParts`).

use std::borrow::Cow;
use std::ops::{BitAnd, BitOr, BitOrAssign};

use crate::{Effect, InputEvent, NodeId, Rect, Role, SemanticsNode, Timestamp};

/// Bộ cấp phát [`NodeId`] tất định cho các slot của 1 [`ComposedPrimitive`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotIds {
    base: u64,
}

impl SlotIds {
    #[inline]
    pub const fn new(base: NodeId) -> Self {
        Self { base: base.0 }
    }

    #[inline]
    pub const fn base(self) -> NodeId {
        NodeId(self.base)
    }

    /// Trả về `NodeId` ổn định cho slot thứ `index` (`base + index`).
    #[inline]
    pub const fn slot(self, index: u64) -> NodeId {
        NodeId(self.base.saturating_add(index))
    }
}

/// Bộ cờ trạng thái 16-bit độc lập renderer (ánh xạ 1-1 với `PartStateFlags` ở `uicraft-runtime`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SlotFlags(u16);

impl SlotFlags {
    pub const NONE: Self = Self(0);
    pub const HOVER: Self = Self(1 << 0);
    pub const PRESSED: Self = Self(1 << 1);
    pub const FOCUSED: Self = Self(1 << 2);
    pub const FOCUS_VISIBLE: Self = Self(1 << 3);
    pub const OPEN: Self = Self(1 << 4);
    pub const CHECKED: Self = Self(1 << 5);
    pub const INDETERMINATE: Self = Self(1 << 6);
    pub const SELECTED: Self = Self(1 << 7);
    pub const HIGHLIGHTED: Self = Self(1 << 8);
    pub const DISABLED: Self = Self(1 << 9);
    pub const INVALID: Self = Self(1 << 10);
    pub const READ_ONLY: Self = Self(1 << 11);

    #[inline]
    pub const fn bits(self) -> u16 {
        self.0
    }

    #[inline]
    pub const fn from_bits_truncate(bits: u16) -> Self {
        Self(bits & 0x0FFF)
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn with(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }
}

impl BitOr for SlotFlags {
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for SlotFlags {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for SlotFlags {
    type Output = Self;

    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Đặc tả thuần dữ liệu của một slot trong [`ComposedPrimitive`] (không chứa màu sắc hay layout cứng).
#[derive(Debug, Clone)]
pub struct SlotSpec {
    /// Tên slot ổn định (vd `"root"`, `"input"`, `"clear"`) để khớp với `PartsConfig` / `StyleSheet`.
    pub key: &'static str,
    /// Slot cha trong cùng primitive (`None` = gắn trực tiếp vào `parent` được truyền khi mount).
    pub parent_slot: Option<&'static str>,
    pub id: NodeId,
    /// Nếu `false`, `UnstyledTree::mount_primitive` sẽ tự động bỏ qua (tương đương `present` của UI SDK).
    pub present: bool,
    pub interactive: bool,
    pub is_text_input: bool,
    pub z_index: i32,
    /// Nếu `Some(rect)`, slot được mount ở tầng Overlay/Portal tại tọa độ tuyệt đối `rect`.
    pub overlay_rect: Option<Rect>,
    pub flags: SlotFlags,
    pub progress: f32,
    pub text: Option<Cow<'static, str>>,
    pub role: Role,
    pub label: Cow<'static, str>,
    /// Override `SemanticsNode` tùy chọn (nếu `None`, tự sinh `SemanticsNode::new(id, role, label)`).
    pub semantics: Option<SemanticsNode>,
}

impl SlotSpec {
    /// Tạo slot mới với vai trò WAI-ARIA và nhãn ngữ nghĩa mặc định.
    pub fn new(
        key: &'static str,
        id: NodeId,
        role: Role,
        label: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            key,
            parent_slot: None,
            id,
            present: true,
            interactive: false,
            is_text_input: false,
            z_index: 0,
            overlay_rect: None,
            flags: SlotFlags::NONE,
            progress: 0.0,
            text: None,
            role,
            label: label.into(),
            semantics: None,
        }
    }

    /// Tạo slot container (mặc định không interactive, dùng làm khung nhóm các slot con).
    pub fn container(
        key: &'static str,
        id: NodeId,
        role: Role,
        label: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self::new(key, id, role, label)
    }

    pub fn parent(mut self, parent_slot: &'static str) -> Self {
        self.parent_slot = Some(parent_slot);
        self
    }

    pub fn present(mut self, present: bool) -> Self {
        self.present = present;
        self
    }

    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    pub fn text_input(mut self, is_text_input: bool) -> Self {
        self.is_text_input = is_text_input;
        self
    }

    pub fn z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    pub fn overlay(mut self, rect: Rect) -> Self {
        self.overlay_rect = Some(rect);
        if self.z_index <= 0 {
            self.z_index = 10;
        }
        self
    }

    pub fn state_flag(mut self, flag: SlotFlags, enabled: bool) -> Self {
        self.flags = self.flags.with(flag, enabled);
        self
    }

    pub fn flags(mut self, flags: SlotFlags) -> Self {
        self.flags = flags;
        self
    }

    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress;
        self
    }

    pub fn text(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn semantics(mut self, node: SemanticsNode) -> Self {
        self.semantics = Some(node);
        self
    }

    /// Trả về `SemanticsNode` hoàn chỉnh (ưu tiên override, fallback tự sinh từ `role` + `label`).
    pub fn resolved_semantics(&self) -> SemanticsNode {
        if let Some(node) = &self.semantics {
            node.clone()
        } else {
            let mut node = SemanticsNode::new(self.id, self.role, self.label.clone());
            if self.flags.contains(SlotFlags::DISABLED) {
                node = node.with_disabled(true);
            }
            if self.flags.contains(SlotFlags::READ_ONLY) {
                node = node.with_read_only(true);
            }
            if self.flags.contains(SlotFlags::SELECTED) {
                node = node.with_selected(true);
            }
            if self.flags.contains(SlotFlags::OPEN) {
                node = node.with_expanded(true);
            }
            node
        }
    }
}

/// Giao diện chuẩn cho mọi primitive ghép nối khai báo (từ [`crate::define_primitive!`] hoặc cài thủ công).
pub trait ComposedPrimitive {
    /// Tên định danh của primitive (vd `"search-field"`).
    fn name(&self) -> &'static str;

    /// Xử lý sự kiện Sans-I/O với đồng hồ ảo `now`.
    fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect>;

    /// Trả về danh sách các [`SlotSpec`] mô tả cấu trúc, điều kiện `present`, trạng thái và ngữ nghĩa.
    fn slots(&self) -> Vec<SlotSpec>;
}

/// Macro khai báo nhanh một [`ComposedPrimitive`] theo phong cách `definePrimitive` của `vercel-labs/ui`.
///
/// Tự động sinh:
/// - `struct` lưu `ids: SlotIds` + các trường behavior/state khai báo trong `fields: { ... }`.
/// - Hàm tạo `pub fn new(base_id: NodeId, ...) -> Self` với biến `slot_ids: SlotIds` sẵn trong scope.
/// - Các phương thức `<slot>_id(&self) -> NodeId` cho từng slot khai báo trong `slots: [...]`
///   và `pub fn slot_ids(&self) -> SlotIds`.
/// - Cài đặt hoàn chỉnh [`ComposedPrimitive`].
#[macro_export]
macro_rules! define_primitive {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            name: $prim_name:expr,
            slots: [ $($slot:ident),+ $(,)? ],
            fields: {
                $( $field_vis:vis $field:ident : $field_ty:ty ),* $(,)?
            },
            new($base_id:ident : $crate_node_ty:ty $(, $arg:ident : $arg_ty:ty )* $(,)?) $init_body:block,
            on_event($self_ev:ident, $ev:ident, $now:ident) $ev_body:block,
            slots_spec($self_sl:ident) $slots_body:block $(,)?
        }
    ) => {
        $(#[$meta])*
        $vis struct $name {
            ids: $crate::SlotIds,
            $( $field_vis $field : $field_ty, )*
        }

        impl $name {
            $crate::define_primitive!(@slot_getters 0u64, $vis, $($slot),+);

            #[allow(dead_code)]
            #[inline]
            $vis const fn slot_ids(&self) -> $crate::SlotIds {
                self.ids
            }

            #[allow(dead_code)]
            $vis fn new($base_id: $crate_node_ty $(, $arg: $arg_ty )*) -> Self {
                let ids = $crate::SlotIds::new($base_id);
                let _ = ids;
                let mut instance: Self = $init_body;
                instance.ids = ids;
                instance
            }
        }

        impl $crate::ComposedPrimitive for $name {
            fn name(&self) -> &'static str {
                $prim_name
            }

            fn handle_event(
                &mut $self_ev,
                $ev: &$crate::InputEvent,
                $now: $crate::Timestamp,
            ) -> Vec<$crate::Effect> {
                $ev_body
            }

            fn slots(&$self_sl) -> Vec<$crate::SlotSpec> {
                $slots_body
            }
        }
    };

    (@slot_getters $idx:expr, $vis:vis, $slot:ident) => {
        $crate::define_primitive!(@slot_getter $idx, $vis, $slot);
    };

    (@slot_getters $idx:expr, $vis:vis, $slot:ident, $($rest:ident),+) => {
        $crate::define_primitive!(@slot_getter $idx, $vis, $slot);
        $crate::define_primitive!(@slot_getters ($idx + 1u64), $vis, $($rest),+);
    };

    (@slot_getter $idx:expr, $vis:vis, $slot:ident) => {
        #[allow(dead_code)]
        #[inline]
        $vis const fn $slot(&self) -> $crate::NodeId {
            self.ids.slot($idx)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PressBehavior;

    define_primitive! {
        struct MiniToggle {
            name: "mini-toggle",
            slots: [root_id, trigger_id, badge_id],
            fields: {
                press: PressBehavior,
                active: bool,
            },
            new(base_id: NodeId) {
                Self {
                    ids: SlotIds::new(base_id),
                    press: PressBehavior::new(),
                    active: false,
                }
            },
            on_event(self, event, _now) {
                let trigger = self.trigger_id();
                let mut eff = match event {
                    InputEvent::PointerDown { button, target, .. } => {
                        self.press.pointer_down(*button, *target)
                    }
                    InputEvent::PointerUp { button, target, .. } => {
                        self.press.pointer_up(*button, *target)
                    }
                    _ => Vec::new(),
                };
                if eff.iter().any(|e| matches!(e, Effect::Activated(id) if *id == trigger)) {
                    self.active = !self.active;
                    eff.push(Effect::RequestRedraw);
                }
                eff
            },
            slots_spec(self) {
                vec![
                    SlotSpec::container("root", self.root_id(), Role::Group, "Mini Toggle"),
                    SlotSpec::new("trigger", self.trigger_id(), Role::Button, "Toggle")
                        .parent("root")
                        .interactive(true)
                        .state_flag(SlotFlags::PRESSED, self.press.is_pressed(self.trigger_id()))
                        .state_flag(SlotFlags::CHECKED, self.active)
                        .text(if self.active { "On" } else { "Off" }),
                    SlotSpec::new("badge", self.badge_id(), Role::Label, "Active")
                        .parent("root")
                        .present(self.active)
                        .text("Active"),
                ]
            }
        }
    }

    #[test]
    fn define_primitive_generates_slot_ids_and_conditional_slots() {
        let mut toggle = MiniToggle::new(NodeId(400));
        assert_eq!(toggle.name(), "mini-toggle");
        assert_eq!(toggle.root_id(), NodeId(400));
        assert_eq!(toggle.trigger_id(), NodeId(401));
        assert_eq!(toggle.badge_id(), NodeId(402));

        let initial = toggle.slots();
        assert_eq!(initial.len(), 3);
        assert!(!initial[2].present);

        let eff = toggle.handle_event(
            &InputEvent::PointerDown {
                position: crate::Point::default(),
                button: crate::PointerButton::Primary,
                target: Some(toggle.trigger_id()),
            },
            Timestamp(0),
        );
        assert!(eff.contains(&Effect::RequestRedraw));
        assert!(toggle.slots()[1].flags.contains(SlotFlags::PRESSED));

        let _ = toggle.handle_event(
            &InputEvent::PointerUp {
                position: crate::Point::default(),
                button: crate::PointerButton::Primary,
                target: Some(toggle.trigger_id()),
            },
            Timestamp(10),
        );

        let after = toggle.slots();
        assert!(after[2].present);
        assert!(after[1].flags.contains(SlotFlags::CHECKED));
    }
}
