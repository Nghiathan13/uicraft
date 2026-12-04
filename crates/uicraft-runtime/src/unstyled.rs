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
    ComposedPrimitive, CursorIcon, Effect, FocusVisible, InputEvent, NodeId, Point, PointerButton,
    Rect, Role, SemanticsNode, SemanticsTree, Size,
};

use crate::raster::RasterRoundedRect;
use crate::scene::PaintCx;
use crate::style::{PartState, PartStateFlags, Style};
use crate::stylesheet::StyleSheet;
use crate::text_part::{PreparedTextPart, TextPart};
use crate::{Color, TextAlign, TextEngine};

/// Hàm vẽ tùy biến (Render Slot Escape Hatch) nhận `PaintCx`, `Rect` sau layout và `PartState` đã giải.
pub type CustomRenderFn = Box<dyn FnMut(&mut PaintCx, Rect, &PartState)>;

/// Cách vẽ của một Unstyled Part: khai báo bằng [`Style`], Escape Hatch tự vẽ hoàn toàn,
/// hoặc kết hợp cả hai (vẽ nền/viền/focus-ring từ [`Style`] trước rồi chạy `CustomRenderFn` lên trên).
pub enum PartRenderer {
    None,
    Styled(Style),
    Custom(CustomRenderFn),
    StyledWithCustom(Style, CustomRenderFn),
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
    /// Hình con trỏ chuột tường minh khi hover/capture vào phần tử này (vd `CursorIcon::ColResize`).
    pub cursor: Option<CursorIcon>,
    pub state: PartState,
    pub text: Option<Cow<'static, str>>,
    /// Text that participates in caret or selection layout.
    pub text_part: Option<TextPart>,
    /// `SemanticsNode` do Auto-Semantics của primitive xuất ra (`bounds` sẽ tự được điền từ Taffy!).
    pub semantics: Option<SemanticsNode>,
    pub renderer: PartRenderer,
    /// Start a separate read-only text selection scope for this part and its descendants.
    pub starts_text_selection_scope: bool,
    /// Allow automatic text selection when this part is a passive styled label.
    pub select_static_text: bool,
}

impl PartSpec {
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            layout: TaffyStyle::default(),
            z_index: 0,
            interactive: false,
            is_text_input: false,
            cursor: None,
            state: PartState::new(),
            text: None,
            text_part: None,
            semantics: None,
            renderer: PartRenderer::None,
            starts_text_selection_scope: false,
            select_static_text: true,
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

    /// Gắn hình con trỏ chuột tường minh cho part này (vd `CursorIcon::ColResize`, `CursorIcon::Pointer`).
    pub fn cursor(mut self, cursor: CursorIcon) -> Self {
        self.cursor = Some(cursor);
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

    /// Set `false` for decorative text, such as a glyph used as an icon.
    pub fn select_static_text(mut self, enabled: bool) -> Self {
        self.select_static_text = enabled;
        self
    }

    /// Attach selectable text or an editor with shared hit testing and paint.
    pub fn text_part(mut self, part: TextPart) -> Self {
        if part.selectable_value().is_some() {
            self.interactive = true;
            self.cursor = Some(CursorIcon::Text);
        }
        self.text_part = Some(part);
        self
    }

    /// Attach static text that participates in selection when enabled on the tree.
    pub fn static_text(mut self, part: TextPart) -> Self {
        self.text_part = Some(part);
        self
    }

    /// Start an independent text selection scope at this part. Selectable descendants
    /// join that scope unless one of their ancestors starts a closer scope.
    pub fn text_selection_scope(mut self) -> Self {
        self.starts_text_selection_scope = true;
        self
    }

    pub fn semantics(mut self, node: SemanticsNode) -> Self {
        self.semantics = Some(node);
        self
    }

    pub fn style(mut self, style: Style) -> Self {
        self.renderer = match self.renderer {
            PartRenderer::Custom(slot_fn) | PartRenderer::StyledWithCustom(_, slot_fn) => {
                PartRenderer::StyledWithCustom(style, slot_fn)
            }
            PartRenderer::None | PartRenderer::Styled(_) => PartRenderer::Styled(style),
        };
        self
    }

    /// Escape Hatch toàn phần: vẽ nội dung tùy biến lên `PaintCx` với `Rect` & `PartState`.
    /// Nếu part đã gắn `.style(...)`, nền/viền/trạng thái của `Style` vẫn được vẽ trước rồi mới gọi `render_slot` lên trên!
    pub fn render_slot<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut PaintCx, Rect, &PartState) + 'static,
    {
        let slot_fn = Box::new(f);
        self.renderer = match self.renderer {
            PartRenderer::Styled(style) | PartRenderer::StyledWithCustom(style, _) => {
                PartRenderer::StyledWithCustom(style, slot_fn)
            }
            PartRenderer::None | PartRenderer::Custom(_) => PartRenderer::Custom(slot_fn),
        };
        self
    }
}

struct PartRecord {
    spec: PartSpec,
    keep_focus_visible_on_press: bool,
    parent_id: Option<NodeId>,
    taffy_node: Option<TaffyNodeId>,
    fixed_rect: Option<Rect>,
    computed_rect: Rect,
    clip: Option<PartClip>,
    text_selection_scope: NodeId,
    static_selection: Option<(usize, usize)>,
    order: usize,
    children_ui_ids: Vec<NodeId>,
}

impl PartRecord {
    fn static_label(&self) -> Option<(&Cow<'static, str>, &Style)> {
        if !self.spec.select_static_text
            || self.spec.interactive
            || self.spec.is_text_input
            || self.spec.text_part.is_some()
            || self.spec.state.is_disabled()
            || self.spec.cursor.is_some()
        {
            return None;
        }
        let style = match &self.spec.renderer {
            PartRenderer::Styled(style) | PartRenderer::StyledWithCustom(style, _) => style,
            _ => return None,
        };
        Some((
            self.spec.text.as_ref().filter(|text| !text.is_empty())?,
            style,
        ))
    }

    fn selectable_text(&self, automatic: bool) -> Option<&str> {
        if self.spec.state.is_disabled() {
            return None;
        }
        let text = if let Some(part) = &self.spec.text_part {
            (self.spec.interactive || automatic && self.spec.select_static_text)
                .then(|| part.selectable_value())
                .flatten()
        } else if automatic {
            self.static_label().map(|(text, _)| text.as_ref())
        } else {
            None
        };
        text.filter(|text| !text.is_empty())
    }

    fn text_viewport(&self) -> Rect {
        self.spec
            .text_part
            .as_ref()
            .map_or(self.computed_rect, |part| part.viewport(self.computed_rect))
    }
}

struct CachedLayoutEntry {
    id: NodeId,
    parent: Option<NodeId>,
    fixed_rect: Option<Rect>,
    layout: TaffyStyle,
    computed_rect: Rect,
}

#[derive(Clone, Copy, PartialEq)]
struct PartClip {
    bounds: Rect,
    rounded: Option<(Rect, f32)>,
}

impl PartClip {
    fn contains(self, point: Point) -> bool {
        let bounds = self.bounds;
        if !bounds.contains(point)
            || point.x >= bounds.x + bounds.width
            || point.y >= bounds.y + bounds.height
        {
            return false;
        }
        self.rounded.is_none_or(|(rect, radius)| {
            let radius = f64::from(radius)
                .min(rect.width * 0.5)
                .min(rect.height * 0.5);
            let x = (point.x - rect.x - rect.width * 0.5).abs() - (rect.width * 0.5 - radius);
            let y = (point.y - rect.y - rect.height * 0.5).abs() - (rect.height * 0.5 - radius);
            x.max(0.0).powi(2) + y.max(0.0).powi(2) <= radius * radius
        })
    }
}

fn clip_rect(rect: Rect, clip: Rect) -> Rect {
    let right = clip.x + clip.width.max(0.0);
    let bottom = clip.y + clip.height.max(0.0);
    if rect.x >= clip.x
        && rect.y >= clip.y
        && rect.x + rect.width <= right
        && rect.y + rect.height <= bottom
    {
        return rect;
    }
    let x = rect.x.clamp(clip.x, right);
    let y = rect.y.clamp(clip.y, bottom);
    Rect {
        x,
        y,
        width: ((rect.x + rect.width).min(right) - x).max(0.0),
        height: ((rect.y + rect.height).min(bottom) - y).max(0.0),
    }
}

/// Cây nối Unstyled Parts tái sử dụng bộ nhớ giữa các frame:
/// gánh trọn Taffy Layout + Z-order Hit-Test + `FocusVisible` + Auto-Semantics + Painting!
///
/// Hỗ trợ cả 2 chế độ:
/// - **Immediate rebuild (`begin_frame` + `add_part`)**: tự động hit **Layout Cache** (bỏ qua Taffy khi cấu trúc & style layout không đổi).
/// - **Retained in-place (`update_part_style` / `update_part_text` / `update_part_state` / `set_focused`)**:
///   cập nhật trực tiếp từng nút $O(1)$ không cần `begin_frame` hay chạy lại Taffy!
pub struct UnstyledTree {
    taffy: TaffyTree<()>,
    focus_visible: FocusVisible,
    pressed_with_visible_focus: Option<NodeId>,
    root_id: NodeId,
    root_label: Cow<'static, str>,
    root_taffy: Option<TaffyNodeId>,
    pending_root_style: Option<TaffyStyle>,
    focused: Option<NodeId>,
    parts: Vec<PartRecord>,
    index_by_id: HashMap<NodeId, usize>,
    paint_order: Vec<usize>,
    part_clip: Option<PartClip>,
    text_selection_scope: Option<NodeId>,
    static_selection_color: Option<Color>,
    overlay_origin: Point,
    semantics_cache: SemanticsTree,
    prepared_text: HashMap<NodeId, PreparedTextPart>,
    // Layout cache & dirty flags
    cached_root_style: Option<TaffyStyle>,
    cached_parts: Vec<CachedLayoutEntry>,
    last_viewport: Option<Size>,
    layout_cache_valid: bool,
    layout_dirty: bool,
    semantics_dirty: bool,
    has_any_semantics: bool,
    last_sem_viewport: Option<Size>,
    last_sem_focused: Option<NodeId>,
    last_sem_was_empty: bool,
    layout_cache_hits: u64,
    // Reusable scratch collections (0 per-frame HashMap/Vec alloc)
    abs_by_taffy: HashMap<TaffyNodeId, Rect>,
    sem_owned_children: HashMap<NodeId, ()>,
    sem_prepared: Vec<SemanticsNode>,
    sem_root_children: Vec<NodeId>,
}

/// The edges of a stroked box at the current overlay origin, in logical units.
#[derive(Clone, Copy, Debug)]
pub struct OverlayBorder {
    pub outer: Rect,
    pub outer_radius: f32,
    pub inner: Rect,
    pub inner_radius: f32,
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
            pressed_with_visible_focus: None,
            root_id,
            root_label: label,
            root_taffy: None,
            pending_root_style: None,
            focused: None,
            parts: Vec::with_capacity(64),
            index_by_id: HashMap::with_capacity(64),
            paint_order: Vec::with_capacity(64),
            part_clip: None,
            text_selection_scope: None,
            static_selection_color: None,
            overlay_origin: Point::default(),
            semantics_cache: SemanticsTree::with_capacity(root_id, 64),
            cached_root_style: None,
            prepared_text: HashMap::new(),
            cached_parts: Vec::with_capacity(64),
            last_viewport: None,
            layout_cache_valid: false,
            layout_dirty: true,
            semantics_dirty: true,
            has_any_semantics: false,
            last_sem_viewport: None,
            last_sem_focused: None,
            last_sem_was_empty: false,
            layout_cache_hits: 0,
            abs_by_taffy: HashMap::with_capacity(64),
            sem_owned_children: HashMap::with_capacity(64),
            sem_prepared: Vec::with_capacity(64),
            sem_root_children: Vec::with_capacity(64),
        }
    }

    /// Keep fractional logical coordinates so the renderer can snap to physical pixels.
    pub fn without_layout_rounding(mut self) -> Self {
        self.taffy.disable_rounding();
        self.layout_cache_valid = false;
        self.layout_dirty = true;
        self
    }

    /// Tổng số khung hình đã bỏ qua hoàn toàn Taffy nhờ **Layout Cache** hoặc **Retained In-Place Mutation**.
    pub fn layout_cache_hits(&self) -> u64 {
        self.layout_cache_hits
    }

    pub fn focus_visible(&self) -> &FocusVisible {
        &self.focus_visible
    }

    /// Allow a part to keep its visible focus indicator during a primary pointer press.
    pub fn keep_focus_visible_on_press(&mut self, id: NodeId) {
        if let Some(&index) = self.index_by_id.get(&id) {
            self.parts[index].keep_focus_visible_on_press = true;
        }
    }

    /// Chuyển sự kiện vào `FocusVisible` nội bộ (tự theo dõi Keyboard vs Pointer vs SemanticAction).
    pub fn on_input_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.on_input_event_into(event, &mut effects);
        effects
    }

    /// Phiên bản zero-alloc đẩy `Effect` của `FocusVisible` trực tiếp vào buffer `out` tái sử dụng.
    pub fn on_input_event_into(&mut self, event: &InputEvent, out: &mut Vec<Effect>) {
        let pressed_with_visible_focus = match *event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => target.filter(|id| {
                self.focus_visible.is_focus_visible()
                    && self.index_by_id.get(id).is_some_and(|&index| {
                        let part = &self.parts[index];
                        part.keep_focus_visible_on_press
                            && !part.spec.state.is_disabled()
                            && (self.focused == Some(*id) || part.spec.state.is_focused())
                    })
            }),
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::WindowFocused(false) => None,
            _ => self.pressed_with_visible_focus,
        };
        let effect_count = out.len();
        self.focus_visible.handle_event_into(event, out);
        if self.pressed_with_visible_focus != pressed_with_visible_focus {
            self.pressed_with_visible_focus = pressed_with_visible_focus;
            if out.len() == effect_count {
                out.push(Effect::RequestRedraw);
            }
        }
    }

    /// Thêm một **Canvas Slot** (`fixed_rect`, bỏ qua hoàn toàn Taffy) để vẽ hàng trăm/ngàn vật thể
    /// 60fps (biểu đồ, particle, spring grid, canvas) trực tiếp lên `PaintCx` ở bất kỳ `z_index` nào.
    pub fn add_canvas<F>(&mut self, id: NodeId, rect: Rect, z_index: i32, draw_fn: F) -> NodeId
    where
        F: FnMut(&mut PaintCx, Rect, &PartState) + 'static,
    {
        let rect = self.offset_overlay_rect(rect);
        let spec = PartSpec::new(id).z_index(z_index).render_slot(draw_fn);
        let text_selection_scope = self.selection_scope_for(&spec, None);
        let order = self.parts.len();
        if self.layout_cache_valid {
            let matches = self
                .cached_parts
                .get(order)
                .is_some_and(|c| c.id == id && c.parent.is_none() && c.fixed_rect == Some(rect));
            if !matches {
                self.layout_cache_valid = false;
            }
        }
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            keep_focus_visible_on_press: false,
            parent_id: None,
            taffy_node: None,
            fixed_rect: Some(rect),
            computed_rect: rect,
            clip: self.part_clip,
            text_selection_scope,
            static_selection: None,
            order,
            children_ui_ids: Vec::new(),
        });
        id
    }

    /// Cập nhật nhanh `Style` tại chỗ (Retained Mode — $O(1)$, không dirty layout, không rebuild Taffy).
    pub fn update_part_style(&mut self, id: NodeId, style: Style) -> bool {
        let Some(&idx) = self.index_by_id.get(&id) else {
            return false;
        };
        let prev = std::mem::replace(&mut self.parts[idx].spec.renderer, PartRenderer::None);
        self.parts[idx].spec.renderer = match prev {
            PartRenderer::Custom(slot_fn) | PartRenderer::StyledWithCustom(_, slot_fn) => {
                PartRenderer::StyledWithCustom(style, slot_fn)
            }
            PartRenderer::None | PartRenderer::Styled(_) => PartRenderer::Styled(style),
        };
        true
    }

    /// Cập nhật nhanh văn bản tại chỗ (Retained Mode — $O(1)$, không rebuild Taffy).
    pub fn update_part_text(&mut self, id: NodeId, text: Option<Cow<'static, str>>) -> bool {
        let Some(&idx) = self.index_by_id.get(&id) else {
            return false;
        };
        self.parts[idx].spec.text = text;
        true
    }

    /// Cập nhật nhanh `PartState` tại chỗ (Retained Mode — $O(1)$, không rebuild Taffy).
    pub fn update_part_state(&mut self, id: NodeId, state: PartState) -> bool {
        let Some(&idx) = self.index_by_id.get(&id) else {
            return false;
        };
        self.parts[idx].spec.state = state;
        true
    }

    /// Cập nhật `TaffyStyle` layout cho 1 Part (Retained Mode — chỉ đánh dấu `layout_dirty`).
    pub fn update_part_layout(&mut self, id: NodeId, layout: TaffyStyle) -> bool {
        let Some(&idx) = self.index_by_id.get(&id) else {
            return false;
        };
        if self.parts[idx].spec.layout != layout {
            self.parts[idx].spec.layout = layout;
            self.layout_dirty = true;
            self.layout_cache_valid = false;
            self.semantics_dirty = true;
        }
        true
    }

    /// Cập nhật `SemanticsNode` của 1 Part tại chỗ (Retained Mode — chỉ đánh dấu `semantics_dirty`).
    pub fn update_part_semantics(&mut self, id: NodeId, semantics: Option<SemanticsNode>) -> bool {
        let Some(&idx) = self.index_by_id.get(&id) else {
            return false;
        };
        if semantics.is_some() {
            self.has_any_semantics = true;
        }
        self.parts[idx].spec.semantics = semantics;
        self.semantics_dirty = true;
        true
    }

    /// Cập nhật nút đang nhận focus tại chỗ (Retained Mode — không rebuild Taffy).
    pub fn set_focused(&mut self, focused: Option<NodeId>) {
        if self.focused != focused {
            self.focused = focused;
            self.semantics_dirty = true;
        }
    }

    /// Bắt đầu khung hình mới: xóa danh sách part cũ nhưng **giữ nguyên bộ nhớ đã cấp phát**!
    /// Nếu cấu trúc và `TaffyStyle` của khung hình mới khớp khung trước, `compute_layout()` sẽ bỏ qua hoàn toàn Taffy!
    pub fn begin_frame(&mut self, root_style: TaffyStyle, focused: Option<NodeId>) {
        self.parts.clear();
        self.index_by_id.clear();
        self.paint_order.clear();
        self.focused = focused;
        self.layout_cache_valid = self.cached_root_style.as_ref() == Some(&root_style);
        self.pending_root_style = Some(root_style);
        self.layout_dirty = true;
        self.semantics_dirty = true;
        self.has_any_semantics = false;
    }

    /// Limit painting, pointer hit testing, and accessibility bounds for newly mounted parts.
    /// The clip is in window coordinates and composes with any enclosing clip.
    pub fn with_clip(&mut self, rect: Rect, mount: impl FnOnce(&mut Self)) {
        let previous = self.part_clip;
        self.part_clip = Some(PartClip {
            bounds: previous.map_or(rect, |outer| clip_rect(rect, outer.bounds)),
            rounded: previous.and_then(|outer| outer.rounded),
        });
        mount(self);
        self.part_clip = previous;
    }

    /// Use `scope` for root parts mounted in this closure. Children inherit their parent's scope.
    pub fn with_text_selection_scope(&mut self, scope: NodeId, mount: impl FnOnce(&mut Self)) {
        let previous = self.text_selection_scope.replace(scope);
        mount(self);
        self.text_selection_scope = previous;
    }

    /// Enable selection for passive styled `.text(...)` parts with the application's theme color.
    /// Explicit `TextPart`s keep their own selection settings.
    pub fn set_static_text_selection_color(&mut self, color: Color) {
        self.static_selection_color = Some(color);
    }

    fn selection_scope_for(&self, spec: &PartSpec, parent: Option<NodeId>) -> NodeId {
        if spec.starts_text_selection_scope {
            return spec.id;
        }
        parent
            .and_then(|id| self.index_by_id.get(&id))
            .map(|&index| self.parts[index].text_selection_scope)
            .or(self.text_selection_scope)
            .unwrap_or(self.root_id)
    }

    /// Clip newly mounted overlays to a rounded viewport. The rectangle uses
    /// the current overlay origin and the clip also limits pointer targets.
    pub fn with_rounded_overlay_clip(
        &mut self,
        rect: Rect,
        radius: f32,
        mount: impl FnOnce(&mut Self),
    ) {
        let rect = self.offset_overlay_rect(rect);
        let previous = self.part_clip;
        self.part_clip = Some(PartClip {
            bounds: previous.map_or(rect, |outer| clip_rect(rect, outer.bounds)),
            rounded: if radius > 0.0 {
                Some((rect, radius))
            } else {
                previous.and_then(|outer| outer.rounded)
            },
        });
        mount(self);
        self.part_clip = previous;
    }

    /// Mount fixed overlays in a clipped, local coordinate space inside this tree.
    /// Within `mount`, overlay rectangles and [`Self::bounds_of`] use the viewport's origin.
    /// `viewport` is relative to the enclosing overlay viewport, or to the window at the root.
    pub fn with_overlay_viewport(&mut self, viewport: Rect, mount: impl FnOnce(&mut Self, Size)) {
        let previous = self.overlay_origin;
        let clip = self.offset_overlay_rect(viewport);
        self.overlay_origin = Point {
            x: clip.x,
            y: clip.y,
        };
        let size = Size {
            width: clip.width,
            height: clip.height,
        };
        self.with_clip(clip, |tree| mount(tree, size));
        self.overlay_origin = previous;
    }

    /// Convert a window-space rectangle, such as a stored pointer anchor, to overlay coordinates.
    pub fn overlay_local_rect(&self, rect: Rect) -> Rect {
        Rect {
            x: rect.x - self.overlay_origin.x,
            y: rect.y - self.overlay_origin.y,
            ..rect
        }
    }

    /// Resolve the same border geometry that the renderer will stroke.
    /// A container can use the inner edge as the clip for its content.
    pub fn align_overlay_border(
        &self,
        rect: Rect,
        radius: f32,
        width: f32,
        scale: f64,
    ) -> Option<OverlayBorder> {
        let scale = scale as f32;
        let border =
            RasterRoundedRect::stroke(self.offset_overlay_rect(rect), radius, width, scale)?;
        let to_overlay = |rect: Rect| {
            let scale = f64::from(scale);
            self.overlay_local_rect(Rect {
                x: rect.x / scale,
                y: rect.y / scale,
                width: rect.width / scale,
                height: rect.height / scale,
            })
        };
        let inner = border.inner().unwrap_or(Rect {
            x: border.outer.x + border.outer.width * 0.5,
            y: border.outer.y + border.outer.height * 0.5,
            width: 0.0,
            height: 0.0,
        });
        Some(OverlayBorder {
            outer: to_overlay(border.outer),
            outer_radius: border.radius / scale,
            inner: to_overlay(inner),
            inner_radius: border.inner_radius() / scale,
        })
    }

    fn offset_overlay_rect(&self, rect: Rect) -> Rect {
        Rect {
            x: rect.x + self.overlay_origin.x,
            y: rect.y + self.overlay_origin.y,
            ..rect
        }
    }

    fn offset_overlay_semantics(&self, spec: &mut PartSpec) {
        if let Some(sem) = &mut spec.semantics
            && sem.bounds.width > 0.0
            && sem.bounds.height > 0.0
        {
            sem.bounds = self.offset_overlay_rect(sem.bounds);
        }
    }

    /// Thêm 1 Unstyled Part nằm trong luồng layout Taffy (nếu `parent == None` thì gắn vào root).
    pub fn add_part(&mut self, parent: Option<NodeId>, spec: PartSpec) -> NodeId {
        let id = spec.id;
        if let Some(pid) = parent
            && let Some(&pidx) = self.index_by_id.get(&pid)
        {
            self.parts[pidx].children_ui_ids.push(id);
        }

        let order = self.parts.len();
        if self.layout_cache_valid {
            let matches = self.cached_parts.get(order).is_some_and(|c| {
                c.id == id
                    && c.parent == parent
                    && c.fixed_rect.is_none()
                    && c.layout == spec.layout
            });
            if !matches {
                self.layout_cache_valid = false;
            }
        }
        if spec.semantics.is_some() {
            self.has_any_semantics = true;
        }

        let text_selection_scope = self.selection_scope_for(&spec, parent);
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            keep_focus_visible_on_press: false,
            parent_id: parent,
            taffy_node: None,
            fixed_rect: None,
            computed_rect: Rect::default(),
            clip: self.part_clip,
            text_selection_scope,
            static_selection: None,
            order,
            children_ui_ids: Vec::new(),
        });
        id
    }

    /// Thêm 1 Overlay / Portal Part với tọa độ tuyệt đối `rect` (vd kết quả từ `compute_popup_position`,
    /// `Dialog`, `Sheet`, `ContextMenu`) và `z_index` cao hơn nền.
    pub fn add_overlay(&mut self, mut spec: PartSpec, rect: Rect) -> NodeId {
        let rect = self.offset_overlay_rect(rect);
        self.offset_overlay_semantics(&mut spec);
        if spec.z_index <= 0 {
            spec.z_index = 10;
        }
        let id = spec.id;
        let order = self.parts.len();
        if self.layout_cache_valid {
            let matches = self
                .cached_parts
                .get(order)
                .is_some_and(|c| c.id == id && c.parent.is_none() && c.fixed_rect == Some(rect));
            if !matches {
                self.layout_cache_valid = false;
            }
        }
        if spec.semantics.is_some() {
            self.has_any_semantics = true;
        }
        let text_selection_scope = self.selection_scope_for(&spec, None);
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            keep_focus_visible_on_press: false,
            parent_id: None,
            taffy_node: None,
            fixed_rect: Some(rect),
            computed_rect: rect,
            clip: self.part_clip,
            text_selection_scope,
            static_selection: None,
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
        let rect = self.offset_overlay_rect(rect);
        self.offset_overlay_semantics(&mut spec);
        let parent = self.index_by_id.get(&parent_overlay).copied();
        let parent_z = parent.map_or(10, |idx| self.parts[idx].spec.z_index);
        if spec.z_index < parent_z {
            spec.z_index = parent_z;
        }
        let id = spec.id;
        let mut clip = self.part_clip;
        if let Some(pidx) = parent {
            self.parts[pidx].children_ui_ids.push(id);
            if let Some(ancestor) = self.parts[pidx].clip {
                clip = Some(clip.map_or(ancestor, |local| PartClip {
                    bounds: clip_rect(local.bounds, ancestor.bounds),
                    rounded: local.rounded.or(ancestor.rounded),
                }));
            }
        }
        let order = self.parts.len();
        if self.layout_cache_valid {
            let matches = self.cached_parts.get(order).is_some_and(|c| {
                c.id == id && c.parent == Some(parent_overlay) && c.fixed_rect == Some(rect)
            });
            if !matches {
                self.layout_cache_valid = false;
            }
        }
        if spec.semantics.is_some() {
            self.has_any_semantics = true;
        }
        let text_selection_scope = self.selection_scope_for(&spec, Some(parent_overlay));
        self.index_by_id.insert(id, order);
        self.parts.push(PartRecord {
            spec,
            keep_focus_visible_on_press: false,
            parent_id: Some(parent_overlay),
            taffy_node: None,
            fixed_rect: Some(rect),
            computed_rect: rect,
            clip,
            text_selection_scope,
            static_selection: None,
            order,
            children_ui_ids: Vec::new(),
        });
        id
    }

    /// Chạy Taffy layout 1 lượt (hoặc tái sử dụng **Layout Cache** nếu cấu trúc & kích thước không đổi),
    /// tính `Rect` tuyệt đối cho từng Part, sắp thứ tự Z-order, và đồng bộ tự động `bounds` vào `SemanticsTree`!
    pub fn compute_layout(&mut self, viewport: Size) {
        let same_viewport = self.last_viewport == Some(viewport);

        // Đường cao tốc 1: Retained mode không thay đổi layout/viewport -> bỏ qua cả Taffy lẫn sort!
        if !self.layout_dirty && same_viewport {
            self.layout_cache_hits += 1;
            if self.semantics_dirty {
                self.rebuild_semantics(viewport);
            }
            return;
        }

        // Đường cao tốc 2: `begin_frame()` rebuild với cấu trúc & TaffyStyle y hệt khung trước -> bỏ qua Taffy!
        if self.layout_cache_valid && same_viewport && self.parts.len() == self.cached_parts.len() {
            for (rec, cached) in self.parts.iter_mut().zip(&self.cached_parts) {
                rec.computed_rect = cached.computed_rect;
            }
            self.layout_cache_hits += 1;
        } else {
            self.run_taffy_layout(viewport);
        }

        // Sắp thứ tự vẽ tăng dần theo (z_index, insertion_order) -> bỏ qua sort nếu tất cả z_index == 0!
        self.paint_order.clear();
        self.paint_order.extend(0..self.parts.len());
        if self.parts.iter().any(|rec| rec.spec.z_index != 0) {
            self.paint_order
                .sort_by_key(|&i| (self.parts[i].spec.z_index, self.parts[i].order));
        }

        self.last_viewport = Some(viewport);
        self.layout_dirty = false;

        // Tự động đồng bộ SemanticsTree với `bounds` thật vừa tính từ Taffy!
        self.rebuild_semantics(viewport);
    }

    fn run_taffy_layout(&mut self, viewport: Size) {
        self.taffy.clear();
        let root_style = self.pending_root_style.clone().unwrap_or_default();
        self.root_taffy = self.taffy.new_leaf(root_style.clone()).ok();

        if let Some(root) = self.root_taffy {
            for idx in 0..self.parts.len() {
                if self.parts[idx].fixed_rect.is_some() {
                    self.parts[idx].taffy_node = None;
                    continue;
                }
                let tnode = self
                    .taffy
                    .new_leaf(self.parts[idx].spec.layout.clone())
                    .expect("taffy new_leaf");
                self.parts[idx].taffy_node = Some(tnode);

                let parent_taffy = self.parts[idx]
                    .parent_id
                    .and_then(|pid| self.index_by_id.get(&pid).copied())
                    .and_then(|pidx| self.parts[pidx].taffy_node)
                    .unwrap_or(root);
                let _ = self.taffy.add_child(parent_taffy, tnode);
            }

            let _ = self.taffy.compute_layout(
                root,
                taffy::Size {
                    width: AvailableSpace::Definite(viewport.width as f32),
                    height: AvailableSpace::Definite(viewport.height as f32),
                },
            );

            self.abs_by_taffy.clear();
            collect_abs_rects(&self.taffy, root, 0.0, 0.0, &mut self.abs_by_taffy);
            for rec in &mut self.parts {
                if let Some(fixed) = rec.fixed_rect {
                    rec.computed_rect = fixed;
                } else if let Some(tn) = rec.taffy_node
                    && let Some(&r) = self.abs_by_taffy.get(&tn)
                {
                    rec.computed_rect = r;
                }
            }
        }

        // Lưu lại snapshot layout cho khung hình tiếp theo
        self.cached_root_style = Some(root_style);
        self.cached_parts.clear();
        self.cached_parts.reserve(self.parts.len());
        for rec in &self.parts {
            self.cached_parts.push(CachedLayoutEntry {
                id: rec.spec.id,
                parent: rec.parent_id,
                fixed_rect: rec.fixed_rect,
                layout: rec.spec.layout.clone(),
                computed_rect: rec.computed_rect,
            });
        }
        self.layout_cache_valid = true;
    }

    fn rebuild_semantics(&mut self, viewport: Size) {
        // Đường tắt không cấp phát nếu không có SemanticsNode con nào và viewport/focus giữ nguyên
        if !self.has_any_semantics
            && self.last_sem_was_empty
            && self.last_sem_viewport == Some(viewport)
            && self.last_sem_focused == self.focused
        {
            self.semantics_dirty = false;
            return;
        }

        self.semantics_cache.reset(self.root_id, self.focused);

        if !self.has_any_semantics {
            self.semantics_cache.push(
                SemanticsNode::new(self.root_id, Role::Window, self.root_label.clone())
                    .with_bounds(Rect {
                        x: 0.0,
                        y: 0.0,
                        width: viewport.width,
                        height: viewport.height,
                    }),
            );
            self.last_sem_viewport = Some(viewport);
            self.last_sem_focused = self.focused;
            self.last_sem_was_empty = true;
            self.semantics_dirty = false;
            return;
        }

        // Chuẩn bị danh sách SemanticsNode vào buffer tái sử dụng (0 tạm HashMap/Vec alloc).
        self.sem_owned_children.clear();
        self.sem_prepared.clear();

        for rec in &self.parts {
            let Some(mut sem) = rec.spec.semantics.clone() else {
                continue;
            };
            if sem.bounds.width <= 0.0 || sem.bounds.height <= 0.0 {
                sem.bounds = rec.computed_rect;
            }
            if let Some(clip) = rec.clip
                && sem.bounds.width > 0.0
                && sem.bounds.height > 0.0
            {
                sem.bounds = clip_rect(sem.bounds, clip.bounds);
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
                self.sem_owned_children.insert(cid, ());
            }
            self.sem_prepared.push(sem);
        }

        self.sem_root_children.clear();
        for sem in &self.sem_prepared {
            if !self.sem_owned_children.contains_key(&sem.id) {
                self.sem_root_children.push(sem.id);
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
                .with_children(self.sem_root_children.clone()),
        );

        for sem in self.sem_prepared.drain(..) {
            self.semantics_cache.push(sem);
        }
        self.last_sem_viewport = Some(viewport);
        self.last_sem_focused = self.focused;
        self.last_sem_was_empty = false;
        self.semantics_dirty = false;
    }

    /// Lấy `Rect` sau layout của 1 Part bất kỳ.
    /// Trạng thái hiện tại của part (HOVER/FOCUSED/PRESSED…) — đọc cho test/debug.
    pub fn part_state(&self, id: NodeId) -> Option<PartState> {
        let &idx = self.index_by_id.get(&id)?;
        Some(self.parts[idx].spec.state)
    }

    /// Rect của part trong **toạ độ cửa sổ** (đã cộng `overlay_origin`) — đúng không gian
    /// của `hit_test` và `InputEvent::Pointer*`. Dùng cho vùng kéo/cursor của app.
    pub fn window_rect_of(&self, id: NodeId) -> Option<Rect> {
        let &idx = self.index_by_id.get(&id)?;
        Some(self.parts[idx].computed_rect)
    }

    pub fn bounds_of(&self, id: NodeId) -> Option<Rect> {
        let &idx = self.index_by_id.get(&id)?;
        Some(self.overlay_local_rect(self.parts[idx].computed_rect))
    }

    /// Follow part ownership, including overlays, independently of the accessibility tree.
    pub fn is_descendant_of(&self, mut id: NodeId, ancestor: NodeId) -> bool {
        while let Some(parent) = self
            .index_by_id
            .get(&id)
            .and_then(|&index| self.parts[index].parent_id)
        {
            if parent == ancestor {
                return true;
            }
            id = parent;
        }
        false
    }

    /// The visible part of a node's layout bounds, in the same coordinates as [`Self::bounds_of`].
    pub fn visible_bounds_of(&self, id: NodeId) -> Option<Rect> {
        let rec = &self.parts[*self.index_by_id.get(&id)?];
        let bounds = rec.clip.map_or(rec.computed_rect, |clip| {
            clip_rect(rec.computed_rect, clip.bounds)
        });
        (bounds.width > 0.0 && bounds.height > 0.0).then(|| self.overlay_local_rect(bounds))
    }

    /// Prepare text hit testing and paint after the final layout of this frame.
    pub fn prepare_text_parts(&mut self, engine: &mut TextEngine, scale: f32) {
        let color = self.static_selection_color;
        self.prepared_text.retain(|id, _| {
            self.index_by_id.get(id).is_some_and(|index| {
                let record = &self.parts[*index];
                record.spec.text_part.is_some()
                    || color.is_some() && record.static_label().is_some()
            })
        });
        for record in &self.parts {
            let automatic = color.and_then(|color| {
                let (text, style) = record.static_label()?;
                let resolved = style.resolve(&record.spec.state);
                let mut part = TextPart::selectable(
                    text.clone(),
                    resolved.resolved_text_style(),
                    resolved.text_align.unwrap_or(TextAlign::Center),
                    color,
                );
                part.set_selection(record.static_selection);
                Some(part)
            });
            let Some(part) = record.spec.text_part.as_ref().or(automatic.as_ref()) else {
                continue;
            };
            let viewport = part.viewport(record.computed_rect);
            if viewport.width <= 0.0
                || viewport.height <= 0.0
                || part.selectable_value().is_some()
                    && record.clip.is_some_and(|clip| {
                        let visible = clip_rect(viewport, clip.bounds);
                        visible.width <= 0.0 || visible.height <= 0.0
                    })
            {
                self.prepared_text.remove(&record.spec.id);
                continue;
            }
            let previous = self.prepared_text.get(&record.spec.id);
            if previous.is_some_and(|layout| layout.matches(part, viewport, scale)) {
                continue;
            }
            self.prepared_text.insert(
                record.spec.id,
                PreparedTextPart::new(part, viewport, scale, engine, previous),
            );
        }
    }

    pub fn text_index_at(&self, id: NodeId, point: Point) -> Option<usize> {
        self.prepared_text.get(&id).map(|part| part.index_at(point))
    }

    /// Scroll offset (logical px) runtime đang dùng để vẽ editor (auto-scroll caret).
    /// App dùng để vẽ scrollbar hoặc đồng bộ `TextInput::scroll_offset`.
    pub fn text_scroll_offset(&self, id: NodeId) -> Option<Point> {
        Some(self.prepared_text.get(&id)?.offset())
    }

    pub fn text_ime_rect(&self, id: NodeId) -> Option<Rect> {
        self.prepared_text.get(&id)?.ime_rect
    }

    pub fn selectable_text(&self, id: NodeId) -> Option<&str> {
        self.parts[*self.index_by_id.get(&id)?]
            .selectable_text(self.static_selection_color.is_some())
    }

    pub fn text_selection_scope_of(&self, id: NodeId) -> Option<NodeId> {
        let record = &self.parts[*self.index_by_id.get(&id)?];
        record
            .selectable_text(self.static_selection_color.is_some())
            .map(|_| record.text_selection_scope)
    }

    /// Selectable text in mount order. Clipped text remains in the document while laid out.
    pub fn selectable_text_parts(
        &self,
        scope: NodeId,
    ) -> impl Iterator<Item = (NodeId, &str, &'static str)> + Clone {
        self.parts
            .iter()
            .filter(move |record| {
                record.text_selection_scope == scope
                    && record.computed_rect.width > 0.0
                    && record.computed_rect.height > 0.0
            })
            .filter_map(|record| {
                let text = record.selectable_text(self.static_selection_color.is_some())?;
                let separator = record
                    .spec
                    .text_part
                    .as_ref()
                    .map_or("\n", TextPart::selection_separator);
                Some((record.spec.id, text, separator))
            })
    }

    /// Resolve the end of a captured drag using actual geometry, including gaps between parts.
    pub fn text_selection_hit(&self, scope: NodeId, point: Point) -> Option<(NodeId, usize)> {
        if let Some(id) = self.hit_test(point) {
            let part = &self.parts[*self.index_by_id.get(&id)?];
            if part.text_selection_scope != scope {
                return None;
            }
            if part
                .selectable_text(self.static_selection_color.is_some())
                .is_some()
            {
                return self.text_index_at(id, point).map(|index| (id, index));
            }
        }
        let id = self
            .parts
            .iter()
            .filter(|record| {
                record.text_selection_scope == scope
                    && record
                        .selectable_text(self.static_selection_color.is_some())
                        .is_some()
            })
            .filter_map(|record| {
                let viewport = record.text_viewport();
                let bounds = record
                    .clip
                    .map_or(viewport, |clip| clip_rect(viewport, clip.bounds));
                if bounds.width <= 0.0 || bounds.height <= 0.0 {
                    return None;
                }
                let x = point.x.clamp(bounds.x, bounds.x + bounds.width);
                let y = point.y.clamp(bounds.y, bounds.y + bounds.height);
                let distance = (x - point.x).powi(2) + (y - point.y).powi(2);
                Some((record.spec.id, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        self.text_index_at(id, point).map(|index| (id, index))
    }

    pub fn set_text_selection(&mut self, id: NodeId, range: Option<(usize, usize)>) {
        let Some(&index) = self.index_by_id.get(&id) else {
            return;
        };
        let rec = &mut self.parts[index];
        if let Some(part) = rec.spec.text_part.as_mut() {
            part.set_selection(range);
        } else if self.static_selection_color.is_some() {
            rec.static_selection = range;
        }
    }

    /// Truy vấn hình con trỏ chuột chuẩn cho node đang `hovered` (ưu tiên `PartSpec::cursor`,
    /// kế đến `Text` cho `text_input`, `Pointer` cho `interactive`, mặc định `Default`).
    pub fn cursor_for(&self, hovered: Option<NodeId>) -> CursorIcon {
        let Some(id) = hovered else {
            return CursorIcon::Default;
        };
        let Some(&idx) = self.index_by_id.get(&id) else {
            return CursorIcon::Default;
        };
        let spec = &self.parts[idx].spec;
        if let Some(icon) = spec.cursor {
            icon
        } else if spec.is_text_input
            || self.static_selection_color.is_some()
                && self.parts[idx].selectable_text(true).is_some()
                && self.prepared_text.contains_key(&id)
        {
            CursorIcon::Text
        } else if spec.interactive {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        }
    }

    /// Z-order Hit-Testing tự động: phần tử ở tầng `z_index` cao hơn (Overlay/Dialog/Menu)
    /// hoặc được vẽ sau cùng sẽ bắt sự kiện chuột trước!
    pub fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.hit_test_parts(point, true)
    }

    /// Find the control under the pointer without letting passive text consume wheel events.
    pub fn hit_test_wheel(&self, point: Point) -> Option<NodeId> {
        self.hit_test_parts(point, false)
    }

    fn hit_test_parts(&self, point: Point, include_static_text: bool) -> Option<NodeId> {
        for &idx in self.paint_order.iter().rev() {
            let rec = &self.parts[idx];
            if !rec.computed_rect.contains(point)
                || rec.clip.is_some_and(|clip| !clip.contains(point))
            {
                continue;
            }
            let selectable = rec
                .selectable_text(self.static_selection_color.is_some())
                .is_some();
            if rec.spec.interactive
                || include_static_text
                    && selectable
                    && self
                        .prepared_text
                        .get(&rec.spec.id)
                        .is_some_and(|text| text.contains_text(point))
            {
                if selectable && !rec.text_viewport().contains(point) {
                    continue;
                }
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
        let pressed_with_visible_focus = self.pressed_with_visible_focus;
        let mut active_clip: Option<PartClip> = None;

        for idx_pos in 0..self.paint_order.len() {
            let idx = self.paint_order[idx_pos];
            let rec = &mut self.parts[idx];
            let rect = rec.computed_rect;
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }
            if rec.clip != active_clip {
                if let Some(clip) = active_clip {
                    cx.pop_clip();
                    if clip.rounded.is_some() {
                        cx.pop_clip();
                    }
                }
                if let Some(clip) = rec.clip {
                    if let Some((rect, radius)) = clip.rounded {
                        cx.push_rounded_clip(rect, radius);
                    }
                    cx.push_clip(clip.bounds);
                }
                active_clip = rec.clip;
            }

            let is_hovered = rec.spec.interactive
                && hovered == Some(rec.spec.id)
                && !rec.spec.state.is_disabled();
            let is_focused = focused == Some(rec.spec.id) || rec.spec.state.is_focused();
            let keep_press_focus = pressed_with_visible_focus == Some(rec.spec.id)
                && rec.keep_focus_visible_on_press
                && rec.spec.state.is_pressed();
            let is_focus_vis =
                is_focused && (fv.is_focus_visible_for(rec.spec.is_text_input) || keep_press_focus);

            let resolved_state = rec
                .spec
                .state
                .with_flag(PartStateFlags::HOVER, is_hovered)
                .with_flag(PartStateFlags::FOCUSED, is_focused)
                .with_flag(PartStateFlags::FOCUS_VISIBLE, is_focus_vis);

            let selection = if rec.static_selection.is_some() && rec.static_label().is_some() {
                self.prepared_text.get(&rec.spec.id)
            } else {
                None
            };
            let paint_styled = |cx: &mut PaintCx<'_>, style: &Style| {
                let resolved = style.resolve(&resolved_state);
                if let Some(selection) = selection {
                    resolved.paint(cx, rect, None);
                    let rounded = resolved.clip_rounded == Some(true);
                    if rounded {
                        cx.push_rounded_clip(rect, resolved.radius.unwrap_or_default());
                    }
                    selection.paint(cx);
                    if rounded {
                        cx.pop_clip();
                    }
                } else {
                    resolved.paint(cx, rect, rec.spec.text.clone());
                }
            };
            match &mut rec.spec.renderer {
                PartRenderer::None => {}
                PartRenderer::Styled(style) => paint_styled(cx, style),
                PartRenderer::Custom(slot_fn) => {
                    slot_fn(cx, rect, &resolved_state);
                }
                PartRenderer::StyledWithCustom(style, slot_fn) => {
                    paint_styled(cx, style);
                    slot_fn(cx, rect, &resolved_state);
                }
            }
            if let Some(part) = &rec.spec.text_part {
                if part.selectable_value().is_some()
                    && rec.clip.is_some_and(|clip| {
                        let visible = clip_rect(part.viewport(rect), clip.bounds);
                        visible.width <= 0.0 || visible.height <= 0.0
                    })
                {
                    continue;
                }
                if let Some(prepared) = self.prepared_text.get(&rec.spec.id)
                    && prepared.matches(part, part.viewport(rect), prepared.scale())
                {
                    prepared.paint(cx);
                } else {
                    part.paint_unprepared(cx, rect);
                }
            }
        }
        if let Some(clip) = active_clip {
            cx.pop_clip();
            if clip.rounded.is_some() {
                cx.pop_clip();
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
