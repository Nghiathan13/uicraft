//! **Unstyled Composable Parts Wiring Layer (chuẩn Reka UI)** cho `uicraft-runtime`.
//!
//! Mục tiêu: User chỉ cần lắp các Parts rời + gắn [`Style`] (hoặc **Render Slot** tự vẽ tự do),
//! còn toàn bộ "phần chìm" dưới đây do [`UnstyledTree`] gánh 100% không boilerplate:
//! - Tái sử dụng `TaffyTree` & `SemanticsTree` giữa các frame (zero per-frame realloc).
//! - Tự tính `Rect` tuyệt đối từ `taffy` và tự bơm `bounds` chuẩn vào từng `SemanticsNode`.
//! - Tự động **Z-order Hit-Testing** (Overlay / Portal như Dialog, Select, Menu luôn che nền đúng thứ tự!).
//! - Tích hợp sẵn **`FocusVisible`** (chỉ bật cờ `PartStateFlags::FOCUS_VISIBLE` theo đúng modality Keyboard/Pointer/TextInput).
//! - Hỗ trợ **Render Slot Escape Hatch** (`PartRenderer::custom(...)`) để user sáng tạo giao diện không giới hạn!

use std::borrow::Cow;
use std::collections::HashMap;

use taffy::prelude::{AvailableSpace, NodeId as TaffyNodeId, Style as TaffyStyle, TaffyTree};
use uicraft_behaviors::{
    ComposedPrimitive, Effect, FocusVisible, InputEvent, NodeId, Point, Rect, Role, SemanticsNode,
    SemanticsTree, Size,
};

use crate::scene::PaintCx;
use crate::style::{PartState, PartStateFlags, Style};
use crate::stylesheet::StyleSheet;

/// Hàm vẽ tùy biến (Render Slot Escape Hatch) nhận `PaintCx`, `Rect` sau layout và `PartState` đã giải.
pub type CustomRenderFn = Box<dyn FnMut(&mut PaintCx, Rect, &PartState)>;

/// Cách vẽ của một Unstyled Part: khai báo bằng [`Style`] hoặc Escape Hatch tự vẽ hoàn toàn.
pub enum PartRenderer {
    None,
    Styled(Style),
    Custom(CustomRenderFn),
}

impl PartRenderer {
    pub fn styled(style: Style) -> Self {
        Self::Styled(style)
    }

    pub fn custom<F>(f: F) -> Self
    where
        F: FnMut(&mut PaintCx, Rect, &PartState) + 'static,
    {
        Self::Custom(Box::new(f))
    }
}

/// Khai báo một Unstyled Composable Part (không gắn bất kỳ giao diện/màu mặc định nào!).
pub struct PartSpec {
    pub id: NodeId,
    pub layout: TaffyStyle,
    /// Tầng Z-order (0 = luồng tài liệu bình thường, > 0 = Overlay / Portal như Popover, Dialog, Menu).
    pub z_index: i32,
    /// Có tham gia Hit-Test chuột hay không (mặc định `true` nếu có tương tác).
    pub interactive: bool,
    /// Đánh dấu ô nhập văn bản (để `FocusVisible` luôn hiện dấu tiêu điểm chuẩn W3C `:focus-visible`).
    pub is_text_input: bool,
    pub state: PartState,
    pub text: Option<Cow<'static, str>>,
    /// `SemanticsNode` do Auto-Semantics của primitive xuất ra (`bounds` sẽ tự được điền từ Taffy!).
    pub semantics: Option<SemanticsNode>,
    pub renderer: PartRenderer,
}

impl PartSpec {
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            layout: TaffyStyle::default(),
            z_index: 0,
            interactive: false,
            is_text_input: false,
            state: PartState::new(),
            text: None,
            semantics: None,
            renderer: PartRenderer::None,
        }
    }

    pub fn layout(mut self, layout: TaffyStyle) -> Self {
        self.layout = layout;
        self
    }

    pub fn z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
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

    pub fn state(mut self, state: PartState) -> Self {
        self.state = state;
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

    pub fn style(mut self, style: Style) -> Self {
        self.renderer = PartRenderer::Styled(style);
        self
    }

    /// Escape Hatch toàn phần: user toàn quyền vẽ tự do lên `PaintCx` với `Rect` & `PartState`!
    pub fn render_slot<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut PaintCx, Rect, &PartState) + 'static,
    {
        self.renderer = PartRenderer::custom(f);
        self
    }
}

struct PartRecord {
    spec: PartSpec,
    taffy_node: Option<TaffyNodeId>,
    fixed_rect: Option<Rect>,
    computed_rect: Rect,
    order: usize,
    children_ui_ids: Vec<NodeId>,
}

/// Cây nối Unstyled Parts tái sử dụng bộ nhớ giữa các frame:
/// gánh trọn Taffy Layout + Z-order Hit-Test + `FocusVisible` + Auto-Semantics + Painting!
pub struct UnstyledTree {
    taffy: TaffyTree<()>,
    focus_visible: FocusVisible,
    root_id: NodeId,
    root_label: Cow<'static, str>,
    root_taffy: Option<TaffyNodeId>,
    focused: Option<NodeId>,
    parts: Vec<PartRecord>,
    index_by_id: HashMap<NodeId, usize>,
    paint_order: Vec<usize>,
    semantics_cache: SemanticsTree,
}

impl Default for UnstyledTree {
    fn default() -> Self {
        Self::new(NodeId(0), "Window")
    }
}

impl UnstyledTree {
    pub fn new(root_id: NodeId, root_label: impl Into<Cow<'static, str>>) -> Self {
        let label = root_label.into();
        Self {
            taffy: TaffyTree::with_capacity(128),
            focus_visible: FocusVisible::new(),
            root_id,
            root_label: label,
            root_taffy: None,
            focused: None,
            parts: Vec::with_capacity(64),
            index_by_id: HashMap::with_capacity(64),
            paint_order: Vec::with_capacity(64),
            semantics_cache: SemanticsTree::with_capacity(root_id, 64),
        }
    }

    pub fn focus_visible(&self) -> &FocusVisible {
        &self.focus_visible
    }

    /// Chuyển sự kiện vào `FocusVisible` nội bộ (tự theo dõi Keyboard vs Pointer vs SemanticAction).
    pub fn on_input_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        self.focus_visible.handle_event(event)
    }

    /// Bắt đầu khung hình mới: xóa danh sách part cũ nhưng **giữ nguyên bộ nhớ đã cấp phát**!
    pub fn begin_frame(&mut self, root_style: TaffyStyle, focused: Option<NodeId>) {
        self.taffy.clear();
        self.parts.clear();
        self.index_by_id.clear();
        self.paint_order.clear();
        self.focused = focused;
        self.root_taffy = self.taffy.new_leaf(root_style).ok();
    }

    /// Thêm 1 Unstyled Part nằm trong luồng layout Taffy (nếu `parent == None` thì gắn vào root).
    pub fn add_part(&mut self, parent: Option<NodeId>, spec: PartSpec) -> NodeId {
        let id = spec.id;
        let tnode = self
            .taffy
            .new_leaf(spec.layout.clone())
            .expect("taffy new_leaf");

        if let Some(pid) = parent
            && let Some(&pidx) = self.index_by_id.get(&pid)
        {
            if let Some(ptaffy) = self.parts[pidx].taffy_node {
                let _ = self.taffy.add_child(ptaffy, tnode);
            }
            self.parts[pidx].children_ui_ids.push(id);
        } else if let Some(rtaffy) = self.root_taffy {
            let _ = self.taffy.add_child(rtaffy, tnode);
        }

        let order = self.parts.len();
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            taffy_node: Some(tnode),
            fixed_rect: None,
            computed_rect: Rect::default(),
            order,
            children_ui_ids: Vec::new(),
        });
        id
    }

    /// Thêm 1 Overlay / Portal Part với tọa độ tuyệt đối `rect` (vd kết quả từ `compute_popup_position`,
    /// `Dialog`, `Sheet`, `ContextMenu`) và `z_index` cao hơn nền.
    pub fn add_overlay(&mut self, mut spec: PartSpec, rect: Rect) -> NodeId {
        if spec.z_index <= 0 {
            spec.z_index = 10;
        }
        let id = spec.id;
        let order = self.parts.len();
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            taffy_node: None,
            fixed_rect: Some(rect),
            computed_rect: rect,
            order,
            children_ui_ids: Vec::new(),
        });
        id
    }

    /// Thêm 1 part con đặt theo tọa độ tuyệt đối bên trong 1 Overlay (kế thừa `z_index` của cha).
    pub fn add_overlay_child(
        &mut self,
        parent_overlay: NodeId,
        mut spec: PartSpec,
        rect: Rect,
    ) -> NodeId {
        let parent_z = self
            .index_by_id
            .get(&parent_overlay)
            .map_or(10, |&idx| self.parts[idx].spec.z_index);
        if spec.z_index < parent_z {
            spec.z_index = parent_z;
        }
        let id = spec.id;
        if let Some(&pidx) = self.index_by_id.get(&parent_overlay) {
            self.parts[pidx].children_ui_ids.push(id);
        }
        let order = self.parts.len();
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            taffy_node: None,
            fixed_rect: Some(rect),
            computed_rect: rect,
            order,
            children_ui_ids: Vec::new(),
        });
        id
    }

    /// Chạy Taffy layout 1 lượt, tính `Rect` tuyệt đối cho từng Part, sắp thứ tự Z-order,
    /// và đồng bộ tự động `bounds` vào cây `SemanticsTree`!
    pub fn compute_layout(&mut self, viewport: Size) {
        if let Some(root) = self.root_taffy {
            let _ = self.taffy.compute_layout(
                root,
                taffy::Size {
                    width: AvailableSpace::Definite(viewport.width as f32),
                    height: AvailableSpace::Definite(viewport.height as f32),
                },
            );
            // Tính tọa độ tuyệt đối từ cây Taffy bằng duyệt đệ quy nhẹ
            let mut abs_by_taffy: HashMap<TaffyNodeId, Rect> =
                HashMap::with_capacity(self.parts.len() + 1);
            collect_abs_rects(&self.taffy, root, 0.0, 0.0, &mut abs_by_taffy);
            for rec in &mut self.parts {
                if let Some(fixed) = rec.fixed_rect {
                    rec.computed_rect = fixed;
                } else if let Some(tn) = rec.taffy_node
                    && let Some(&r) = abs_by_taffy.get(&tn)
                {
                    rec.computed_rect = r;
                }
            }
        }

        // Sắp thứ tự vẽ tăng dần theo (z_index, insertion_order) -> Hit-test chỉ cần duyệt ngược!
        self.paint_order.clear();
        self.paint_order.extend(0..self.parts.len());
        self.paint_order
            .sort_by_key(|&i| (self.parts[i].spec.z_index, self.parts[i].order));

        // Tự động đồng bộ SemanticsTree với `bounds` thật vừa tính từ Taffy!
        self.rebuild_semantics(viewport);
    }

    fn rebuild_semantics(&mut self, viewport: Size) {
        self.semantics_cache.reset(self.root_id, self.focused);

        // Chuẩn bị danh sách SemanticsNode đã tự điền `bounds` từ Taffy và tự nối `children`
        // từ quan hệ cha-con của `UnstyledTree` nếu node cha chưa chỉ định `sem.children`.
        let mut owned_children: HashMap<NodeId, ()> = HashMap::new();
        let mut prepared: Vec<SemanticsNode> = Vec::with_capacity(self.parts.len());

        for rec in &self.parts {
            let Some(mut sem) = rec.spec.semantics.clone() else {
                continue;
            };
            if sem.bounds.width <= 0.0 || sem.bounds.height <= 0.0 {
                sem.bounds = rec.computed_rect;
            }
            if sem.children.is_empty() && !rec.children_ui_ids.is_empty() {
                for &child_ui_id in &rec.children_ui_ids {
                    if let Some(&cidx) = self.index_by_id.get(&child_ui_id)
                        && let Some(csem) = &self.parts[cidx].spec.semantics
                    {
                        sem.children.push(csem.id);
                    }
                }
            }
            for &cid in &sem.children {
                owned_children.insert(cid, ());
            }
            prepared.push(sem);
        }

        let mut root_children = Vec::new();
        for sem in &prepared {
            if !owned_children.contains_key(&sem.id) {
                root_children.push(sem.id);
            }
        }

        self.semantics_cache.push(
            SemanticsNode::new(self.root_id, Role::Window, self.root_label.clone())
                .with_bounds(Rect {
                    x: 0.0,
                    y: 0.0,
                    width: viewport.width,
                    height: viewport.height,
                })
                .with_children(root_children),
        );

        for sem in prepared {
            self.semantics_cache.push(sem);
        }
    }

    /// Lấy `Rect` sau layout của 1 Part bất kỳ.
    pub fn bounds_of(&self, id: NodeId) -> Option<Rect> {
        let &idx = self.index_by_id.get(&id)?;
        Some(self.parts[idx].computed_rect)
    }

    /// Z-order Hit-Testing tự động: phần tử ở tầng `z_index` cao hơn (Overlay/Dialog/Menu)
    /// hoặc được vẽ sau cùng sẽ bắt sự kiện chuột trước!
    pub fn hit_test(&self, point: Point) -> Option<NodeId> {
        for &idx in self.paint_order.iter().rev() {
            let rec = &self.parts[idx];
            if rec.spec.interactive && rec.computed_rect.contains(point) {
                return Some(rec.spec.id);
            }
        }
        None
    }

    /// Xuất cây [`SemanticsTree`] đã tự động gán đầy đủ `bounds` từ Taffy (sẵn sàng đẩy vào AccessKit & `uicraft-agent`).
    pub fn semantics_tree(&self) -> SemanticsTree {
        self.semantics_cache.clone()
    }

    /// Vẽ toàn bộ cây Unstyled Parts theo đúng Z-order:
    /// tự bơm `PartStateFlags::HOVER`, `FOCUSED`, và `FOCUS_VISIBLE` (qua `FocusVisible`)
    /// rồi gọi `Style::resolve(&state).paint(...)` hoặc **Render Slot Escape Hatch** của user!
    pub fn paint(&mut self, cx: &mut PaintCx, hovered: Option<NodeId>) {
        let focused = self.focused;
        let fv = self.focus_visible.clone();

        for idx_pos in 0..self.paint_order.len() {
            let idx = self.paint_order[idx_pos];
            let rec = &mut self.parts[idx];
            let rect = rec.computed_rect;
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }

            let is_hovered = hovered == Some(rec.spec.id) && !rec.spec.state.is_disabled();
            let is_focused = focused == Some(rec.spec.id) || rec.spec.state.is_focused();
            let is_focus_vis = is_focused && fv.is_focus_visible_for(rec.spec.is_text_input);

            let resolved_state = rec
                .spec
                .state
                .with_flag(PartStateFlags::HOVER, is_hovered)
                .with_flag(PartStateFlags::FOCUSED, is_focused)
                .with_flag(PartStateFlags::FOCUS_VISIBLE, is_focus_vis);

            match &mut rec.spec.renderer {
                PartRenderer::None => {}
                PartRenderer::Styled(style) => {
                    let resolved = style.resolve(&resolved_state);
                    resolved.paint(cx, rect, rec.spec.text.clone());
                }
                PartRenderer::Custom(slot_fn) => {
                    slot_fn(cx, rect, &resolved_state);
                }
            }
        }
    }

    /// Gắn toàn bộ các slot đang `present == true` của một [`ComposedPrimitive`] vào cây
    /// (tương đương `createParts` của `vercel-labs/ui`):
    /// tự ánh xạ quan hệ cha-con theo tên slot, bỏ qua slot `present == false`, bơm `SlotFlags`
    /// sang `PartStateFlags`, tự sinh Auto-Semantics và nối layout/style từ [`PartsConfig`].
    pub fn mount_primitive(
        &mut self,
        parent: Option<NodeId>,
        primitive: &dyn ComposedPrimitive,
        mut parts: PartsConfig<'_>,
    ) -> Vec<NodeId> {
        let prim_name = primitive.name();
        let slots = primitive.slots();
        let mut mounted_by_key: HashMap<&'static str, (NodeId, bool)> =
            HashMap::with_capacity(slots.len());
        let mut mounted_ids = Vec::with_capacity(slots.len());

        for slot in slots {
            if !slot.present {
                continue;
            }

            let binding = parts.slots.remove(slot.key);
            let (layout, mut renderer) = match binding {
                Some(b) => (b.layout, b.renderer),
                None => (TaffyStyle::default(), PartRenderer::None),
            };

            if matches!(renderer, PartRenderer::None)
                && let Some(sheet) = parts.sheet
            {
                let scoped = format!("{prim_name}.{}", slot.key);
                if sheet.part_names().any(|n| n == scoped) {
                    renderer = PartRenderer::Styled(sheet.style(&scoped));
                } else if sheet.part_names().any(|n| n == slot.key) {
                    renderer = PartRenderer::Styled(sheet.style(slot.key));
                }
            }

            let state = PartState {
                flags: PartStateFlags::from_bits_truncate(slot.flags.bits()),
                orientation: None,
                side: None,
                progress: slot.progress,
            };

            let mut spec = PartSpec::new(slot.id)
                .layout(layout)
                .z_index(slot.z_index)
                .interactive(slot.interactive)
                .text_input(slot.is_text_input)
                .state(state)
                .semantics(slot.resolved_semantics());
            if let Some(text) = slot.text {
                spec = spec.text(text);
            }
            spec.renderer = renderer;

            let (resolved_parent, parent_is_overlay) = match slot.parent_slot {
                Some(pkey) => match mounted_by_key.get(pkey) {
                    Some(&(pid, is_ov)) => (Some(pid), is_ov),
                    None => (parent, false),
                },
                None => (parent, false),
            };

            let is_overlay = if let Some(rect) = slot.overlay_rect {
                if parent_is_overlay && let Some(pid) = resolved_parent {
                    self.add_overlay_child(pid, spec, rect);
                } else {
                    self.add_overlay(spec, rect);
                }
                true
            } else {
                self.add_part(resolved_parent, spec);
                false
            };

            mounted_by_key.insert(slot.key, (slot.id, is_overlay));
            mounted_ids.push(slot.id);
        }

        mounted_ids
    }
}

/// Ràng buộc giao diện (layout + renderer) cho 1 slot trong [`PartsConfig`].
pub struct SlotBinding {
    pub layout: TaffyStyle,
    pub renderer: PartRenderer,
}

impl SlotBinding {
    pub fn styled(layout: TaffyStyle, style: Style) -> Self {
        Self {
            layout,
            renderer: PartRenderer::Styled(style),
        }
    }

    pub fn layout_only(layout: TaffyStyle) -> Self {
        Self {
            layout,
            renderer: PartRenderer::None,
        }
    }

    pub fn custom<F>(layout: TaffyStyle, f: F) -> Self
    where
        F: FnMut(&mut PaintCx, Rect, &PartState) + 'static,
    {
        Self {
            layout,
            renderer: PartRenderer::custom(f),
        }
    }
}

/// Bản đồ gắn layout, [`Style`], `render_slot` hoặc [`StyleSheet`] cho từng slot của
/// [`ComposedPrimitive`] khi gọi [`UnstyledTree::mount_primitive`].
#[derive(Default)]
pub struct PartsConfig<'a> {
    slots: HashMap<&'static str, SlotBinding>,
    sheet: Option<&'a StyleSheet>,
}

impl<'a> PartsConfig<'a> {
    pub fn new() -> Self {
        Self {
            slots: HashMap::new(),
            sheet: None,
        }
    }

    /// Gắn [`StyleSheet`] làm nguồn style mặc định cho các slot chưa truyền `.slot(...)` tường minh
    /// (tìm ưu tiên `<primitive>.<slot>`, fallback `<slot>`).
    pub fn with_sheet(mut self, sheet: &'a StyleSheet) -> Self {
        self.sheet = Some(sheet);
        self
    }

    pub fn slot(mut self, key: &'static str, layout: TaffyStyle, style: Style) -> Self {
        self.slots.insert(key, SlotBinding::styled(layout, style));
        self
    }

    pub fn slot_layout(mut self, key: &'static str, layout: TaffyStyle) -> Self {
        self.slots.insert(key, SlotBinding::layout_only(layout));
        self
    }

    pub fn slot_style(mut self, key: &'static str, style: Style) -> Self {
        self.slots
            .insert(key, SlotBinding::styled(TaffyStyle::default(), style));
        self
    }

    pub fn slot_render<F>(mut self, key: &'static str, layout: TaffyStyle, f: F) -> Self
    where
        F: FnMut(&mut PaintCx, Rect, &PartState) + 'static,
    {
        self.slots.insert(key, SlotBinding::custom(layout, f));
        self
    }
}

fn collect_abs_rects(
    taffy: &TaffyTree<()>,
    node: TaffyNodeId,
    origin_x: f64,
    origin_y: f64,
    out: &mut HashMap<TaffyNodeId, Rect>,
) {
    let Ok(lay) = taffy.layout(node) else {
        return;
    };
    let x = origin_x + lay.location.x as f64;
    let y = origin_y + lay.location.y as f64;
    out.insert(
        node,
        Rect {
            x,
            y,
            width: lay.size.width as f64,
            height: lay.size.height as f64,
        },
    );
    if let Ok(children) = taffy.children(node) {
        for child in children {
            collect_abs_rects(taffy, child, x, y, out);
        }
    }
}
